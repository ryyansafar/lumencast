//! The HTTP side of network cameras: camera addresses, one GET over a socket that waits
//! through read timeouts, response heads, chunked bodies and `multipart/x-mixed-replace`
//! streams. Junk is skipped and sizes are bounded; nothing here panics on what a camera sends.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How often blocked reads look at the stop flag.
const POLL: Duration = Duration::from_millis(100);
/// Longest header line, and most header lines, accepted.
const MAX_LINE: u64 = 8 * 1024;
const MAX_HEADERS: usize = 64;
/// This many parts in a row that are not JPEG pictures, or fail to decode, is an error.
pub(crate) const BAD_PARTS: u32 = 30;

/// A parsed `http://[user:password@]host[:port][/path]`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Url {
    host: String,
    port: u16,
    path: String,
    /// `user:password`, base64-encoded for basic authentication.
    auth: Option<String>,
}

impl Url {
    pub fn parse(url: &str) -> Result<Url, String> {
        let url = url.trim();
        let lower = url.to_ascii_lowercase();
        if lower.starts_with("https://") {
            return Err("https cameras are not supported; use the camera's http:// address".into());
        }
        let rest =
            url.get(7..).filter(|_| lower.starts_with("http://")).ok_or("a camera address starts with http://")?;
        if rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("a camera address has no spaces".into());
        }
        let split = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(split);
        let path = match path {
            "" => "/".to_string(),
            p if p.starts_with('?') => format!("/{p}"),
            p => p.to_string(),
        };
        let (auth, hostport) = match authority.rsplit_once('@') {
            Some((user, hp)) => (Some(base64(user.as_bytes())), hp),
            None => (None, authority),
        };
        let (host, port) = if let Some(v6) = hostport.strip_prefix('[') {
            let (h, after) = v6.split_once(']').ok_or("unclosed [ in the camera address")?;
            (h, after.strip_prefix(':'))
        } else {
            match hostport.rsplit_once(':') {
                Some((h, p)) => (h, Some(p)),
                None => (hostport, None),
            }
        };
        let port = match port {
            Some(p) => {
                p.parse::<u16>().ok().filter(|&p| p != 0).ok_or(format!("bad port '{p}' in the camera address"))?
            }
            None => 80,
        };
        if host.is_empty() {
            return Err("the camera address has no host".into());
        }
        Ok(Url { host: host.to_string(), port, path, auth })
    }

    /// `192.168.1.40`, `lumencast-cam-1.local:81`: for status lines.
    pub fn label(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == 80 {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }

    fn request(&self) -> String {
        let auth = self.auth.as_ref().map(|a| format!("Authorization: Basic {a}\r\n")).unwrap_or_default();
        format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Lumencast/{}\r\nAccept: multipart/x-mixed-replace, image/jpeg, */*\r\nConnection: close\r\n{auth}\r\n",
            self.path,
            self.label(),
            env!("CARGO_PKG_VERSION")
        )
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n =
            (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= c.len() { char::from(T[(n >> shift) as usize & 63]) } else { '=' });
        }
    }
    out
}

/// Why a connection ended.
#[derive(Debug, PartialEq)]
pub(crate) enum Failure {
    /// The camera could not be reached at all.
    Unreachable(String),
    /// It answered, but not with pictures we can use.
    Broken(String),
    /// The stream ended or went quiet.
    Lost(String),
}

fn io_failure(e: io::Error) -> Failure {
    Failure::Lost(match e.kind() {
        io::ErrorKind::UnexpectedEof => "the camera closed the connection".into(),
        _ => e.to_string(),
    })
}

/// The socket as a reader that waits through read timeouts, giving up when told to stop or
/// when nothing arrives for `stall`.
struct Wire<'a> {
    stream: TcpStream,
    stop: &'a AtomicBool,
    stall: Duration,
    last: Instant,
}

impl Read for Wire<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.stop.load(Ordering::Relaxed) {
                // Not `Interrupted`: readers retry those.
                return Err(io::Error::other("stopped"));
            }
            match self.stream.read(buf) {
                Ok(n) => {
                    self.last = Instant::now();
                    return Ok(n);
                }
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                    if self.last.elapsed() > self.stall {
                        let s = self.stall.as_secs_f32();
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            format!("the camera sent nothing for {s:.1} s"),
                        ));
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
}

/// A `Transfer-Encoding: chunked` body as a plain reader.
struct Chunked<R> {
    inner: R,
    left: usize,
    first: bool,
    done: bool,
}

impl<R: BufRead> Chunked<R> {
    fn new(inner: R) -> Self {
        Self { inner, left: 0, first: true, done: false }
    }
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut line = Vec::new();
            if !self.first {
                // The CRLF after the previous chunk's data.
                (&mut self.inner).take(MAX_LINE).read_until(b'\n', &mut line)?;
                line.clear();
            }
            self.first = false;
            (&mut self.inner).take(MAX_LINE).read_until(b'\n', &mut line)?;
            let text = String::from_utf8_lossy(&line);
            let size = text.split(';').next().unwrap_or("").trim();
            self.left = usize::from_str_radix(size, 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, format!("bad chunk size '{size}'")))?;
            if self.left == 0 {
                self.done = true;
                return Ok(0);
            }
        }
        let want = buf.len().min(self.left);
        let n = self.inner.read(&mut buf[..want])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n;
        Ok(n)
    }
}

/// An HTTP response head.
#[derive(Debug, Default)]
pub(crate) struct Head {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
}

impl Head {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn chunked(&self) -> bool {
        self.header("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked"))
    }

    /// The body's length, when the camera said (and did not use chunked encoding).
    pub fn length(&self) -> Option<usize> {
        if self.chunked() {
            return None;
        }
        self.header("content-length").and_then(|v| v.trim().parse().ok())
    }
}

/// One line without its line ending (at most [`MAX_LINE`] bytes); `None` at the end of the
/// stream.
fn line<R: BufRead>(r: &mut R, buf: &mut Vec<u8>) -> Result<Option<usize>, Failure> {
    buf.clear();
    let n = r.by_ref().take(MAX_LINE).read_until(b'\n', buf).map_err(io_failure)?;
    while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        buf.pop();
    }
    Ok((n > 0).then_some(n))
}

pub(crate) fn read_head<R: BufRead>(r: &mut R) -> Result<Head, Failure> {
    let mut buf = Vec::new();
    let Some(_) = line(r, &mut buf)? else { return Err(Failure::Lost("the camera closed the connection".into())) };
    let status_line = String::from_utf8_lossy(&buf).into_owned();
    let mut parts = status_line.splitn(3, ' ');
    let (proto, code, reason) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let status = code.parse().ok().filter(|_| proto.starts_with("HTTP/"));
    let Some(status) = status else {
        return Err(Failure::Broken(format!(
            "not an HTTP camera (it answered '{}')",
            status_line.chars().take(40).collect::<String>()
        )));
    };
    let mut head = Head { status, reason: reason.to_string(), headers: Vec::new() };
    loop {
        let Some(_) = line(r, &mut buf)? else { return Err(Failure::Lost("the camera closed the connection".into())) };
        if buf.is_empty() {
            return Ok(head);
        }
        if head.headers.len() >= MAX_HEADERS {
            return Err(Failure::Broken("the camera sent too many headers".into()));
        }
        let text = String::from_utf8_lossy(&buf);
        if let Some((k, v)) = text.split_once(':') {
            head.headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
}

/// The boundary of a `multipart/...; boundary=...` content type, without a leading `--`.
pub(crate) fn boundary(content_type: &str) -> Option<String> {
    let b = content_type.split(';').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        k.trim().eq_ignore_ascii_case("boundary").then(|| v.trim().trim_matches('"').to_string())
    })?;
    let b = b.strip_prefix("--").unwrap_or(&b).to_string();
    (!b.is_empty()).then_some(b)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Reads into `out` up to (not including) `delim`, consuming the delimiter. `Ok(false)` at the
/// end of the stream.
fn read_until_seq<R: BufRead>(r: &mut R, delim: &[u8], out: &mut Vec<u8>, max: usize) -> Result<bool, Failure> {
    out.clear();
    loop {
        let (used, found) = {
            let buf = r.fill_buf().map_err(io_failure)?;
            if buf.is_empty() {
                return Ok(false);
            }
            let before = out.len();
            let from = before.saturating_sub(delim.len() - 1);
            out.extend_from_slice(buf);
            match find(&out[from..], delim) {
                Some(p) => {
                    let end = from + p;
                    let used = end + delim.len() - before;
                    out.truncate(end);
                    (used, true)
                }
                None => (buf.len(), false),
            }
        };
        r.consume(used);
        if found {
            return Ok(true);
        }
        if out.len() > max {
            return Err(Failure::Broken(format!("a picture is over the {max} byte limit")));
        }
    }
}

pub(crate) fn is_jpeg(b: &[u8]) -> bool {
    b.len() > 4 && b[0] == 0xFF && b[1] == 0xD8
}

/// Reads the parts of an MJPEG stream and hands each JPEG to `deliver` with the time its
/// first byte arrived. Junk between parts is skipped; parts that are not JPEG pictures are
/// dropped. Returns when the stream ends (`Lost`), breaks (`Broken`) or `stop` is set (`Ok`).
pub(crate) fn read_stream<R: BufRead>(
    r: &mut R,
    boundary: &str,
    max: usize,
    stop: &AtomicBool,
    mut deliver: impl FnMut(Vec<u8>, Instant),
) -> Result<(), Failure> {
    let dashed = format!("--{boundary}");
    let delim = format!("\n--{boundary}");
    let ended = || Failure::Lost("the stream ended".into());
    let mut buf = Vec::new();
    let (mut bad, mut at_part) = (0u32, false);
    while !stop.load(Ordering::Relaxed) {
        if !at_part {
            let mut skipped = 0;
            loop {
                let n = line(r, &mut buf)?.ok_or_else(ended)?;
                if buf.starts_with(dashed.as_bytes()) {
                    if buf[dashed.len()..].starts_with(b"--") {
                        return Err(ended());
                    }
                    break;
                }
                // Some servers leave out the leading dashes.
                if buf == boundary.as_bytes() {
                    break;
                }
                skipped += n;
                if skipped > max {
                    return Err(Failure::Broken("the stream has no part boundaries".into()));
                }
            }
        }
        at_part = false;
        let mut started = None;
        let (mut length, mut headers) = (None, 0);
        loop {
            line(r, &mut buf)?.ok_or_else(ended)?;
            started.get_or_insert_with(Instant::now);
            if buf.is_empty() {
                break;
            }
            headers += 1;
            let text = String::from_utf8_lossy(&buf);
            if let Some((k, v)) = text.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    length = v.trim().parse::<usize>().ok();
                }
            }
            if headers > MAX_HEADERS {
                break;
            }
        }
        if headers > MAX_HEADERS {
            bad += 1;
            continue;
        }
        let mut body = Vec::new();
        match length {
            Some(n) if n > max => {
                return Err(Failure::Broken(format!("a picture of {n} bytes is over the {max} byte limit")));
            }
            Some(n) => {
                body.resize(n, 0);
                r.read_exact(&mut body).map_err(io_failure)?;
            }
            None => {
                if !read_until_seq(r, delim.as_bytes(), &mut body, max)? {
                    return Err(ended());
                }
                if body.last() == Some(&b'\r') {
                    body.pop();
                }
                // The rest of the boundary line: `--` closes the stream.
                line(r, &mut buf)?.ok_or_else(ended)?;
                if buf.starts_with(b"--") {
                    return Err(ended());
                }
                at_part = true;
            }
        }
        if is_jpeg(&body) {
            bad = 0;
            deliver(body, started.unwrap_or_else(Instant::now));
        } else {
            bad += 1;
        }
        if bad >= BAD_PARTS {
            return Err(Failure::Broken("the stream is not sending JPEG pictures".into()));
        }
    }
    Ok(())
}

/// A whole response body (a still picture), at most `max` bytes.
pub(crate) fn read_body<R: BufRead>(r: &mut R, length: Option<usize>, max: usize) -> Result<Vec<u8>, Failure> {
    let mut body = Vec::new();
    match length {
        Some(n) if n > max => {
            return Err(Failure::Broken(format!("a picture of {n} bytes is over the {max} byte limit")))
        }
        Some(n) => {
            body.resize(n, 0);
            r.read_exact(&mut body).map_err(io_failure)?;
        }
        None => {
            r.take(max as u64 + 1).read_to_end(&mut body).map_err(io_failure)?;
            if body.len() > max {
                return Err(Failure::Broken(format!("a picture is over the {max} byte limit")));
            }
        }
    }
    Ok(body)
}

fn connect(url: &Url, timeout: Duration) -> Result<TcpStream, Failure> {
    let addrs = (url.host.as_str(), url.port)
        .to_socket_addrs()
        .map_err(|e| Failure::Unreachable(format!("cannot find {}: {e}", url.label())))?;
    let mut last = format!("cannot find {}", url.label());
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(s) => return Ok(s),
            Err(e) => last = format!("cannot connect to {}: {e}", url.label()),
        }
    }
    Err(Failure::Unreachable(last))
}

/// Connects, asks for the address and reads the response head. The body reader undoes chunked
/// transfer encoding; it fails after `stall` without data, or once `stop` is set.
pub(crate) fn get<'a>(
    url: &Url,
    connect_timeout: Duration,
    stall: Duration,
    stop: &'a AtomicBool,
) -> Result<(Head, Box<dyn BufRead + 'a>), Failure> {
    let stream = connect(url, connect_timeout)?;
    let _ = stream.set_nodelay(true);
    stream.set_read_timeout(Some(POLL)).map_err(io_failure)?;
    stream.set_write_timeout(Some(connect_timeout)).map_err(io_failure)?;
    (&stream)
        .write_all(url.request().as_bytes())
        .map_err(|e| Failure::Unreachable(format!("cannot ask the camera: {e}")))?;
    let wire = Wire { stream, stop, stall, last: Instant::now() };
    let mut reader = BufReader::with_capacity(64 * 1024, wire);
    let head = read_head(&mut reader)?;
    let body: Box<dyn BufRead + 'a> =
        if head.chunked() { Box::new(BufReader::new(Chunked::new(reader))) } else { Box::new(reader) };
    Ok((head, body))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn parses_camera_addresses() {
        let u = Url::parse("http://192.168.1.40/stream").unwrap();
        assert_eq!(
            (u.host.as_str(), u.port, u.path.as_str(), u.auth.as_deref()),
            ("192.168.1.40", 80, "/stream", None)
        );
        assert_eq!(u.label(), "192.168.1.40");
        let u = Url::parse("http://admin:secret@lumencast-cam-1.local:8080?action=stream").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.path.as_str()), ("lumencast-cam-1.local", 8080, "/?action=stream"));
        assert_eq!(u.auth.as_deref(), Some("YWRtaW46c2VjcmV0"));
        assert!(u.request().contains("Authorization: Basic YWRtaW46c2VjcmV0\r\n"));
        assert!(u.request().starts_with("GET /?action=stream HTTP/1.1\r\nHost: lumencast-cam-1.local:8080\r\n"));
        let u = Url::parse("http://[::1]:81/video").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.label()), ("::1", 81, "[::1]:81".to_string()));
        for bad in ["https://cam/stream", "rtsp://cam", "http://", "http://cam:0/", "http://cam:99999/", "http://ca m/"]
        {
            assert!(Url::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn finds_the_boundary() {
        assert_eq!(boundary("multipart/x-mixed-replace; boundary=frame").as_deref(), Some("frame"));
        assert_eq!(boundary("multipart/x-mixed-replace;boundary=\"--myboundary\"").as_deref(), Some("myboundary"));
        assert_eq!(
            boundary("multipart/x-mixed-replace; Boundary=123456789000000000000987654321").as_deref(),
            Some("123456789000000000000987654321")
        );
        assert_eq!(boundary("multipart/x-mixed-replace"), None);
    }

    fn jpeg(tag: u8) -> Vec<u8> {
        vec![0xFF, 0xD8, 0xFF, 0xE0, tag, 0x00, 0xFF, 0xD9]
    }

    fn parts(input: &[u8], b: &str) -> (Vec<Vec<u8>>, Result<(), Failure>) {
        let mut got = Vec::new();
        let stop = AtomicBool::new(false);
        let result = read_stream(&mut Cursor::new(input), b, 1 << 20, &stop, |j, _| got.push(j));
        (got, result)
    }

    #[test]
    fn reads_parts_with_and_without_lengths_and_skips_junk() {
        let mut s = Vec::new();
        s.extend_from_slice(
            b"some preamble junk\r\n\r\n--frame\r\nContent-Type: image/jpeg\r\nContent-Length: 8\r\n\r\n",
        );
        s.extend_from_slice(&jpeg(1));
        s.extend_from_slice(b"\r\nrandom junk between parts\r\n--frame\r\nContent-Type: image/jpeg\r\n\r\n");
        s.extend_from_slice(&jpeg(2));
        s.extend_from_slice(b"\r\n--frame\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nhello\r\n");
        s.extend_from_slice(b"frame\r\nContent-Length: 8\r\n\r\n");
        s.extend_from_slice(&jpeg(3));
        s.extend_from_slice(b"\r\n--frame--\r\n");
        let (got, result) = parts(&s, "frame");
        assert_eq!(got, vec![jpeg(1), jpeg(2), jpeg(3)]);
        assert_eq!(result, Err(Failure::Lost("the stream ended".into())));
    }

    #[test]
    fn a_boundary_inside_a_picture_without_length_ends_it_and_garbage_is_bounded() {
        let mut s = b"--b\r\n\r\n".to_vec();
        s.extend_from_slice(&jpeg(1));
        s.extend_from_slice(b"\r\n--b\r\n\r\n");
        s.extend_from_slice(&jpeg(2));
        // The stream breaks off mid-picture.
        s.extend_from_slice(b"\r\n--b\r\nContent-Length: 100\r\n\r\n\xFF\xD8short");
        let (got, result) = parts(&s, "b");
        assert_eq!(got, vec![jpeg(1), jpeg(2)]);
        assert!(matches!(result, Err(Failure::Lost(_))));
        let noise: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        let (got, result) = parts(&noise, "b");
        assert!(got.is_empty());
        assert!(matches!(result, Err(Failure::Broken(_)) | Err(Failure::Lost(_))), "{result:?}");
        let huge = b"--b\r\nContent-Length: 99999999\r\n\r\n";
        assert!(matches!(parts(huge, "b").1, Err(Failure::Broken(m)) if m.contains("limit")));
        let mut not_jpeg = Vec::new();
        for _ in 0..BAD_PARTS {
            not_jpeg.extend_from_slice(b"--b\r\nContent-Length: 4\r\n\r\nnope\r\n");
        }
        assert!(matches!(parts(&not_jpeg, "b").1, Err(Failure::Broken(m)) if m.contains("JPEG")));
    }

    #[test]
    fn reads_response_heads_and_chunked_bodies() {
        let mut r = Cursor::new(b"HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n7;ext=1\r\npedia i\r\n0\r\n\r\n".to_vec());
        let head = read_head(&mut r).unwrap();
        assert_eq!((head.status, head.header("content-type")), (200, Some("image/jpeg")));
        let mut body = String::new();
        Chunked::new(r).read_to_string(&mut body).unwrap();
        assert_eq!(body, "Wikipedia i");
        let mut bad = Cursor::new(b"SSH-2.0-OpenSSH\r\n".to_vec());
        assert!(matches!(read_head(&mut bad), Err(Failure::Broken(_))));
        let mut bad = Cursor::new(b"HTTP/1.1 200 OK\r\nX: 1\r\n".to_vec());
        assert!(matches!(read_head(&mut bad), Err(Failure::Lost(_))));
        let mut chunks = Chunked::new(Cursor::new(b"zz\r\n".to_vec()));
        assert!(chunks.read_to_end(&mut Vec::new()).is_err());
    }
}
