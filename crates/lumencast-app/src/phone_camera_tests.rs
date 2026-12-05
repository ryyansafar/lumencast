//! Tests of the phone camera server: the page, the PIN, the local-network filter, and pictures
//! sent over a real HTTPS connection turning into camera frames.

use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumencast_camera::{Camera, CameraSpec};
use rustls::pki_types::{CertificateDer, ServerName};

use crate::phone_camera::*;
use crate::phone_cert;

fn get(path: &str, pin: Option<&str>) -> Request {
    let mut headers = vec![("Host".to_string(), "x".to_string())];
    if let Some(p) = pin {
        headers.push(("X-Lumencast-Pin".into(), p.into()));
    }
    Request { method: "GET".into(), path: path.into(), headers, body: Vec::new() }
}

fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 120]));
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 70).encode_image(&img).unwrap();
    out
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("lumencast-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_page_is_self_contained_and_pictures_need_the_pin() {
    let lan: IpAddr = "192.168.1.30".parse().unwrap();
    let gate = Gate::new("4821");
    let now = Instant::now();
    let page = respond(&get("/camera", None), lan, &gate, now);
    assert_eq!(page.status, "200 OK");
    let html = String::from_utf8(page.body).unwrap();
    for word in [
        "Start camera",
        "getUserMedia",
        "/camera/frame",
        "X-Lumencast-Pin",
        "environment",
        "wakeLock",
        "isSecureContext",
    ] {
        assert!(html.contains(word), "the page has {word}");
    }
    for external in ["http://", "https://", "src=", "<link", "@import", "url("] {
        assert!(!html.contains(external), "no external assets: {external}");
    }

    assert_eq!(respond(&get("/camera/check", Some("4821")), lan, &gate, now).status, "200 OK");
    assert_eq!(respond(&get("/camera/check", Some("1111")), lan, &gate, now).status, "401 Unauthorized");
    let post = |pin: &str, body: Vec<u8>| Request {
        method: "POST".into(),
        path: FRAME_PATH.into(),
        headers: vec![("X-Lumencast-Pin".into(), pin.into()), ("X-Lumencast-Camera".into(), "Pin%20test".into())],
        body,
    };
    assert_eq!(respond(&post("0000", jpeg(8, 8)), lan, &gate, now).status, "401 Unauthorized");
    assert_eq!(respond(&post("4821", b"nope".to_vec()), lan, &gate, now).status, "415 Unsupported Media Type");
    let ok = respond(&post("4821", jpeg(8, 8)), lan, &gate, now);
    assert_eq!(ok.status, "200 OK");
    assert!(String::from_utf8_lossy(&ok.body).contains("Phone: Pin test"));
    for _ in 0..5 {
        respond(&post("0000", jpeg(8, 8)), lan, &gate, now);
    }
    assert_eq!(respond(&post("4821", jpeg(8, 8)), lan, &gate, now).status, "429 Too Many Requests");

    let internet: IpAddr = "203.0.113.5".parse().unwrap();
    assert_eq!(respond(&get("/camera", None), internet, &gate, now).status, "403 Forbidden");
    assert_eq!(respond(&post("4821", jpeg(8, 8)), internet, &gate, now).status, "403 Forbidden");
    assert_eq!(respond(&get("/etc/passwd", None), lan, &gate, now).status, "404 Not Found");
    let put = Request { method: "PUT".into(), ..get(FRAME_PATH, None) };
    assert_eq!(respond(&put, lan, &gate, now).status, "405 Method Not Allowed");
}

#[test]
fn names_and_addresses() {
    assert_eq!(percent_decode("Stage%20left%E2%9C%93"), "Stage left✓");
    assert_eq!(percent_decode("100%"), "100%");
    assert_eq!(percent_decode("%zz"), "%zz");
    assert_eq!(url("192.168.1.20".parse().unwrap(), 9103), "https://192.168.1.20:9103/camera");
    assert_eq!(url("fe80::1".parse().unwrap(), 9103), "https://[fe80::1]:9103/camera");
}

/// A TLS client that trusts exactly Lumencast's certificate.
fn client(cert: &[u8]) -> Arc<rustls::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from(cert.to_vec())).unwrap();
    let provider = phone_cert::crypto();
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(config)
}

