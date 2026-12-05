//! The TCP side of the control protocol: the listener, the client and the line framing.
//!
//! One command per line (UTF-8, at most [`MAX_LINE`] bytes). Every command gets a reply: the
//! result text, then a line containing only `.`. Reply lines that start with `.` are sent with
//! an extra leading `.` (like SMTP) so they can never be mistaken for the end marker. Replies
//! to failed commands start with `error`.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Longest accepted command line in bytes (without the newline).
pub const MAX_LINE: usize = 4096;
/// Clients connected at the same time; more are turned away with an error.
pub const MAX_CLIENTS: usize = 32;

/// Longest accepted reply line on the client side.
pub const MAX_REPLY_LINE: usize = 1 << 20;

/// Turns one command line into a reply. Called from the connection threads.
pub type Handler = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// A command line waiting to be answered by the thread that owns the project.
pub struct Request {
    pub line: String,
    reply: mpsc::Sender<String>,
}

impl Request {
    /// Sends the reply back to the waiting client (ignored if it already gave up).
    pub fn reply(self, text: impl Into<String>) {
        let _ = self.reply.send(text.into());
    }

    /// Splits the request so the reply can be sent later, e.g. from another thread.
    pub fn into_parts(self) -> (String, mpsc::Sender<String>) {
        (self.line, self.reply)
    }
}

/// A [`Handler`] that forwards every line to the returned receiver and waits (up to
/// `timeout`) for its reply. The owner drains the receiver on its own thread, so the project is
/// never touched from a connection thread. `wake` is called after each request is queued, e.g.
/// to ask a UI to repaint.
pub fn channel_handler(
    wake: impl Fn() + Send + Sync + 'static,
    timeout: Duration,
) -> (Handler, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel::<Request>();
    let handler: Handler = Arc::new(move |line: &str| {
        let (reply, answer) = mpsc::channel();
        if tx.send(Request { line: line.to_string(), reply }).is_err() {
            return "error: the program is shutting down".into();
        }
        wake();
        match answer.recv_timeout(timeout) {
            Ok(text) => text,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                "error: no answer in time (is a file dialog open in the editor, or is it stuck?)".into()
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => "error: the command was dropped without an answer".into(),
        }
    });
    (handler, rx)
}

#[derive(Debug, PartialEq)]
pub enum Line {
    Text(String),
    TooLong,
    NotUtf8,
    Eof,
}

/// Reads one `\n`-terminated line, never buffering more than `max` bytes. An oversized line is
/// consumed up to its newline and reported as [`Line::TooLong`].
pub fn read_line_capped(reader: &mut impl BufRead, max: usize) -> io::Result<Line> {
    let mut buf = Vec::new();
    let mut too_long = false;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok(if buf.is_empty() && !too_long { Line::Eof } else { finish(buf, too_long) });
        }
        let (part, found) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (&chunk[..i], Some(i + 1)),
            None => (chunk, None),
        };
        if !too_long {
            if buf.len() + part.len() > max {
                too_long = true;
                buf = Vec::new();
            } else {
                buf.extend_from_slice(part);
            }
        }
        let used = found.unwrap_or(chunk.len());
        reader.consume(used);
        if found.is_some() {
            return Ok(finish(buf, too_long));
        }
    }
}

fn finish(mut buf: Vec<u8>, too_long: bool) -> Line {
    if too_long {
        return Line::TooLong;
    }
    if buf.last() == Some(&b'\r') {
        buf.pop();
    }
    String::from_utf8(buf).map_or(Line::NotUtf8, Line::Text)
}

/// Formats a reply for the wire: dot-stuffed lines followed by the `.` end marker.
pub fn encode_reply(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    for line in text.lines() {
        if line.starts_with('.') {
            out.push('.');
        }
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(".\n");
    out
}

/// A running TCP control listener.
pub struct ControlServer {
    pub addr: SocketAddr,
    busy: Arc<AtomicUsize>,
}

impl ControlServer {
    /// Binds to exactly `addr` and serves clients on background threads.
    pub fn spawn(addr: &str, handler: Handler) -> io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        let addr = listener.local_addr()?;
        let busy = Arc::new(AtomicUsize::new(0));
        let clients = Arc::new(AtomicUsize::new(0));
        let busy2 = busy.clone();
        std::thread::Builder::new().name("control-accept".into()).spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => accept(stream, &handler, &clients, &busy2),
                    Err(e) => log::warn!("control: accept failed: {e}"),
                }
            }
        })?;
        Ok(Self { addr, busy })
    }

    /// Waits (up to `timeout`) until no command is being answered, so a `quit` reply is
    /// delivered before the process exits.
    pub fn wait_idle(&self, timeout: Duration) {
        let end = Instant::now() + timeout;
        while self.busy.load(Ordering::SeqCst) > 0 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn accept(mut stream: TcpStream, handler: &Handler, clients: &Arc<AtomicUsize>, busy: &Arc<AtomicUsize>) {
    if clients.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
        clients.fetch_sub(1, Ordering::SeqCst);
        let _ = stream.write_all(encode_reply("error: too many control clients").as_bytes());
        return;
    }
    let (handler, clients, busy) = (handler.clone(), clients.clone(), busy.clone());
    let spawned = std::thread::Builder::new().name("control-client".into()).spawn(move || {
        let peer = stream.peer_addr().map_or_else(|_| "?".into(), |a| a.to_string());
        log::debug!("control: {peer} connected");
        if let Err(e) = serve(stream, &handler, &busy) {
            log::debug!("control: {peer}: {e}");
        }
        log::debug!("control: {peer} disconnected");
        clients.fetch_sub(1, Ordering::SeqCst);
    });
    if let Err(e) = spawned {
        log::warn!("control: could not start a client thread: {e}");
    }
}

