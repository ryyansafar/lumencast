//! lumencast sensors: the sensor bus. People, poses, touches and named values arrive from
//! ESP32 sensors, phones, browsers and tools such as MediaPipe or TouchDesigner, and come out
//! in room metres.
//!
//! - [`SensorBus`] listens on UDP 9100 (JSON lines), a WebSocket on 9101 and OSC on UDP 9000
//!   in background threads; the host takes a [`Snapshot`] each frame. The protocol is in
//!   `PROTOCOL.md`; every message is validated and rate-limited per device, and garbage is
//!   counted, never trusted.
//! - [`Device`]s appear on `hello` or their first message, with a Live / Silent / Error
//!   status, a preview of their newest message and an optional [`Mount`] that turns their own
//!   frame into the room's.
//! - [`PeopleMerger`] merges people from every source (webcam tracker, pose, radar, external
//!   tools) into one list with stable ids, smoothing, prediction and a primary viewer.
//!
//! Room coordinates: x to the right along the main wall, y up, z out of the wall, in metres,
//! with the origin at the bottom-left of the main wall on the floor.

mod bus;
mod devices;
mod filter;
mod merger;
mod mount;
mod osc;
pub mod protocol;
mod state;
mod types;
mod ws;

pub use bus::{BusConfig, SensorBus};
pub use devices::{Device, DeviceStatus, Origin, RateLimit, Transport};
pub use filter::OneEuro;
pub use glam::{Vec2, Vec3};
pub use merger::{MergerConfig, PeopleMerger, SourceWeights};
pub use mount::Mount;
pub use osc::parse_osc;
pub use protocol::{CueAction, CueMsg, Message, ProtocolError};
pub use state::{CueEvent, Event, Listener, PeopleFrame, PoseFrame, Snapshot, TouchEvent, ValueReading, MAX_DEVICES};
pub use types::{
    Joint, Keypoint, KeypointLayout, Keypoints2D, RoomPerson, SourceId, SourceKind, Touch, TouchAt, TouchPhase, Value,
};

/// Default ports.
pub const UDP_PORT: u16 = 9100;
pub const WEBSOCKET_PORT: u16 = 9101;
pub const OSC_PORT: u16 = 9000;
