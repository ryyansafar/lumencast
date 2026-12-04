//! The open protocol: one JSON object per line (see `PROTOCOL.md`). Parsing never panics; every
//! message is checked for size, finite numbers and sane ranges before anything uses it.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::types::{Keypoint, KeypointLayout, Keypoints2D, TouchPhase};

/// The largest datagram or WebSocket message accepted, in bytes.
pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;
/// Device, camera and value names: 1..=64 bytes of printable text.
pub const MAX_NAME_BYTES: usize = 64;
/// People in one `people` message.
pub const MAX_PEOPLE: usize = 32;
/// People in one `pose` message.
pub const MAX_POSES: usize = 16;
/// Positions further than this from the origin (metres) are rejected.
pub const MAX_DISTANCE: f32 = 100.0;
/// Pictures wider or taller than this (pixels) are rejected.
pub const MAX_PICTURE: u32 = 16384;
/// Named values beyond ±this are rejected.
pub const MAX_VALUE: f32 = 1.0e9;
/// Capabilities in a `hello`, and the length of its stream URL.
const MAX_CAPS: usize = 16;
const MAX_URL_BYTES: usize = 256;

/// Why a message was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum ProtocolError {
    /// More than [`MAX_MESSAGE_BYTES`].
    TooLarge(usize),
    /// Not JSON, not an object, unknown `type`, or a field of the wrong kind.
    Malformed(String),
    /// Well formed but a value is not finite or out of range.
    Invalid(String),
    /// The device sends faster than its rate limit.
    RateLimited,
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtocolError::TooLarge(n) => write!(f, "message too large ({n} bytes, at most {MAX_MESSAGE_BYTES})"),
            ProtocolError::Malformed(m) => write!(f, "malformed message: {m}"),
            ProtocolError::Invalid(m) => write!(f, "invalid message: {m}"),
            ProtocolError::RateLimited => write!(f, "sending too fast"),
        }
    }
}

impl std::error::Error for ProtocolError {}

/// One message of the protocol.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Message {
    Hello(Hello),
    People(PeopleMsg),
    Pose(PoseMsg),
    Touch(TouchMsg),
    Value(ValueMsg),
    Cue(CueMsg),
}

/// What a `cue` message asks the show to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CueAction {
    /// The next cue.
    Go,
    /// The cue before the current one.
    Back,
    /// The cue `number`.
    Jump,
    /// Stop the follow timers.
    Release,
    /// Blackout `on` (true) or off (false).
    Blackout,
}

/// A remote trigger for the cue list (show control desks, OSC apps, the phone remote).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CueMsg {
    /// Optional: without it the sender's address names the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    pub action: CueAction,
    /// The cue number, for `jump`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f32>,
    /// For `blackout`: on or off (never a toggle, so a repeated message is harmless).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    /// The phone remote's PIN. The host decides whether triggers need one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
}

/// Cue numbers run up to this.
pub const MAX_CUE_NUMBER: f32 = 9999.0;
/// A PIN is at most this many digits.
pub const MAX_PIN_DIGITS: usize = 12;

impl CueMsg {
    pub fn new(action: CueAction) -> Self {
        Self { device: None, action, number: None, on: None, pin: None }
    }
}

