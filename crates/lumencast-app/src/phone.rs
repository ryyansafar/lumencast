//! The phone remote: a tiny web server on port 9102 that serves one self-contained page
//! (`/remote`, no external assets) with big GO / Back / Blackout buttons and the current and next
//! cue. The page reads the show's state from `/remote/state` (with the PIN in a header) and
//! sends its buttons as cue messages over the sensor bus's WebSocket, PIN included. Only
//! addresses on the local network get an answer; wrong PINs lock an address out for a minute.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::remote::{is_local_network, PinError, PinGuard};

pub const PHONE_PORT: u16 = 9102;
/// The page's path.
pub const PATH: &str = "/remote";
const MAX_REQUEST: usize = 8 * 1024;

/// What the page shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PhoneState {
    pub current: Option<CueInfo>,
    pub next: Option<CueInfo>,
    /// Fade progress 0..1 while a cue fades.
    pub fading: Option<f32>,
    /// The Blackout button is on.
    pub blackout: bool,
    /// The editor is in the locked Show view.
    pub show: bool,
    pub cues: usize,
    /// Where the page sends its buttons (the sensor bus's WebSocket).
    pub ws_port: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CueInfo {
    pub number: String,
    pub name: String,
    pub notes: String,
}

impl CueInfo {
    pub fn of(c: &lumencast_core::Cue) -> Self {
        Self { number: lumencast_core::cue::format_number(c.number), name: c.title(), notes: c.notes.clone() }
    }
}

type Shared<T> = Arc<Mutex<T>>;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The running server; stops when dropped.
pub struct PhoneServer {
    pub addr: SocketAddr,
    state: Shared<PhoneState>,
    pin: Shared<String>,
    stop: Arc<AtomicBool>,
}

impl PhoneServer {
    /// Listens on every network on `port` (0 picks a free one).
    pub fn start(port: u16, pin: &str) -> Result<Self, String> {
        let listener =
            TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("The phone remote can't use port {port}: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let server = Self {
            addr,
            state: Arc::default(),
            pin: Arc::new(Mutex::new(pin.to_string())),
            stop: Arc::new(AtomicBool::new(false)),
        };
        let (state, pin, stop) = (server.state.clone(), server.pin.clone(), server.stop.clone());
        std::thread::Builder::new()
            .name("phone-remote".into())
            .spawn(move || serve(&listener, &state, &pin, &stop))
            .map_err(|e| e.to_string())?;
        log::info!("phone remote: listening on {addr}");
        Ok(server)
    }

    pub fn publish(&self, state: PhoneState) {
        *lock(&self.state) = state;
    }

    pub fn set_pin(&self, pin: &str) {
        let mut p = lock(&self.pin);
        if *p != pin {
            *p = pin.to_string();
        }
    }
}

impl Drop for PhoneServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn serve(listener: &TcpListener, state: &Shared<PhoneState>, pin: &Shared<String>, stop: &AtomicBool) {
    let mut guard = PinGuard::default();
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, peer)) => {
                let (state, pin) = (lock(state).clone(), lock(pin).clone());
                if let Err(e) = answer(stream, peer.ip(), &pin, &mut guard, &state) {
                    log::debug!("phone remote: {peer}: {e}");
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                log::warn!("phone remote: accept failed: {e}");
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

fn answer(
    mut stream: TcpStream,
    peer: IpAddr,
    pin: &str,
    guard: &mut PinGuard,
    state: &PhoneState,
) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut buf = vec![0u8; MAX_REQUEST];
    let mut len = 0;
    while len < buf.len() && !buf[..len].windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buf[len..])? {
            0 => break,
            n => len += n,
        }
    }
    let reply = respond(&buf[..len], peer, pin, guard, state, Instant::now());
    stream.write_all(&reply)?;
    stream.flush()
}

fn http(status: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
         connect-src 'self' ws:; img-src data:\r\nConnection: close\r\n\r\n",
        body.len()
    );
    [head.as_bytes(), body].concat()
}

