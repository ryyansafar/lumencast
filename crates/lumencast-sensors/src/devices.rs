//! The devices the bus has heard from: what they are, whether they are live, what they sent
//! last, and a per-device rate limit.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::mount::Mount;
use crate::types::SourceKind;

/// How the bus received a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    /// JSON lines over UDP.
    Udp,
    /// JSON lines over a WebSocket.
    WebSocket,
    /// OSC over UDP.
    Osc,
}

impl Transport {
    pub fn label(self) -> &'static str {
        match self {
            Transport::Udp => "udp",
            Transport::WebSocket => "ws",
            Transport::Osc => "osc",
        }
    }
}

/// Where a message came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    pub transport: Transport,
    pub addr: SocketAddr,
}

impl Origin {
    pub fn new(transport: Transport, addr: SocketAddr) -> Self {
        Self { transport, addr }
    }

    /// The device name used for messages that do not name one, e.g. `udp 192.168.1.20:4210`.
    pub fn label(&self) -> String {
        format!("{} {}", self.transport.label(), self.addr)
    }
}

/// What the Inputs panel shows for a device.
#[derive(Clone, Debug, PartialEq)]
pub enum DeviceStatus {
    /// A valid message arrived within the live window (1 s by default).
    Live,
    /// Nothing valid for longer than that.
    Silent,
    /// Its newest message was refused, and why.
    Error(String),
}

/// A token bucket: `per_second` messages on average, bursts of up to `burst`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RateLimit {
    pub per_second: f32,
    pub burst: f32,
}

impl Default for RateLimit {
    /// Plenty for a 30 fps pose stream plus a few sensors on one device.
    fn default() -> Self {
        Self { per_second: 200.0, burst: 400.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bucket {
    tokens: f32,
    at: Instant,
}

impl Bucket {
    pub fn full(limit: &RateLimit, now: Instant) -> Self {
        Self { tokens: limit.burst, at: now }
    }

    /// Takes one token if there is one.
    pub fn take(&mut self, limit: &RateLimit, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.at).as_secs_f32();
        self.tokens = (self.tokens + dt * limit.per_second).min(limit.burst);
        self.at = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// One device, as of the last [`crate::Snapshot`].
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// The name it sends (`radar-1`), or its address for anonymous senders.
    pub name: String,
    /// From `hello`.
    pub kind: Option<String>,
    pub firmware: Option<String>,
    pub caps: Vec<String>,
    /// A camera's stream URL, from `hello`.
    pub url: Option<String>,
    /// What its people count as in the merger.
    pub source: SourceKind,
    pub transport: Transport,
    pub address: SocketAddr,
    pub first_seen: Instant,
    /// The newest valid message.
    pub last_message: Option<Instant>,
    pub messages: u64,
    /// Refused as malformed, invalid or too large.
    pub bad_messages: u64,
    /// Dropped because the device sent faster than its rate limit.
    pub rate_limited: u64,
    /// Why the newest message was refused; cleared by the next valid one.
    pub last_error: Option<String>,
    /// A short summary of the newest message, e.g. `2 people` or `distance 1.23`.
    pub preview: String,
    /// Where it is mounted, if it has been placed in the room.
    pub mount: Option<Mount>,
    /// As of the snapshot.
    pub status: DeviceStatus,
}

impl Device {
    pub(crate) fn new(name: String, origin: Origin, now: Instant) -> Self {
        Self {
            name,
            kind: None,
            firmware: None,
            caps: Vec::new(),
            url: None,
            source: SourceKind::External,
            transport: origin.transport,
            address: origin.addr,
            first_seen: now,
            last_message: None,
            messages: 0,
            bad_messages: 0,
            rate_limited: 0,
            last_error: None,
            preview: String::new(),
            mount: None,
            status: DeviceStatus::Silent,
        }
    }

    /// The status at `now`, with valid messages counting as live for `live`.
    pub fn status_at(&self, now: Instant, live: Duration) -> DeviceStatus {
        if let Some(e) = &self.last_error {
            return DeviceStatus::Error(e.clone());
        }
        match self.last_message {
            Some(t) if now.saturating_duration_since(t) <= live => DeviceStatus::Live,
            _ => DeviceStatus::Silent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_allow_bursts_then_the_average_rate() {
        let limit = RateLimit { per_second: 10.0, burst: 5.0 };
        let t0 = Instant::now();
        let mut b = Bucket::full(&limit, t0);
        assert_eq!((0..8).filter(|_| b.take(&limit, t0)).count(), 5, "the burst");
        assert!(!b.take(&limit, t0 + Duration::from_millis(50)), "half a token after 50 ms");
        assert!(b.take(&limit, t0 + Duration::from_millis(100)));
        // A steady 20/s sender gets about 10/s through.
        let passed = (1..=200).filter(|i| b.take(&limit, t0 + Duration::from_millis(100 + 50 * i))).count();
        assert!((99..=101).contains(&passed), "{passed}");
        // Idle refills only up to the burst.
        let later = t0 + Duration::from_secs(100);
        assert_eq!((0..8).filter(|_| b.take(&limit, later)).count(), 5);
    }

    #[test]
    fn status_follows_the_newest_message() {
        let t0 = Instant::now();
        let live = Duration::from_secs(1);
        let origin = Origin::new(Transport::Udp, "127.0.0.1:5000".parse().unwrap());
        let mut d = Device::new("radar-1".into(), origin, t0);
        assert_eq!(d.status_at(t0, live), DeviceStatus::Silent, "nothing valid yet");
        d.last_message = Some(t0);
        assert_eq!(d.status_at(t0 + Duration::from_millis(999), live), DeviceStatus::Live);
        assert_eq!(d.status_at(t0 + Duration::from_millis(1001), live), DeviceStatus::Silent);
        d.last_error = Some("bad".into());
        assert_eq!(d.status_at(t0, live), DeviceStatus::Error("bad".into()));
        assert_eq!(origin.label(), "udp 127.0.0.1:5000");
    }
}
