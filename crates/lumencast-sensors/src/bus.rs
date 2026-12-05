//! The receiver threads: JSON lines on UDP, OSC on UDP and JSON on a WebSocket, all feeding
//! one [`State`] behind a short mutex. The host reads it with [`SensorBus::snapshot`] once a
//! frame; nothing here ever waits on the render loop or makes it wait.

use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::devices::{Origin, RateLimit, Transport};
use crate::mount::Mount;
use crate::protocol::{ProtocolError, MAX_MESSAGE_BYTES};
use crate::state::{CueEvent, Event, Listener, Snapshot, State, TouchEvent};

/// How often blocked receivers look at the stop flag.
pub(crate) const POLL: Duration = Duration::from_millis(100);

/// Where the bus listens and how strict it is. Every field has a default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BusConfig {
    /// Listen on 127.0.0.1 only: tools on this computer can send, the network cannot.
    pub only_this_computer: bool,
    /// The address to listen on when not `only_this_computer` (default 0.0.0.0: every network).
    pub host: IpAddr,
    /// JSON lines over UDP (default 9100; 0 picks a free port).
    pub udp_port: u16,
    /// JSON over WebSocket for browsers and phones (default 9101; `None` turns it off).
    pub websocket_port: Option<u16>,
    /// OSC over UDP (default 9000; `None` turns it off).
    pub osc_port: Option<u16>,
    pub rate_limit: RateLimit,
    /// Seconds after its newest valid message that a device still counts as live.
    pub live_seconds: f32,
    /// Where devices that send in their own frame are mounted, by device name.
    pub mounts: BTreeMap<String, Mount>,
}

impl Default for BusConfig {
    fn default() -> Self {
        Self {
            only_this_computer: false,
            host: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            udp_port: 9100,
            websocket_port: Some(9101),
            osc_port: Some(9000),
            rate_limit: RateLimit::default(),
            live_seconds: 1.0,
            mounts: BTreeMap::new(),
        }
    }
}

impl BusConfig {
    /// Every listener on 127.0.0.1 with a free port picked by the system (tests, tools).
    pub fn local_ephemeral() -> Self {
        Self { only_this_computer: true, udp_port: 0, websocket_port: Some(0), osc_port: Some(0), ..Self::default() }
    }

    fn ip(&self) -> IpAddr {
        if self.only_this_computer {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        } else {
            self.host
        }
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) type Shared = Arc<Mutex<State>>;

/// The sensor bus: listens in the background from [`SensorBus::start`] until dropped.
pub struct SensorBus {
    state: Shared,
    stop: Arc<AtomicBool>,
    config: BusConfig,
}

impl SensorBus {
    /// Starts listening. Never fails: a port that cannot be opened (already in use, say) is
    /// reported in [`Snapshot::listeners`] and the other listeners still run.
    pub fn start(config: BusConfig) -> SensorBus {
        let live = Duration::from_secs_f32(config.live_seconds.clamp(0.05, 60.0));
        let state: Shared = Arc::new(Mutex::new(State::new(config.rate_limit, live, config.mounts.clone())));
        let stop = Arc::new(AtomicBool::new(false));
        let ip = config.ip();
        let mut listeners = Vec::new();

        let wanted = SocketAddr::new(ip, config.udp_port);
        listeners.push(spawn_udp(Transport::Udp, wanted, &state, &stop));
        if let Some(port) = config.osc_port {
            listeners.push(spawn_udp(Transport::Osc, SocketAddr::new(ip, port), &state, &stop));
        }
        if let Some(port) = config.websocket_port {
            let wanted = SocketAddr::new(ip, port);
            let bound = TcpListener::bind(wanted).and_then(|l| {
                l.set_nonblocking(true)?;
                Ok((l.local_addr()?, l))
            });
            listeners.push(match bound {
                Ok((addr, l)) => {
                    let (s, st) = (state.clone(), stop.clone());
                    spawned(Transport::WebSocket, wanted, addr, "sensor-ws", move || crate::ws::serve(&l, &s, &st))
                }
                Err(e) => failed(Transport::WebSocket, wanted, &e),
            });
        }
        lock(&state).listeners = listeners;
        SensorBus { state, stop, config }
    }

    pub fn config(&self) -> &BusConfig {
        &self.config
    }

