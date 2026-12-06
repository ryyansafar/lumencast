//! The phone camera: a small web server on port 9103 that serves one self-contained page
//! (`/camera`, no external assets). A phone opens it in Chrome, taps Start camera, and sends
//! JPEG pictures back (`POST /camera/frame`, one at a time: the next only after the last was
//! answered, so nothing queues up and the delay stays low). Each picture becomes a frame of the
//! camera `phone:<name>` (see `lumencast_camera::phone`).
//!
//! Phones only open the camera on a secure page, so the server speaks HTTPS with Lumencast's
//! own certificate (`phone_cert.rs`). The same port also answers plain HTTP (told apart by the
//! first byte), for phones set up with Chrome's "Insecure origins treated as secure" flag
//! instead. Only addresses on the local network get an answer; pictures need the phone remote's
//! PIN, and wrong PINs lock an address out for a minute.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumencast_camera::phone::{clean_phone_name, MAX_PHONE_JPEG};

use crate::remote::{is_local_network, PinError, PinGuard};

pub const PHONE_CAMERA_PORT: u16 = 9103;
/// The page's path.
pub const PATH: &str = "/camera";
/// Where the page sends pictures.
pub const FRAME_PATH: &str = "/camera/frame";
const MAX_HEAD: usize = 8 * 1024;
/// Most connections at once (a phone keeps one or two open).
const MAX_CONNECTIONS: usize = 32;
/// A connection that sends nothing for this long is closed.
const IDLE: Duration = Duration::from_secs(15);
/// The first byte of a TLS handshake.
const TLS_HANDSHAKE: u8 = 0x16;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What every connection shares.
#[derive(Default)]
pub struct Gate {
    pin: Mutex<String>,
    guard: Mutex<PinGuard>,
}

impl Gate {
    pub fn new(pin: &str) -> Self {
        Self { pin: Mutex::new(pin.to_string()), guard: Mutex::default() }
    }

    fn check(&self, peer: IpAddr, pin: Option<&str>, now: Instant) -> Result<(), PinError> {
        let expected = lock(&self.pin).clone();
        lock(&self.guard).check(peer, pin, &expected, now)
    }
}

/// The running server; stops when dropped.
pub struct PhoneCameraServer {
    pub addr: SocketAddr,
    gate: Arc<Gate>,
    stop: Arc<AtomicBool>,
}

impl PhoneCameraServer {
    /// Listens on every network on `port` (0 picks a free one).
    pub fn start(port: u16, pin: &str, tls: Arc<rustls::ServerConfig>) -> Result<Self, String> {
        let listener =
            TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("The phone camera can't use port {port}: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let server = Self { addr, gate: Arc::new(Gate::new(pin)), stop: Arc::new(AtomicBool::new(false)) };
        let (gate, stop) = (server.gate.clone(), server.stop.clone());
        std::thread::Builder::new()
            .name("phone-camera".into())
            .spawn(move || accept_loop(&listener, &gate, &tls, &stop))
            .map_err(|e| e.to_string())?;
        log::info!("phone camera: listening on {addr}");
        Ok(server)
    }

    pub fn set_pin(&self, pin: &str) {
        let mut p = lock(&self.gate.pin);
        if *p != pin {
            *p = pin.to_string();
        }
    }
}

impl Drop for PhoneCameraServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn accept_loop(listener: &TcpListener, gate: &Arc<Gate>, tls: &Arc<rustls::ServerConfig>, stop: &Arc<AtomicBool>) {
    let open = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, peer)) => {
                if !is_local_network(peer.ip()) || open.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
                    log::debug!("phone camera: refused a connection from {peer}");
                    continue;
                }
                open.fetch_add(1, Ordering::Relaxed);
                let (gate, tls, stop, open) = (gate.clone(), tls.clone(), stop.clone(), open.clone());
                let spawned = std::thread::Builder::new().name("phone-camera-conn".into()).spawn(move || {
                    if let Err(e) = connection(stream, peer.ip(), &gate, tls, &stop) {
                        log::debug!("phone camera: {peer}: {e}");
                    }
                    open.fetch_sub(1, Ordering::Relaxed);
                });
                if let Err(e) = spawned {
                    log::warn!("phone camera: could not start a connection thread: {e}");
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                log::warn!("phone camera: accept failed: {e}");
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// Serves one connection: HTTPS, or plain HTTP when the first byte is not a TLS handshake.
fn connection(
    stream: TcpStream,
    peer: IpAddr,
    gate: &Gate,
    tls: Arc<rustls::ServerConfig>,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(IDLE))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    stream.set_nodelay(true)?;
    let mut first = [0u8; 1];
    if stream.peek(&mut first)? == 0 {
        return Ok(());
    }
    if first[0] != TLS_HANDSHAKE {
        return requests(stream, peer, gate, stop);
    }
    let conn = rustls::ServerConnection::new(tls).map_err(std::io::Error::other)?;
    let mut tls = rustls::StreamOwned::new(conn, stream);
    let result = requests(&mut tls, peer, gate, stop);
    tls.conn.send_close_notify();
    let _ = tls.flush();
    result
}