/// Reads one HTTP reply: (status line, body).
fn read_reply(s: &mut impl Read) -> (String, Vec<u8>) {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    while !buf.ends_with(b"\r\n\r\n") {
        assert_eq!(s.read(&mut byte).unwrap(), 1, "reply cut short");
        buf.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&buf).to_string();
    let length: usize =
        head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    let mut body = vec![0u8; length];
    s.read_exact(&mut body).unwrap();
    (head.lines().next().unwrap_or("").to_string(), body)
}

fn post_frame(s: &mut impl Write, pin: &str, name: &str, jpeg: &[u8]) {
    let head = format!(
        "POST /camera/frame HTTP/1.1\r\nHost: x\r\nContent-Type: image/jpeg\r\nX-Lumencast-Pin: {pin}\r\n\
         X-Lumencast-Camera: {name}\r\nContent-Length: {}\r\n\r\n",
        jpeg.len()
    );
    s.write_all(&[head.as_bytes(), jpeg].concat()).unwrap();
    s.flush().unwrap();
}

#[test]
fn pictures_over_https_become_camera_frames() {
    let dir = temp_dir("phonecam-tls");
    let id = phone_cert::load_or_create(&dir, &phone_cert::wanted_names(&[])).unwrap();
    let server = PhoneCameraServer::start(0, "2468", phone_cert::server_config(&id).unwrap()).unwrap();
    let camera = Camera::open(CameraSpec::Phone("Https test".into()));

    let tcp = TcpStream::connect(("127.0.0.1", server.addr.port())).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let conn = rustls::ClientConnection::new(client(&id.cert), ServerName::try_from("127.0.0.1").unwrap()).unwrap();
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    tls.write_all(b"GET /camera HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let (status, body) = read_reply(&mut tls);
    assert_eq!(status, "HTTP/1.1 200 OK", "the certificate checks out and the page comes back");
    assert!(String::from_utf8_lossy(&body).contains("Start camera"));

    post_frame(&mut tls, "1111", "Https%20test", &jpeg(32, 24));
    assert_eq!(read_reply(&mut tls).0, "HTTP/1.1 401 Unauthorized");

    // Keep-alive: the same connection carries picture after picture, one at a time.
    let picture = jpeg(640, 480);
    let started = Instant::now();
    let rounds = 30;
    for _ in 0..rounds {
        post_frame(&mut tls, "2468", "Https%20test", &picture);
        assert_eq!(read_reply(&mut tls).0, "HTTP/1.1 200 OK");
    }
    let per_frame = started.elapsed() / rounds;
    let until = Instant::now() + Duration::from_secs(5);
    while camera.latest_frame().is_none_or(|f| f.width != 640) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let f = camera.latest_frame().expect("a frame in the camera");
    assert_eq!((f.width, f.height, f.rgba.len()), (640, 480, 640 * 480 * 4));
    let age = f.capture_age.unwrap_or_default();
    eprintln!("phone camera over loopback HTTPS: {per_frame:?} per 640x480 picture, decoded {age:?} after arrival");
    assert!(per_frame < Duration::from_millis(200), "{per_frame:?} per picture");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plain_http_answers_on_the_same_port() {
    let dir = temp_dir("phonecam-plain");
    let id = phone_cert::load_or_create(&dir, &phone_cert::wanted_names(&[])).unwrap();
    let server = PhoneCameraServer::start(0, "1357", phone_cert::server_config(&id).unwrap()).unwrap();
    let camera = Camera::open(CameraSpec::Phone("Plain test".into()));
    let mut s = TcpStream::connect(("127.0.0.1", server.addr.port())).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    post_frame(&mut s, "1357", "Plain%20test", &jpeg(20, 10));
    assert_eq!(read_reply(&mut s).0, "HTTP/1.1 200 OK");
    server.set_pin("9999");
    post_frame(&mut s, "1357", "Plain%20test", &jpeg(20, 10));
    assert_eq!(read_reply(&mut s).0, "HTTP/1.1 401 Unauthorized", "a new PIN takes effect at once");
    let until = Instant::now() + Duration::from_secs(5);
    while camera.latest_frame().is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(camera.latest_frame().map(|f| (f.width, f.height)), Some((20, 10)));
    let mut s = TcpStream::connect(("127.0.0.1", server.addr.port())).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(b"POST /camera/frame HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n").unwrap();
    assert_eq!(read_reply(&mut s).0, "HTTP/1.1 413 Payload Too Large");
    let _ = std::fs::remove_dir_all(&dir);
}