/// A device introduces itself (every couple of seconds, so it is listed even when idle).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub device: String,
    /// What it is: `ld2450`, `esp32-cam`, `sensor-node`, `mediapipe`, ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Firmware or tool version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fw: Option<String>,
    /// What it sends: `people`, `pose`, `touch`, `value:distance`, `mjpeg`, ...
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caps: Vec<String>,
    /// A camera's MJPEG stream, e.g. `http://192.168.1.40/stream`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Which frame `people` positions are in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameSpace {
    /// Room metres: the sender did the calibration.
    #[default]
    Room,
    /// The device's own frame (x right, y up, z ahead), turned into room metres with the
    /// device's mounting transform.
    Device,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PeopleMsg {
    pub device: String,
    /// The sender's frame number, if it counts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u64>,
    /// The sender's clock in seconds (informational; arrival time is what counts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<f64>,
    #[serde(default)]
    pub frame_space: FrameSpace,
    /// Everyone the device sees now; an empty list means nobody.
    pub people: Vec<WirePerson>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WirePerson {
    pub id: u64,
    pub x: f32,
    /// Height of the feet; leave out for someone on the floor (radar, ToF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    pub z: f32,
    /// Head height above the floor in metres, in both frame spaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_y: Option<f32>,
    /// Left and right hand `[x, y, z]` (or `null`), in the message's frame space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hands: Vec<Option<[f32; 3]>>,
    /// 0..1, default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PoseMsg {
    pub camera: String,
    pub width: u32,
    pub height: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<f64>,
    pub people: Vec<WirePose>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WirePose {
    pub id: u64,
    /// `[x, y, score]` (or `[x, y]`, score 1) in pixels, top-left origin, y down.
    pub keypoints: Vec<Vec<f32>>,
    pub layout: KeypointLayout,
}

/// A touch: either `u`/`v` on a surface or `x`/`y`/`z` in room metres.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TouchMsg {
    /// Optional: without it the sender's address names the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(default)]
    pub id: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f32>,
    /// 0..1, default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure: Option<f32>,
    #[serde(default)]
    pub phase: TouchPhase,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ValueMsg {
    /// Optional: without it the sender's address names the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    pub name: String,
    pub value: f32,
}

impl Message {
    /// The device the message names (`None` for touches and values sent without one).
    pub fn device(&self) -> Option<&str> {
        match self {
            Message::Hello(h) => Some(&h.device),
            Message::People(p) => Some(&p.device),
            Message::Pose(p) => Some(&p.camera),
            Message::Touch(t) => t.device.as_deref(),
            Message::Value(v) => v.device.as_deref(),
            Message::Cue(c) => c.device.as_deref(),
        }
    }

    /// One JSON line (without the newline).
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Checks every number and name; see the limits at the top of this module.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        match self {
            Message::Hello(h) => {
                name("device", &h.device)?;
                for (what, s) in [("kind", &h.kind), ("fw", &h.fw)] {
                    if let Some(s) = s {
                        name(what, s)?;
                    }
                }
                if h.caps.len() > MAX_CAPS {
                    return invalid(format!("more than {MAX_CAPS} caps"));
                }
                h.caps.iter().try_for_each(|c| name("cap", c))?;
                if let Some(url) = &h.url {
                    let ok = url.len() <= MAX_URL_BYTES
                        && (url.starts_with("http://") || url.starts_with("https://"))
                        && !url.chars().any(|c| c.is_control() || c.is_whitespace());
                    if !ok {
                        return invalid("url must be an http:// address of at most 256 characters");
                    }
                }
                Ok(())
            }
            Message::People(p) => {
                name("device", &p.device)?;
                time(p.t)?;
                if p.people.len() > MAX_PEOPLE {
                    return invalid(format!("more than {MAX_PEOPLE} people"));
                }
                for person in &p.people {
                    coord("x", person.x)?;
                    coord("z", person.z)?;
                    if let Some(y) = person.y {
                        coord("y", y)?;
                    }
                    if let Some(h) = person.head_y {
                        range("head_y", h, 0.0, 4.0)?;
                    }
                    if person.hands.len() > 2 {
                        return invalid("at most 2 hands");
                    }
                    for hand in person.hands.iter().flatten() {
                        hand.iter().try_for_each(|&c| coord("hand", c))?;
                    }
                    if let Some(c) = person.confidence {
                        range("confidence", c, 0.0, 1.0)?;
                    }
                }
                Ok(())
            }
            Message::Pose(p) => {
                name("camera", &p.camera)?;
                time(p.t)?;
                for (what, size) in [("width", p.width), ("height", p.height)] {
                    if size == 0 || size > MAX_PICTURE {
                        return invalid(format!("{what} {size} is not 1..={MAX_PICTURE}"));
                    }
                }
                if p.people.len() > MAX_POSES {
                    return invalid(format!("more than {MAX_POSES} poses"));
                }
                let (w, h) = (p.width as f32, p.height as f32);
                for pose in &p.people {
                    if pose.keypoints.len() != pose.layout.count() {
                        let (n, want) = (pose.keypoints.len(), pose.layout.count());
                        return invalid(format!("{n} keypoints, the layout has {want}"));
                    }
                    for k in &pose.keypoints {
                        let [x, y, rest @ ..] = k.as_slice() else { return invalid("a keypoint needs [x, y, score]") };
                        if rest.len() > 1 {
                            return invalid("a keypoint is [x, y, score]");
                        }
                        // Tools report joints a little outside the picture; far outside is garbage.
                        range("keypoint x", *x, -w, 2.0 * w)?;
                        range("keypoint y", *y, -h, 2.0 * h)?;
                        if let Some(s) = rest.first() {
                            range("score", *s, 0.0, 1.0)?;
                        }
                    }
                }
                Ok(())
            }
            Message::Touch(t) => {
                if let Some(d) = &t.device {
                    name("device", d)?;
                }
                match (t.u, t.v, t.x, t.y, t.z) {
                    (Some(u), Some(v), None, None, None) => {
                        range("u", u, 0.0, 1.0)?;
                        range("v", v, 0.0, 1.0)?;
                    }
                    (None, None, Some(x), Some(y), Some(z)) => [x, y, z].iter().try_for_each(|&c| coord("x/y/z", c))?,
                    _ => return invalid("a touch needs u and v, or x, y and z"),
                }
                if let Some(p) = t.pressure {
                    range("pressure", p, 0.0, 1.0)?;
                }
                Ok(())
            }
            Message::Value(v) => {
                if let Some(d) = &v.device {
                    name("device", d)?;
                }
                name("name", &v.name)?;
                range("value", v.value, -MAX_VALUE, MAX_VALUE)
            }
            Message::Cue(c) => {
                if let Some(d) = &c.device {
                    name("device", d)?;
                }
                if let Some(pin) = &c.pin {
                    if pin.is_empty() || pin.len() > MAX_PIN_DIGITS || !pin.bytes().all(|b| b.is_ascii_digit()) {
                        return invalid(format!("pin must be 1..={MAX_PIN_DIGITS} digits"));
                    }
                }
                match (c.action, c.number, c.on) {
                    (CueAction::Jump, Some(n), _) if n.is_finite() && n > 0.0 && n <= MAX_CUE_NUMBER => Ok(()),
                    (CueAction::Jump, Some(n), _) => invalid(format!("cue number {n} is outside 0..={MAX_CUE_NUMBER}")),
                    (CueAction::Jump, None, _) => invalid("jump needs a cue number"),
                    (CueAction::Blackout, _, None) => invalid("blackout needs on: true or false"),
                    _ => Ok(()),
                }
            }
        }
    }
}

impl PoseMsg {
    /// The poses as [`Keypoints2D`] (call after [`Message::validate`]).
    pub fn keypoints(&self) -> Vec<Keypoints2D> {
        self.people
            .iter()
            .map(|p| Keypoints2D {
                camera: self.camera.clone(),
                width: self.width,
                height: self.height,
                id: p.id,
                layout: p.layout,
                points: p
                    .keypoints
                    .iter()
                    .map(|k| Keypoint {
                        x: k.first().copied().unwrap_or(0.0),
                        y: k.get(1).copied().unwrap_or(0.0),
                        score: k.get(2).copied().unwrap_or(1.0),
                    })
                    .collect(),
            })
            .collect()
    }
}

fn invalid<T>(why: impl Into<String>) -> Result<T, ProtocolError> {
    Err(ProtocolError::Invalid(why.into()))
}

fn name(what: &str, s: &str) -> Result<(), ProtocolError> {
    if s.is_empty() || s.len() > MAX_NAME_BYTES || s.chars().any(char::is_control) {
        return invalid(format!("{what} must be 1..={MAX_NAME_BYTES} bytes of printable text"));
    }
    Ok(())
}

fn range(what: &str, v: f32, lo: f32, hi: f32) -> Result<(), ProtocolError> {
    if !v.is_finite() {
        return invalid(format!("{what} is not a finite number"));
    }
    if v < lo || v > hi {
        return invalid(format!("{what} {v} is outside {lo}..={hi}"));
    }
    Ok(())
}

fn coord(what: &str, v: f32) -> Result<(), ProtocolError> {
    range(what, v, -MAX_DISTANCE, MAX_DISTANCE)
}

fn time(t: Option<f64>) -> Result<(), ProtocolError> {
    match t {
        Some(t) if !t.is_finite() => invalid("t is not a finite number"),
        _ => Ok(()),
    }
}

/// A parse result that remembers which device a refused message claimed to come from (when
/// it was readable enough to tell), so its bad-message count goes to the right device.
pub(crate) type Attributed = Result<Message, (ProtocolError, Option<String>)>;

/// Parses and validates one JSON line.
pub fn parse_line(line: &[u8]) -> Result<Message, ProtocolError> {
    parse_attributed(line).map_err(|(e, _)| e)
}

pub(crate) fn parse_attributed(line: &[u8]) -> Attributed {
    if line.len() > MAX_MESSAGE_BYTES {
        return Err((ProtocolError::TooLarge(line.len()), None));
    }
    let message: Message = serde_json::from_slice(line).map_err(|e| (ProtocolError::Malformed(e.to_string()), None))?;
    match message.validate() {
        Ok(()) => Ok(message),
        Err(e) => Err((e, message.device().filter(|d| name("device", d).is_ok()).map(str::to_string))),
    }
}

/// Parses a datagram or WebSocket message holding one or more JSON lines; blank lines are
/// skipped. A message over [`MAX_MESSAGE_BYTES`] yields one error and nothing else.
pub fn parse_lines(data: &[u8]) -> Vec<Result<Message, ProtocolError>> {
    parse_lines_attributed(data).into_iter().map(|r| r.map_err(|(e, _)| e)).collect()
}

pub(crate) fn parse_lines_attributed(data: &[u8]) -> Vec<Attributed> {
    if data.len() > MAX_MESSAGE_BYTES {
        return vec![Err((ProtocolError::TooLarge(data.len()), None))];
    }
    data.split(|&b| b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .filter(|l| !l.iter().all(u8::is_ascii_whitespace))
        .map(parse_attributed)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(s: &str) -> Message {
        parse_line(s.as_bytes()).unwrap_or_else(|e| panic!("{s}: {e}"))
    }

    fn bad(s: &str) -> ProtocolError {
        parse_line(s.as_bytes()).expect_err(s)
    }

    fn keypoints(n: usize) -> String {
        vec!["[100.5,200,0.9]"; n].join(",")
    }

    #[test]
    fn parses_every_message_type() {
        assert_eq!(
            ok(r#"{"type":"hello","device":"radar-1","kind":"ld2450","fw":"0.1"}"#),
            Message::Hello(Hello {
                device: "radar-1".into(),
                kind: Some("ld2450".into()),
                fw: Some("0.1".into()),
                ..Default::default()
            })
        );
        let Message::People(p) = ok(r#"{"type":"people","device":"radar-1","frame":7,"t":12.5,"frame_space":"device",
            "people":[{"id":1,"x":0.5,"z":2.0},{"id":2,"x":-1,"y":0,"z":3,"head_y":1.7,"hands":[[0,1,2],null],"confidence":0.5}]}"#)
        else {
            panic!()
        };
        assert_eq!((p.frame, p.frame_space, p.people.len()), (Some(7), FrameSpace::Device, 2));
        assert_eq!(p.people[1].hands, vec![Some([0.0, 1.0, 2.0]), None]);
        let Message::People(p) = ok(r#"{"type":"people","device":"td","people":[]}"#) else { panic!() };
        assert_eq!(p.frame_space, FrameSpace::Room, "room is the default");

        let line = format!(
            r#"{{"type":"pose","camera":"mediapipe-0","width":640,"height":480,"people":[{{"id":3,"layout":"mediapipe33","keypoints":[{}]}}]}}"#,
            keypoints(33)
        );
        let Message::Pose(pose) = ok(&line) else { panic!() };
        let k = pose.keypoints();
        assert_eq!((k[0].id, k[0].points.len(), k[0].points[0]), (3, 33, Keypoint { x: 100.5, y: 200.0, score: 0.9 }));
        let two = format!(
            r#"{{"type":"pose","camera":"c","width":640,"height":480,"people":[{{"id":1,"layout":"coco17","keypoints":[{}]}}]}}"#,
            vec!["[1,2]"; 17].join(",")
        );
        let Message::Pose(pose) = ok(&two) else { panic!() };
        assert_eq!(pose.keypoints()[0].points[0].score, 1.0, "score defaults to 1");

        let Message::Touch(t) =
            ok(r#"{"type":"touch","device":"wall","id":2,"surface":1,"u":0.25,"v":0.75,"phase":"up"}"#)
        else {
            panic!()
        };
        assert_eq!((t.surface, t.u, t.phase), (Some(1), Some(0.25), TouchPhase::Up));
        ok(r#"{"type":"touch","x":1.0,"y":1.2,"z":0.0,"pressure":0.4}"#);
        let Message::Value(v) = ok(r#"{"type":"value","name":"distance","value":1.23}"#) else { panic!() };
        assert_eq!((v.device, v.name.as_str(), v.value), (None, "distance", 1.23));
        ok(r#"{"type":"value","name":"x","value":1,"extra":"fields are ignored"}"#);
    }

    #[test]
    fn messages_round_trip() {
        let m = Message::People(PeopleMsg {
            device: "sim".into(),
            frame: Some(1),
            people: vec![WirePerson { id: 1, x: 1.0, z: 2.0, head_y: Some(1.6), ..Default::default() }],
            ..Default::default()
        });
        assert_eq!(ok(&m.to_json()), m);
    }

    #[test]
    fn refuses_malformed_messages() {
        for s in [
            "",
            "not json",
            "[1,2,3]",
            r#"{"device":"x"}"#,
            r#"{"type":"explode","device":"x"}"#,
            r#"{"type":"people","device":"x"}"#,
            r#"{"type":"people","device":"x","people":[{"id":-1,"x":0,"z":0}]}"#,
            r#"{"type":"value","name":"x","value":"high"}"#,
            r#"{"type":"value","name":"x","value":NaN}"#,
            r#"{"type":"value","name":"x","value":1e999}"#,
            "{\"type\":\"hello\",\"device\":\"a\u{1}b\"}",
            r#"{"type":"hello","device":"a\u0007b"}"#,
        ] {
            assert!(matches!(bad(s), ProtocolError::Malformed(_) | ProtocolError::Invalid(_)), "{s}");
        }
        assert!(matches!(parse_line(&[0xff, 0xfe, b'{']), Err(ProtocolError::Malformed(_))));
    }

    #[test]
    fn refuses_out_of_range_values() {
        for s in [
            r#"{"type":"hello","device":""}"#,
            r#"{"type":"hello","device":"a-very-long-device-name-that-goes-on-and-on-and-on-and-on-and-on-and-on"}"#,
            r#"{"type":"hello","device":"cam","url":"file:///etc/passwd"}"#,
            r#"{"type":"people","device":"x","people":[{"id":1,"x":1000,"z":0}]}"#,
            r#"{"type":"people","device":"x","people":[{"id":1,"x":0,"z":0,"head_y":12}]}"#,
            r#"{"type":"people","device":"x","people":[{"id":1,"x":0,"z":0,"confidence":2}]}"#,
            r#"{"type":"people","device":"x","people":[{"id":1,"x":0,"z":0,"hands":[null,null,null]}]}"#,
            r#"{"type":"pose","camera":"c","width":0,"height":480,"people":[]}"#,
            r#"{"type":"pose","camera":"c","width":640,"height":480,"people":[{"id":1,"layout":"coco17","keypoints":[[1,2,0.5]]}]}"#,
            r#"{"type":"touch","u":0.5}"#,
            r#"{"type":"touch","u":1.5,"v":0.5}"#,
            r#"{"type":"touch","u":0.5,"v":0.5,"x":1,"y":1,"z":1}"#,
            r#"{"type":"value","name":"x","value":3e9}"#,
        ] {
            assert!(matches!(bad(s), ProtocolError::Invalid(_)), "{s}: {:?}", parse_line(s.as_bytes()));
        }
        let far = format!(
            r#"{{"type":"pose","camera":"c","width":640,"height":480,"people":[{{"id":1,"layout":"coco17","keypoints":[{}]}}]}}"#,
            vec!["[99999,1,1]"; 17].join(",")
        );
        assert!(matches!(bad(&far), ProtocolError::Invalid(_)));
        let crowd: Vec<String> = (0..40).map(|i| format!(r#"{{"id":{i},"x":0,"z":0}}"#)).collect();
        let crowd = format!(r#"{{"type":"people","device":"x","people":[{}]}}"#, crowd.join(","));
        assert!(matches!(bad(&crowd), ProtocolError::Invalid(_)));
    }

    #[test]
    fn splits_lines_and_refuses_oversized_messages() {
        let two = b"{\"type\":\"value\",\"name\":\"a\",\"value\":1}\r\n\n  \n{\"type\":\"value\",\"name\":\"b\",\"value\":2}\nnope";
        let got = parse_lines(two);
        assert_eq!(got.len(), 3);
        assert!(got[0].is_ok() && got[1].is_ok() && got[2].is_err());
        let huge = format!(r#"{{"type":"hello","device":"x","fw":"{}"}}"#, "a".repeat(MAX_MESSAGE_BYTES));
        assert_eq!(parse_lines(huge.as_bytes()), vec![Err(ProtocolError::TooLarge(huge.len()))]);
        assert!(matches!(parse_line(huge.as_bytes()), Err(ProtocolError::TooLarge(_))));
        // Deep nesting is refused by the JSON parser, not by the stack.
        let deep = format!("{}{}", "[".repeat(20000), "]".repeat(20000));
        assert!(matches!(parse_line(deep.as_bytes()), Err(ProtocolError::TooLarge(_) | ProtocolError::Malformed(_))));
    }
}