    /// Everything the bus knows right now (a short lock and a copy; fine every frame).
    pub fn snapshot(&self) -> Snapshot {
        lock(&self.state).snapshot(Instant::now())
    }

    /// Touches received since the last call (at most 256 are kept).
    pub fn take_touches(&self) -> Vec<TouchEvent> {
        lock(&self.state).take_touches()
    }

    /// Cue triggers received since the last call (at most 64 are kept).
    pub fn take_cues(&self) -> Vec<CueEvent> {
        lock(&self.state).take_cues()
    }

    /// Valid messages received since the last call, for logs (at most 1024 are kept).
    pub fn take_events(&self) -> Vec<Event> {
        lock(&self.state).take_events()
    }

    /// Places a device in the room (`None`: its own frame is taken as the room frame).
    /// Applies from its next message.
    pub fn set_mount(&self, device: &str, mount: Option<Mount>) {
        let mut s = lock(&self.state);
        match mount {
            Some(m) => s.mounts.insert(device.to_string(), m),
            None => s.mounts.remove(device),
        };
    }

    /// Every device's mount as it is now (the config's plus [`SensorBus::set_mount`]'s), to
    /// save with the project.
    pub fn mounts(&self) -> BTreeMap<String, Mount> {
        lock(&self.state).mounts.clone()
    }

    /// The address a listener actually bound, once it is running.
    pub fn local_addr(&self, transport: Transport) -> Option<SocketAddr> {
        lock(&self.state).listeners.iter().find(|l| l.transport == transport).and_then(|l| l.bound)
    }
}

impl Drop for SensorBus {
    /// Stops the receivers; they notice within [`POLL`] and close their sockets.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn failed(transport: Transport, wanted: SocketAddr, e: &io::Error) -> Listener {
    log::warn!("sensor bus: cannot listen for {} on {wanted}: {e}", transport.label());
    Listener { transport, wanted, bound: None, error: Some(format!("cannot listen on {wanted}: {e}")) }
}

fn spawned(
    transport: Transport,
    wanted: SocketAddr,
    bound: SocketAddr,
    name: &str,
    f: impl FnOnce() + Send + 'static,
) -> Listener {
    match thread::Builder::new().name(name.into()).spawn(f) {
        Ok(_) => {
            log::info!("sensor bus: listening for {} on {bound}", transport.label());
            Listener { transport, wanted, bound: Some(bound), error: None }
        }
        Err(e) => failed(transport, wanted, &e),
    }
}

fn spawn_udp(transport: Transport, wanted: SocketAddr, state: &Shared, stop: &Arc<AtomicBool>) -> Listener {
    let socket = UdpSocket::bind(wanted).and_then(|s| {
        s.set_read_timeout(Some(POLL))?;
        Ok((s.local_addr()?, s))
    });
    match socket {
        Ok((addr, socket)) => {
            let (s, st) = (state.clone(), stop.clone());
            spawned(transport, wanted, addr, "sensor-udp", move || receive_udp(&socket, transport, &s, &st))
        }
        Err(e) => failed(transport, wanted, &e),
    }
}

fn receive_udp(socket: &UdpSocket, transport: Transport, state: &Shared, stop: &AtomicBool) {
    // One byte more than the limit, so an oversized datagram is seen as oversized.
    let mut buf = vec![0u8; MAX_MESSAGE_BYTES + 1];
    while !stop.load(Ordering::Relaxed) {
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                let origin = Origin::new(transport, from);
                let data = &buf[..n];
                let now = Instant::now();
                if transport == Transport::Osc {
                    let parsed = crate::osc::parse_packet(data);
                    lock(state).ingest_parsed(origin, parsed, now);
                } else {
                    let parsed = crate::protocol::parse_lines_attributed(data);
                    lock(state).ingest_parsed(origin, parsed, now);
                }
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            // Windows reports an earlier send's ICMP "port unreachable" on the next receive.
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Err(e) => {
                log::warn!("sensor bus: {} receive failed: {e}", transport.label());
                thread::sleep(POLL);
            }
        }
    }
}

/// Records a message that could not be read at all (a broken WebSocket frame, say).
pub(crate) fn refuse(state: &Shared, origin: Origin, error: ProtocolError) {
    lock(state).refuse(origin, error, Instant::now());
}