/// One HTTP request.
#[derive(Debug, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn wants_close(&self) -> bool {
        self.header("connection").is_some_and(|v| v.eq_ignore_ascii_case("close"))
    }
}

/// Answers requests on one connection until it closes, goes idle or asks to close.
fn requests(mut s: impl Read + Write, peer: IpAddr, gate: &Gate, stop: &AtomicBool) -> std::io::Result<()> {
    let mut pending = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        let req = match read_request(&mut s, &mut pending) {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(()),
            Err(ReadError::Io(e)) => return Err(e),
            Err(ReadError::Bad(status, why)) => {
                s.write_all(&http(status, "text/plain", why.as_bytes(), false))?;
                return s.flush();
            }
        };
        let reply = respond(&req, peer, gate, Instant::now());
        let keep = !req.wants_close();
        s.write_all(&http(reply.status, reply.content_type, &reply.body, keep))?;
        s.flush()?;
        if !keep {
            return Ok(());
        }
    }
    Ok(())
}

enum ReadError {
    Io(std::io::Error),
    /// Answer with this status and close.
    Bad(&'static str, &'static str),
}

fn fill(s: &mut impl Read, pending: &mut Vec<u8>) -> Result<usize, ReadError> {
    let mut chunk = [0u8; 16 * 1024];
    let n = s.read(&mut chunk).map_err(ReadError::Io)?;
    pending.extend_from_slice(&chunk[..n]);
    Ok(n)
}

/// Reads the next request (`None` when the other side closed between requests). Bytes past it
/// stay in `pending` for the next one.
fn read_request(s: &mut impl Read, pending: &mut Vec<u8>) -> Result<Option<Request>, ReadError> {
    let head_end = loop {
        if let Some(i) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if pending.len() > MAX_HEAD {
            return Err(ReadError::Bad("431 Request Header Fields Too Large", "request head too large"));
        }
        if fill(s, pending)? == 0 {
            return Ok(None);
        }
    };
    let mut req = parse_head(&pending[..head_end]);
    let length = match req.header("content-length").map(|v| v.trim().parse::<usize>()) {
        None => 0,
        Some(Ok(n)) if n <= MAX_PHONE_JPEG => n,
        Some(Ok(_)) => return Err(ReadError::Bad("413 Payload Too Large", "the picture is too large")),
        Some(Err(_)) => return Err(ReadError::Bad("400 Bad Request", "bad Content-Length")),
    };
    if req.header("transfer-encoding").is_some() {
        return Err(ReadError::Bad("411 Length Required", "send a Content-Length"));
    }
    while pending.len() < head_end + length {
        if fill(s, pending)? == 0 {
            return Err(ReadError::Io(std::io::ErrorKind::UnexpectedEof.into()));
        }
    }
    req.body = pending[head_end..head_end + length].to_vec();
    pending.drain(..head_end + length);
    Ok(Some(req))
}

