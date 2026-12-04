//! The WebSocket endpoint (`ws://<host>:9101`): browsers and phones send the same JSON lines
//! as text (or binary) messages, one thread per connection.

use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, HandshakeError, Message};

use crate::bus::{lock, refuse, Shared, POLL};
use crate::devices::{Origin, Transport};
use crate::protocol::{parse_lines_attributed, ProtocolError, MAX_MESSAGE_BYTES};

/// Connections served at once; more are closed straight away.
const MAX_CLIENTS: usize = 32;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) fn serve(listener: &TcpListener, state: &Shared, stop: &Arc<AtomicBool>) {
    let clients = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, addr)) => {
                if clients.load(Ordering::Relaxed) >= MAX_CLIENTS {
                    log::warn!("sensor bus: refusing WebSocket from {addr}: {MAX_CLIENTS} clients already connected");
                    continue;
                }
                clients.fetch_add(1, Ordering::Relaxed);
                let (s, st, c) = (state.clone(), stop.clone(), clients.clone());
                let spawned = thread::Builder::new().name("sensor-ws-client".into()).spawn(move || {
                    client(stream, addr, &s, &st);
                    c.fetch_sub(1, Ordering::Relaxed);
                });
                if spawned.is_err() {
                    clients.fetch_sub(1, Ordering::Relaxed);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                log::warn!("sensor bus: WebSocket accept failed: {e}");
                thread::sleep(POLL);
            }
        }
    }
}

fn client(stream: TcpStream, addr: SocketAddr, state: &Shared, stop: &AtomicBool) {
    let origin = Origin::new(Transport::WebSocket, addr);
    // Accepted sockets inherit the listener's non-blocking mode on some systems.
    if stream.set_nonblocking(false).and_then(|()| stream.set_read_timeout(Some(POLL))).is_err() {
        return;
    }
    let _ = stream.set_nodelay(true);
    let config =
        WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE_BYTES)).max_frame_size(Some(MAX_MESSAGE_BYTES));
    let began = Instant::now();
    let mut handshake = tungstenite::accept_with_config(stream, Some(config));
    let mut ws = loop {
        match handshake {
            Ok(ws) => break ws,
            Err(HandshakeError::Interrupted(mid))
                if began.elapsed() < HANDSHAKE_TIMEOUT && !stop.load(Ordering::Relaxed) =>
            {
                handshake = mid.handshake();
            }
            Err(e) => {
                log::debug!("sensor bus: no WebSocket handshake from {addr}: {e}");
                return;
            }
        }
    };
    log::info!("sensor bus: WebSocket client {addr} connected");
    let ingest = |data: &[u8]| {
        let parsed = parse_lines_attributed(data);
        lock(state).ingest_parsed(origin, parsed, Instant::now());
    };
    while !stop.load(Ordering::Relaxed) {
        match ws.read() {
            Ok(Message::Text(t)) => ingest(t.as_bytes()),
            Ok(Message::Binary(b)) => ingest(&b),
            // Pings are answered by tungstenite itself.
            Ok(_) => {}
            Err(Error::Io(e)) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(Error::ConnectionClosed | Error::AlreadyClosed) => return,
            Err(Error::Capacity(e)) => {
                refuse(state, origin, ProtocolError::TooLarge(MAX_MESSAGE_BYTES + 1));
                log::debug!("sensor bus: closing WebSocket {addr}: {e}");
                break;
            }
            Err(e) => {
                log::debug!("sensor bus: WebSocket {addr} ended: {e}");
                return;
            }
        }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
}