/// The answer to one HTTP request from `peer` (pure, so it is tested without sockets).
pub fn respond(
    request: &[u8],
    peer: IpAddr,
    pin: &str,
    guard: &mut PinGuard,
    state: &PhoneState,
    now: Instant,
) -> Vec<u8> {
    let text = String::from_utf8_lossy(request);
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    if !is_local_network(peer) {
        return http("403 Forbidden", "text/plain", b"The Lumencast phone remote only answers the local network.");
    }
    if method != "GET" {
        return http("405 Method Not Allowed", "text/plain", b"GET only");
    }
    let path = target.split(['?', '#']).next().unwrap_or("");
    match path {
        "/remote" | "/remote/" | "/" => http("200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        "/remote/state" => {
            let header = lines.find_map(|l| {
                let (name, value) = l.split_once(':')?;
                name.trim().eq_ignore_ascii_case("x-lumencast-pin").then(|| value.trim().to_string())
            });
            match guard.check(peer, header.as_deref(), pin, now) {
                Ok(()) => {
                    let json = serde_json::to_string(state).unwrap_or_else(|_| "{}".into());
                    http("200 OK", "application/json", json.as_bytes())
                }
                Err(PinError::Wrong) => http("401 Unauthorized", "application/json", br#"{"error":"wrong PIN"}"#),
                Err(PinError::LockedOut) => http(
                    "429 Too Many Requests",
                    "application/json",
                    br#"{"error":"too many wrong PINs; wait a minute"}"#,
                ),
            }
        }
        _ => http("404 Not Found", "text/plain", b"Not found. The remote is at /remote"),
    }
}

/// This computer's address on the local network (the one the default route uses), for the
/// URL and QR code; 127.0.0.1 without a network.
pub fn local_ip() -> IpAddr {
    let probe = |target: &str| {
        let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        // Connecting a UDP socket sends nothing; it only picks the outgoing interface.
        s.connect(target).ok()?;
        s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
    };
    ["192.168.1.1:9", "10.255.255.255:9", "8.8.8.8:9"]
        .iter()
        .find_map(|t| probe(t))
        .unwrap_or(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
}

/// The address phones open: `http://192.168.1.20:9102/remote`.
pub fn url(ip: IpAddr, port: u16) -> String {
    match ip {
        IpAddr::V6(v6) => format!("http://[{v6}]:{port}{PATH}"),
        IpAddr::V4(v4) => format!("http://{v4}:{port}{PATH}"),
    }
}

/// The phone page: one file, no external assets, works offline on the venue's Wi-Fi.
pub const PAGE: &str = include_str!("phone_remote.html");

#[cfg(test)]
mod tests {
    use super::*;

    fn get(path: &str, pin: Option<&str>) -> Vec<u8> {
        let header = pin.map_or(String::new(), |p| format!("X-Lumencast-Pin: {p}\r\n"));
        format!("GET {path} HTTP/1.1\r\nHost: x\r\n{header}\r\n").into_bytes()
    }

    fn status(reply: &[u8]) -> String {
        String::from_utf8_lossy(reply).lines().next().unwrap_or("").to_string()
    }

    fn body(reply: &[u8]) -> String {
        let text = String::from_utf8_lossy(reply).to_string();
        text.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default()
    }

    #[test]
    fn the_page_is_self_contained_and_the_state_needs_the_pin() {
        let lan: IpAddr = "192.168.1.30".parse().unwrap();
        let mut guard = PinGuard::default();
        let now = Instant::now();
        let state = PhoneState {
            current: Some(CueInfo { number: "2".into(), name: "Sunset".into(), notes: String::new() }),
            ws_port: 9101,
            cues: 3,
            ..PhoneState::default()
        };
        let page = respond(&get("/remote", None), lan, "4821", &mut guard, &state, now);
        assert_eq!(status(&page), "HTTP/1.1 200 OK");
        let html = body(&page);
        for word in ["GO", "Back", "Blackout", "/remote/state", "X-Lumencast-Pin", "type: \"cue\""] {
            assert!(html.contains(word), "the page has {word}");
        }
        for external in ["http://", "https://", "src=", "<link", "@import", "url("] {
            assert!(!html.contains(external), "no external assets: {external}");
        }
        assert!(String::from_utf8_lossy(&page).contains("Content-Security-Policy"));

        let ok = respond(&get("/remote/state", Some("4821")), lan, "4821", &mut guard, &state, now);
        assert_eq!(status(&ok), "HTTP/1.1 200 OK");
        let json: serde_json::Value = serde_json::from_str(&body(&ok)).unwrap();
        assert_eq!((json["current"]["name"].as_str(), json["ws_port"].as_u64()), (Some("Sunset"), Some(9101)));
        let wrong = respond(&get("/remote/state", Some("1111")), lan, "4821", &mut guard, &state, now);
        assert_eq!(status(&wrong), "HTTP/1.1 401 Unauthorized");
        assert!(!body(&wrong).contains("Sunset"), "nothing leaks without the PIN");
        assert_eq!(
            status(&respond(&get("/remote/state", None), lan, "4821", &mut guard, &state, now)),
            "HTTP/1.1 401 Unauthorized"
        );
        for _ in 0..5 {
            respond(&get("/remote/state", Some("0000")), lan, "4821", &mut guard, &state, now);
        }
        let locked = respond(&get("/remote/state", Some("4821")), lan, "4821", &mut guard, &state, now);
        assert_eq!(status(&locked), "HTTP/1.1 429 Too Many Requests");

        let internet: IpAddr = "203.0.113.5".parse().unwrap();
        assert_eq!(
            status(&respond(&get("/remote", None), internet, "4821", &mut guard, &state, now)),
            "HTTP/1.1 403 Forbidden"
        );
        assert_eq!(
            status(&respond(&get("/etc/passwd", None), lan, "4821", &mut guard, &state, now)),
            "HTTP/1.1 404 Not Found"
        );
        let post = b"POST /remote HTTP/1.1\r\n\r\n";
        assert_eq!(status(&respond(post, lan, "4821", &mut guard, &state, now)), "HTTP/1.1 405 Method Not Allowed");
        assert_eq!(
            status(&respond(b"\xff\xfe garbage", lan, "4821", &mut guard, &state, now)),
            "HTTP/1.1 405 Method Not Allowed"
        );
    }

    #[test]
    fn the_server_answers_over_a_real_socket() {
        let server = PhoneServer::start(0, "1234").unwrap();
        server.publish(PhoneState { cues: 2, ..PhoneState::default() });
        let ask = |pin: &str| {
            let mut s = TcpStream::connect(("127.0.0.1", server.addr.port())).unwrap();
            s.write_all(&get("/remote/state", Some(pin))).unwrap();
            let mut out = Vec::new();
            s.read_to_end(&mut out).unwrap();
            out
        };
        let reply = ask("1234");
        assert_eq!(status(&reply), "HTTP/1.1 200 OK");
        assert!(body(&reply).contains("\"cues\":2"));
        server.set_pin("9999");
        assert_eq!(status(&ask("1234")), "HTTP/1.1 401 Unauthorized", "a new PIN takes effect at once");
        assert_eq!(url("192.168.1.20".parse().unwrap(), 9102), "http://192.168.1.20:9102/remote");
        assert_eq!(url("fe80::1".parse().unwrap(), 9102), "http://[fe80::1]:9102/remote");
    }
}