fn parse_head(head: &[u8]) -> Request {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let method = first.next().unwrap_or("").to_string();
    let target = first.next().unwrap_or("");
    let path = target.split(['?', '#']).next().unwrap_or("").to_string();
    let headers =
        lines.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_string(), v.trim().to_string())).collect();
    Request { method, path, headers, body: Vec::new() }
}

/// An answer.
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub status: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

fn reply(status: &'static str, content_type: &'static str, body: impl Into<Vec<u8>>) -> Reply {
    Reply { status, content_type, body: body.into() }
}

fn json_error(status: &'static str, text: &str) -> Reply {
    let body = serde_json::json!({ "error": text }).to_string();
    reply(status, "application/json", body)
}

fn http(status: &str, content_type: &str, body: &[u8], keep_alive: bool) -> Vec<u8> {
    let connection = if keep_alive { "keep-alive" } else { "close" };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
         connect-src 'self'; img-src data: blob:; media-src blob: mediastream:\r\n\
         Permissions-Policy: camera=(self)\r\nConnection: {connection}\r\n\r\n",
        body.len()
    );
    [head.as_bytes(), body].concat()
}

/// The answer to one request from `peer` (pure apart from handing pictures to the camera, so
/// it is tested without sockets).
pub fn respond(req: &Request, peer: IpAddr, gate: &Gate, now: Instant) -> Reply {
    if !is_local_network(peer) {
        return reply("403 Forbidden", "text/plain", "The Lumencast phone camera only answers the local network.");
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/camera" | "/camera/" | "/") => reply("200 OK", "text/html; charset=utf-8", PAGE),
        ("GET", "/camera/check") => match pin_check(req, peer, gate, now) {
            Ok(()) => reply("200 OK", "application/json", r#"{"ok":true}"#),
            Err(r) => r,
        },
        ("POST", FRAME_PATH) => {
            if let Err(r) = pin_check(req, peer, gate, now) {
                return r;
            }
            frame(req)
        }
        (_, "/camera" | "/camera/" | "/" | "/camera/check" | FRAME_PATH) => {
            reply("405 Method Not Allowed", "text/plain", "Method not allowed")
        }
        _ => reply("404 Not Found", "text/plain", "Not found. The phone camera is at /camera"),
    }
}

fn pin_check(req: &Request, peer: IpAddr, gate: &Gate, now: Instant) -> Result<(), Reply> {
    match gate.check(peer, req.header("x-lumencast-pin"), now) {
        Ok(()) => Ok(()),
        Err(PinError::Wrong) => Err(json_error("401 Unauthorized", "wrong PIN")),
        Err(PinError::LockedOut) => Err(json_error("429 Too Many Requests", "too many wrong PINs; wait a minute")),
    }
}

/// Hands a picture to the phone's camera.
fn frame(req: &Request) -> Reply {
    let raw = req.header("x-lumencast-camera").map(percent_decode).unwrap_or_default();
    let name = clean_phone_name(&raw);
    match lumencast_camera::push_phone_frame(&name, req.body.clone()) {
        Ok(()) => {
            let body = serde_json::json!({ "ok": true, "camera": format!("Phone: {name}") }).to_string();
            reply("200 OK", "application/json", body)
        }
        Err(e) => json_error("415 Unsupported Media Type", &e),
    }
}

/// Decodes `%XX` escapes (the page sends the camera name with `encodeURIComponent`).
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The address phones open: `https://192.168.1.20:9103/camera`.
pub fn url(ip: IpAddr, port: u16) -> String {
    match ip {
        IpAddr::V6(v6) => format!("https://[{v6}]:{port}{PATH}"),
        IpAddr::V4(v4) => format!("https://{v4}:{port}{PATH}"),
    }
}

/// The phone page: one file, no external assets, works offline on the venue's Wi-Fi.
pub const PAGE: &str = include_str!("phone_camera.html");
