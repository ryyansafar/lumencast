//! Network cameras against a tiny MJPEG server in this file that streams generated JPEGs:
//! pictures arrive, the camera reconnects after the server restarts, junk in the stream is
//! survived, still-picture addresses are polled, and errors say what is wrong. Also measures
//! delay and frame rate: `cargo test -p lumencast-camera --test network_camera -- --nocapture`.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lumencast_camera::{Camera, NetOptions, Status};

/// Pictures differ in the level of a block in the top-left corner, so the test can tell which
/// one it got.
const PICTURES: usize = 8;
const W: u32 = 640;
const H: u32 = 480;

fn pictures() -> Vec<Vec<u8>> {
    (0..PICTURES)
        .map(|i| {
            let mut seed = 0x9E37_79B9u32.wrapping_mul(i as u32 + 1);
            let img = image::RgbImage::from_fn(W, H, |x, y| {
                if x < 64 && y < 64 {
                    let l = (i * 32 + 16) as u8;
                    return image::Rgb([l, l, l]);
                }
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let base = ((x / 8 + y / 8) % 2 * 60 + 80) as u8;
                image::Rgb([base.wrapping_add((seed & 31) as u8), base, base.wrapping_sub((seed >> 8 & 31) as u8)])
            });
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80).encode_image(&img).unwrap();
            jpeg
        })
        .collect()
}

fn picture_index(rgba: &[u8]) -> usize {
    let at = (8 * W as usize + 8) * 4;
    (usize::from(rgba[at]) / 32).min(PICTURES - 1)
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// MJPEG at this rate (`None`: as fast as the socket takes it).
    Stream(Option<f32>),
    /// MJPEG with junk around and inside the stream: preamble, text between parts, parts
    /// that are not pictures, parts without lengths, broken pictures.
    Junk,
    /// A still-picture address (one JPEG per request).
    Still,
    /// Answers every request with this status.
    Status(u16),
}

struct Server {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    /// When each picture index was last sent.
    sent: Arc<Mutex<[Option<Instant>; PICTURES]>>,
    frames: Arc<AtomicU64>,
    threads: Arc<Mutex<Vec<JoinHandle<()>>>>,
    accept: Option<JoinHandle<()>>,
}

impl Server {
    fn start(port: u16, mode: Mode) -> Server {
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let sent = Arc::new(Mutex::new([None; PICTURES]));
        let frames = Arc::new(AtomicU64::new(0));
        let threads = Arc::new(Mutex::new(Vec::new()));
        let pics = Arc::new(pictures());
        let accept = {
            let (stop, sent, frames, threads) = (stop.clone(), sent.clone(), frames.clone(), threads.clone());
            thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((conn, _)) => {
                            let (stop, sent, frames, pics) = (stop.clone(), sent.clone(), frames.clone(), pics.clone());
                            let t = thread::spawn(move || serve(conn, mode, &pics, &stop, &sent, &frames));
                            threads.lock().unwrap().push(t);
                        }
                        Err(_) => thread::sleep(Duration::from_millis(5)),
                    }
                }
            })
        };
        Server { addr, stop, sent, frames, threads, accept: Some(accept) }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    /// Closes the listener and every connection.
    fn shut_down(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(a) = self.accept.take() {
            a.join().unwrap();
        }
        for t in self.threads.lock().unwrap().drain(..) {
            t.join().unwrap();
        }
    }
}