/// Serves one client until it disconnects.
pub fn serve(stream: TcpStream, handler: &Handler, busy: &AtomicUsize) -> io::Result<()> {
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        let reply = match read_line_capped(&mut reader, MAX_LINE)? {
            Line::Eof => return Ok(()),
            Line::TooLong => format!("error: line too long (max {MAX_LINE} bytes)"),
            Line::NotUtf8 => "error: command is not valid UTF-8 text".into(),
            Line::Text(line) => {
                busy.fetch_add(1, Ordering::SeqCst);
                let reply = handler(&line);
                let sent = writer.write_all(encode_reply(&reply).as_bytes()).and_then(|_| writer.flush());
                busy.fetch_sub(1, Ordering::SeqCst);
                sent?;
                continue;
            }
        };
        writer.write_all(encode_reply(&reply).as_bytes())?;
    }
}

/// Client side: sends one command line and returns the reply lines (without the end marker).
pub fn request(addr: &str, line: &str, timeout: Duration) -> io::Result<Vec<String>> {
    request_checked(addr, line, timeout).map_err(|e| match e {
        RequestError::Connect(e) | RequestError::Broken(e) => e,
        RequestError::NoAnswer(_) => io::Error::new(io::ErrorKind::TimedOut, e.to_string()),
    })
}

/// Why a [`request`] failed: no connection, no answer in time, or a connection that broke.
#[derive(Debug)]
pub enum RequestError {
    /// Nothing listens at the address (or it is not a valid address).
    Connect(io::Error),
    /// Connected, but the reply did not come within the timeout.
    NoAnswer(Duration),
    /// Connected, then the connection broke or closed before the reply ended.
    Broken(io::Error),
}

impl std::fmt::Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RequestError::Connect(e) | RequestError::Broken(e) => write!(f, "{e}"),
            RequestError::NoAnswer(t) => write!(f, "no answer within {} s", t.as_secs_f32()),
        }
    }
}

impl std::error::Error for RequestError {}

/// Like [`request`], telling a refused connection, a timeout and a broken connection apart.
pub fn request_checked(addr: &str, line: &str, timeout: Duration) -> Result<Vec<String>, RequestError> {
    if line.contains('\n') || line.len() > MAX_LINE {
        return Err(RequestError::Connect(io::Error::new(
            io::ErrorKind::InvalidInput,
            "command must be one line of at most 4096 bytes",
        )));
    }
    let mut last_err = io::Error::new(io::ErrorKind::NotFound, format!("'{addr}' is not a valid address"));
    let mut stream = None;
    for a in addr.to_socket_addrs().map_err(RequestError::Connect)? {
        match TcpStream::connect_timeout(&a, timeout) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last_err = e,
        }
    }
    let stream = stream.ok_or(RequestError::Connect(last_err))?;
    let timed_out = |e: io::Error| match e.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => RequestError::NoAnswer(timeout),
        _ => RequestError::Broken(e),
    };
    stream.set_read_timeout(Some(timeout)).map_err(RequestError::Broken)?;
    (&stream).write_all(format!("{line}\n").as_bytes()).map_err(timed_out)?;
    let mut reader = BufReader::new(stream);
    let mut lines = Vec::new();
    loop {
        match read_line_capped(&mut reader, MAX_REPLY_LINE).map_err(timed_out)? {
            Line::Text(l) if l == "." => return Ok(lines),
            Line::Text(l) => lines.push(l.strip_prefix('.').map(str::to_string).unwrap_or(l)),
            Line::TooLong | Line::NotUtf8 => lines.push("<unreadable reply line>".into()),
            Line::Eof => {
                return Err(RequestError::Broken(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "the connection was closed before the reply ended",
                )))
            }
        }
    }
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