fn serve(
    mut conn: TcpStream,
    mode: Mode,
    pics: &[Vec<u8>],
    stop: &AtomicBool,
    sent: &Mutex<[Option<Instant>; PICTURES]>,
    frames: &AtomicU64,
) {
    conn.set_nonblocking(false).unwrap();
    conn.set_nodelay(true).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut request = Vec::new();
    let mut byte = [0u8; 1];
    while !request.ends_with(b"\r\n\r\n") {
        if conn.read(&mut byte).unwrap_or(0) == 0 {
            return;
        }
        request.push(byte[0]);
    }
    let boundary = "lumencastframe";
    let result: std::io::Result<()> = (|| {
        match mode {
            Mode::Status(code) => {
                write!(conn, "HTTP/1.1 {code} Nope\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
            }
            Mode::Still => {
                let i = frames.fetch_add(1, Ordering::Relaxed) as usize % PICTURES;
                sent.lock().unwrap()[i] = Some(Instant::now());
                write!(
                    conn,
                    "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    pics[i].len()
                )?;
                conn.write_all(&pics[i])?;
            }
            Mode::Stream(_) | Mode::Junk => {
                write!(conn, "HTTP/1.0 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary={boundary}\r\nCache-Control: no-cache\r\n\r\n")?;
                if mode == Mode::Junk {
                    conn.write_all(b"this preamble is not part of any picture\r\n\r\n")?;
                }
                let start = Instant::now();
                let mut n = 0u64;
                while !stop.load(Ordering::Relaxed) {
                    let i = n as usize % PICTURES;
                    if mode == Mode::Junk {
                        match n % 4 {
                            1 => write!(
                                conn,
                                "--{boundary}\r\nContent-Type: text/plain\r\nContent-Length: 11\r\n\r\nnot a jpeg!\r\n"
                            )?,
                            2 => conn.write_all(b"\r\n\x00\x01 random bytes \xff\xfe between parts\r\n")?,
                            3 => {
                                // A broken picture: starts like a JPEG, then garbage.
                                write!(conn, "--{boundary}\r\nContent-Type: image/jpeg\r\nContent-Length: 64\r\n\r\n")?;
                                let mut junk = vec![0x5Au8; 64];
                                junk[..2].copy_from_slice(&[0xFF, 0xD8]);
                                conn.write_all(&junk)?;
                                conn.write_all(b"\r\n")?;
                            }
                            _ => {}
                        }
                    }
                    sent.lock().unwrap()[i] = Some(Instant::now());
                    if mode == Mode::Junk && n.is_multiple_of(2) {
                        // No Content-Length: the reader has to find the next boundary.
                        write!(conn, "--{boundary}\r\nContent-Type: image/jpeg\r\n\r\n")?;
                    } else {
                        write!(
                            conn,
                            "--{boundary}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nX-Frame: {n}\r\n\r\n",
                            pics[i].len()
                        )?;
                    }
                    conn.write_all(&pics[i])?;
                    conn.write_all(b"\r\n")?;
                    frames.fetch_add(1, Ordering::Relaxed);
                    n += 1;
                    let fps = match mode {
                        Mode::Stream(fps) => fps,
                        _ => Some(30.0),
                    };
                    if let Some(fps) = fps {
                        let next = start + Duration::from_secs_f64(n as f64 / f64::from(fps));
                        thread::sleep(next.saturating_duration_since(Instant::now()));
                    }
                }
            }
        }
        Ok(())
    })();
    let _ = result;
    let _ = conn.shutdown(std::net::Shutdown::Both);
}

fn wait_until(what: &str, timeout: Duration, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + timeout;
    while !done() {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// Watches a camera for `run`, returning (pictures seen, delays in ms from send to hand-over,
/// delays in ms from arrival to hand-over as the camera reports them).
fn watch(camera: &Camera, server: &Server, run: Duration) -> (u64, Vec<f64>, Vec<f64>) {
    let (mut last, mut seen, mut delays, mut ages) = (0, 0, Vec::new(), Vec::new());
    let end = Instant::now() + run;
    while Instant::now() < end {
        if let Some(f) = camera.latest_frame() {
            if f.counter != last {
                last = f.counter;
                seen += 1;
                assert_eq!((f.width, f.height, f.rgba.len()), (W, H, (W * H * 4) as usize));
                let sent = server.sent.lock().unwrap()[picture_index(&f.rgba)];
                if let Some(sent) = sent.filter(|s| *s <= f.timestamp) {
                    delays.push(f.timestamp.duration_since(sent).as_secs_f64() * 1000.0);
                }
                ages.extend(f.capture_age.map(|a| a.as_secs_f64() * 1000.0));
            }
        }
        thread::sleep(Duration::from_micros(500));
    }
    (seen, delays, ages)
}

fn stats(mut v: Vec<f64>) -> String {
    if v.is_empty() {
        return "n/a".into();
    }
    v.sort_by(f64::total_cmp);
    format!(
        "min {:.1} / median {:.1} / p95 {:.1} / max {:.1} ms",
        v[0],
        v[v.len() / 2],
        v[v.len() * 95 / 100],
        v[v.len() - 1]
    )
}

#[test]
fn pictures_arrive_quickly_from_a_30_fps_stream() {
    let server = Server::start(0, Mode::Stream(Some(30.0)));
    let camera = Camera::open_url(&server.url("/stream"), NetOptions::default());
    assert_eq!(camera.device(), Some(server.url("/stream").as_str()));
    wait_until("the first picture", Duration::from_secs(5), || camera.latest_frame().is_some());
    let run = Duration::from_secs(3);
    let (seen, delays, ages) = watch(&camera, &server, run);
    let fps = seen as f64 / run.as_secs_f64();
    let Status::Live { fps: reported } = camera.status() else { panic!("{:?}", camera.status()) };
    println!(
        "MJPEG 640x480 @30 fps over localhost: {fps:.1} fps received (camera reports {reported:.1}), send-to-frame delay {}, \
         arrival-to-frame (decode) {}",
        stats(delays.clone()),
        stats(ages)
    );
    assert!(fps > 20.0, "{fps} fps");
    let mut sorted = delays;
    sorted.sort_by(f64::total_cmp);
    assert!(sorted[sorted.len() / 2] < 100.0, "median delay {} ms", sorted[sorted.len() / 2]);
    assert!(camera.name().starts_with("127.0.0.1:"));
    server.shut_down();
}

#[test]
fn a_flood_of_pictures_is_dropped_not_queued() {
    let server = Server::start(0, Mode::Stream(None));
    let camera = Camera::open_url(&server.url("/"), NetOptions::default());
    wait_until("the first picture", Duration::from_secs(5), || camera.latest_frame().is_some());
    let before = server.frames.load(Ordering::Relaxed);
    let run = Duration::from_secs(2);
    let (seen, _, ages) = watch(&camera, &server, run);
    let sent = server.frames.load(Ordering::Relaxed) - before;
    println!(
        "MJPEG 640x480 unthrottled: {:.0} fps written by the server, {:.0} fps decoded and handed over, arrival-to-frame {}",
        sent as f64 / run.as_secs_f64(),
        seen as f64 / run.as_secs_f64(),
        stats(ages.clone())
    );
    assert!(seen > 20, "{seen}");
    let mut sorted = ages;
    sorted.sort_by(f64::total_cmp);
    assert!(sorted[sorted.len() / 2] < 100.0, "delay does not build up: median {} ms", sorted[sorted.len() / 2]);
    server.shut_down();
}

#[test]
fn reconnects_after_the_server_restarts() {
    let server = Server::start(0, Mode::Stream(Some(30.0)));
    let port = server.addr.port();
    let camera = Camera::open_url(&server.url("/stream"), NetOptions::default());
    wait_until("live", Duration::from_secs(5), || matches!(camera.status(), Status::Live { .. }));
    let counter = camera.latest_frame().unwrap().counter;
    server.shut_down();
    wait_until("missing", Duration::from_secs(5), || camera.status() == Status::Missing);
    assert!(camera.latest_frame().is_some(), "keeps the last picture");
    let lost_at = Instant::now();
    let server = Server::start(port, Mode::Stream(Some(30.0)));
    wait_until("live again", Duration::from_secs(6), || matches!(camera.status(), Status::Live { .. }));
    println!("reconnected {:.1} s after the server came back", lost_at.elapsed().as_secs_f32());
    let f = camera.latest_frame().unwrap();
    assert!(f.counter > counter, "the counter keeps growing across reconnects");
    server.shut_down();
}

#[test]
fn junk_in_the_stream_is_skipped() {
    let server = Server::start(0, Mode::Junk);
    let camera = Camera::open_url(&server.url("/stream"), NetOptions::default());
    wait_until("the first picture", Duration::from_secs(5), || camera.latest_frame().is_some());
    let (seen, _, _) = watch(&camera, &server, Duration::from_secs(2));
    assert!(seen > 30, "{seen} pictures in 2 s");
    assert!(matches!(camera.status(), Status::Live { .. }), "{:?}", camera.status());
    server.shut_down();
}

#[test]
fn still_picture_addresses_are_polled() {
    let server = Server::start(0, Mode::Still);
    let options = NetOptions { poll_interval: Duration::from_millis(20), ..NetOptions::default() };
    let camera = Camera::open_url(&server.url("/snapshot"), options);
    wait_until("the first picture", Duration::from_secs(5), || camera.latest_frame().is_some());
    let (seen, _, _) = watch(&camera, &server, Duration::from_secs(1));
    println!("still-picture polling every 20 ms: {seen} pictures in 1 s");
    assert!(seen >= 10, "{seen}");
    server.shut_down();
}

#[test]
fn errors_say_what_is_wrong() {
    let server = Server::start(0, Mode::Status(404));
    let camera = Camera::open_url(&server.url("/nothing"), NetOptions::default());
    wait_until("an error", Duration::from_secs(5), || matches!(camera.status(), Status::Error(_)));
    assert!(matches!(camera.status(), Status::Error(e) if e.contains("404")));
    server.shut_down();

    let server = Server::start(0, Mode::Status(401));
    let camera = Camera::open_url(&server.url("/"), NetOptions::default());
    wait_until("an error", Duration::from_secs(5), || matches!(camera.status(), Status::Error(_)));
    assert!(matches!(camera.status(), Status::Error(e) if e.contains("password")));
    server.shut_down();

    // Nothing listening there.
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let camera = Camera::start(Some(format!("http://{free}/stream")));
    wait_until("missing", Duration::from_secs(5), || camera.status() == Status::Missing);

    let camera = Camera::start(Some("https://example.invalid/stream".into()));
    wait_until("an error", Duration::from_secs(2), || matches!(camera.status(), Status::Error(_)));
    assert!(matches!(camera.status(), Status::Error(e) if e.contains("https")));
}

#[test]
fn a_stall_is_noticed() {
    // A server that accepts and answers the headers, then goes quiet.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let held = thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut buf = [0u8; 1024];
        let _ = conn.read(&mut buf);
        conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=x\r\n\r\n").unwrap();
        thread::sleep(Duration::from_secs(2));
    });
    let options = NetOptions { stall: Duration::from_millis(500), ..NetOptions::default() };
    let camera = Camera::open_url(&format!("http://{addr}/"), options);
    wait_until(
        "the stall",
        Duration::from_secs(3),
        || matches!(camera.status(), Status::Error(ref e) if e.contains("nothing")),
    );
    held.join().unwrap();
}

#[test]
fn the_hub_runs_network_cameras_by_address() {
    let server = Server::start(0, Mode::Stream(Some(30.0)));
    let url = server.url("/stream");
    let mut hub = lumencast_camera::CameraHub::new();
    hub.sync(&[Some(url.clone())]);
    let camera = hub.get(Some(&url)).expect("a camera for the address");
    wait_until("the first picture", Duration::from_secs(5), || camera.latest_frame().is_some());
    assert!(lumencast_camera::describe(camera).contains("fps") || matches!(camera.status(), Status::Starting));
    hub.sync(&[]);
    assert!(hub.get(Some(&url)).is_none());
    server.shut_down();
}
