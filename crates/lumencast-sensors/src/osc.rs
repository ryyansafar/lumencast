//! OSC on UDP (TouchDesigner, Max, Pure Data, phone OSC apps), turned into protocol messages:
//!
//! - `/lumencast/people <device:s> [<id:i> <x:f> <y:f> <z:f>]*`: everyone the device sees, in
//!   room metres (`y` is the feet height, 0 on the floor). No people after the name = nobody.
//! - `/lumencast/value/<name> <value:f>`: a named value from the sender.
//! - `/lumencast/touch <u:f> <v:f> [<pressure:f>]`: a touch on surface coordinates.
//! - `/lumencast/go`, `/lumencast/back`, `/lumencast/release`: cue list triggers. A button that
//!   sends 1 when pressed and 0 when let go triggers once: a 0 is ignored.
//! - `/lumencast/cue <number:f>`: jump to that cue (0 is ignored, as above).
//! - `/lumencast/blackout <on:i>`: blackout on (non-zero) or off (0).
//!
//! Numbers may be sent as int, float, double, long or bool. Bundles are unpacked.

use rosc::{OscMessage, OscPacket, OscType};

use crate::protocol::{
    Attributed, CueAction, CueMsg, FrameSpace, Message, PeopleMsg, ProtocolError, TouchMsg, ValueMsg, WirePerson,
    MAX_MESSAGE_BYTES,
};

/// Messages in one OSC packet (bundles nest at most this deep).
const MAX_BUNDLE_DEPTH: usize = 8;
const MAX_OSC_MESSAGES: usize = 256;

fn number(a: &OscType) -> Option<f64> {
    match *a {
        OscType::Int(i) => Some(f64::from(i)),
        OscType::Float(f) => Some(f64::from(f)),
        OscType::Double(d) => Some(d),
        OscType::Long(l) => Some(l as f64),
        OscType::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn malformed(why: impl Into<String>) -> ProtocolError {
    ProtocolError::Malformed(why.into())
}

const CUE_ADDRESSES: [&str; 5] =
    ["/lumencast/go", "/lumencast/back", "/lumencast/release", "/lumencast/cue", "/lumencast/blackout"];

/// The cue trigger at `m`'s address, if it is one. `Ok(None)`: a button let go (ignored).
fn convert_cue(m: &OscMessage, nums: &[f64]) -> Option<Result<Option<Message>, ProtocolError>> {
    let cue = |action, number, on| Ok(Some(Message::Cue(CueMsg { number, on, ..CueMsg::new(action) })));
    let first = nums.first().copied();
    Some(match m.addr.as_str() {
        "/lumencast/go" | "/lumencast/back" | "/lumencast/release" if first == Some(0.0) => Ok(None),
        "/lumencast/go" => cue(CueAction::Go, None, None),
        "/lumencast/back" => cue(CueAction::Back, None, None),
        "/lumencast/release" => cue(CueAction::Release, None, None),
        "/lumencast/cue" => match nums {
            [n] if *n == 0.0 => Ok(None),
            [n] => cue(CueAction::Jump, Some(*n as f32), None),
            _ => Err(malformed("/lumencast/cue takes one number")),
        },
        "/lumencast/blackout" => match nums {
            [v] => cue(CueAction::Blackout, None, Some(*v != 0.0)),
            _ => Err(malformed("/lumencast/blackout takes 1 (on) or 0 (off)")),
        },
        _ => return None,
    })
}

fn convert(m: &OscMessage) -> Result<Option<Message>, ProtocolError> {
    let nums = |args: &[OscType]| -> Result<Vec<f64>, ProtocolError> {
        args.iter()
            .map(|a| number(a).ok_or_else(|| malformed(format!("{}: arguments must be numbers", m.addr))))
            .collect()
    };
    if CUE_ADDRESSES.contains(&m.addr.as_str()) {
        if let Some(cue) = convert_cue(m, &nums(&m.args)?) {
            return cue;
        }
    }
    convert_sensor(m, nums).map(Some)
}

fn convert_sensor(
    m: &OscMessage,
    nums: impl Fn(&[OscType]) -> Result<Vec<f64>, ProtocolError>,
) -> Result<Message, ProtocolError> {
    if m.addr == "/lumencast/people" {
        let Some(OscType::String(device)) = m.args.first() else {
            return Err(malformed("/lumencast/people starts with the device name"));
        };
        let n = nums(&m.args[1..])?;
        if !n.len().is_multiple_of(4) {
            return Err(malformed("/lumencast/people takes groups of id, x, y, z"));
        }
        let people = n
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[id, x, y, z]| {
                if !(0.0..=u32::MAX as f64).contains(&id) {
                    return Err(malformed("people ids are whole numbers from 0"));
                }
                Ok(WirePerson { id: id as u64, x: x as f32, y: Some(y as f32), z: z as f32, ..Default::default() })
            })
            .collect::<Result<_, _>>()?;
        return Ok(Message::People(PeopleMsg {
            device: device.clone(),
            frame_space: FrameSpace::Room,
            people,
            ..Default::default()
        }));
    }
    if let Some(name) = m.addr.strip_prefix("/lumencast/value/") {
        let [value] = nums(&m.args)?[..] else { return Err(malformed(format!("{} takes one number", m.addr))) };
        return Ok(Message::Value(ValueMsg { device: None, name: name.to_string(), value: value as f32 }));
    }
    if m.addr == "/lumencast/touch" {
        let n = nums(&m.args)?;
        let (u, v, pressure) = match n[..] {
            [u, v] => (u, v, None),
            [u, v, p] => (u, v, Some(p as f32)),
            _ => return Err(malformed("/lumencast/touch takes u, v and an optional pressure")),
        };
        return Ok(Message::Touch(TouchMsg { u: Some(u as f32), v: Some(v as f32), pressure, ..Default::default() }));
    }
    Err(malformed(format!("unknown OSC address {}", m.addr)))
}

fn walk(p: &OscPacket, depth: usize, out: &mut Vec<Attributed>) {
    match p {
        OscPacket::Message(m) if out.len() < MAX_OSC_MESSAGES => match convert(m) {
            Ok(None) => {}
            Ok(Some(msg)) => out.push(msg.validate().map(|()| msg).map_err(|e| (e, None))),
            Err(e) => out.push(Err((e, None))),
        },
        OscPacket::Message(_) => {}
        OscPacket::Bundle(_) if depth >= MAX_BUNDLE_DEPTH => {
            out.push(Err((malformed("OSC bundles nested too deep"), None)));
        }
        OscPacket::Bundle(b) => b.content.iter().for_each(|p| walk(p, depth + 1, out)),
    }
}

/// The protocol messages in one OSC packet, each checked like a JSON message.
pub(crate) fn parse_packet(data: &[u8]) -> Vec<Attributed> {
    if data.len() > MAX_MESSAGE_BYTES {
        return vec![Err((ProtocolError::TooLarge(data.len()), None))];
    }
    match rosc::decoder::decode_udp(data) {
        Ok((_, packet)) => {
            let mut out = Vec::new();
            walk(&packet, 0, &mut out);
            out
        }
        Err(e) => vec![Err((malformed(format!("not OSC: {e:?}")), None))],
    }
}

/// The protocol messages in one OSC packet, as the bus would see them.
pub fn parse_osc(data: &[u8]) -> Vec<Result<Message, ProtocolError>> {
    parse_packet(data).into_iter().map(|r| r.map_err(|(e, _)| e)).collect()
}

#[cfg(test)]
mod tests {
    use rosc::{encoder, OscBundle, OscTime};

    use super::*;

    fn packet(addr: &str, args: Vec<OscType>) -> Vec<u8> {
        encoder::encode(&OscPacket::Message(OscMessage { addr: addr.into(), args })).unwrap()
    }

    #[test]
    fn people_values_and_touches() {
        let p = packet(
            "/lumencast/people",
            vec![
                "td".to_string().into(),
                1i32.into(),
                1.5f32.into(),
                0.0f32.into(),
                2.0f64.into(),
                2i32.into(),
                3.0f32.into(),
                0.0f32.into(),
                1.0f32.into(),
            ],
        );
        let Ok(Message::People(m)) = &parse_osc(&p)[0] else { panic!("{:?}", parse_osc(&p)) };
        assert_eq!((m.device.as_str(), m.people.len(), m.people[0].z, m.people[1].id), ("td", 2, 2.0, 2));
        let v = packet("/lumencast/value/knob", vec![0.25f32.into()]);
        assert_eq!(
            parse_osc(&v),
            vec![Ok(Message::Value(ValueMsg { device: None, name: "knob".into(), value: 0.25 }))]
        );
        let b = packet("/lumencast/value/button", vec![true.into()]);
        assert!(matches!(&parse_osc(&b)[0], Ok(Message::Value(v)) if v.value == 1.0));
        let t = packet("/lumencast/touch", vec![0.5f32.into(), 0.25f32.into(), 0.8f32.into()]);
        assert!(matches!(&parse_osc(&t)[0], Ok(Message::Touch(t)) if t.v == Some(0.25) && t.pressure == Some(0.8)));
        let nobody = packet("/lumencast/people", vec!["td".to_string().into()]);
        assert!(matches!(&parse_osc(&nobody)[0], Ok(Message::People(m)) if m.people.is_empty()));
    }

    #[test]
    fn people_events_output_never_drives_the_bus_input() {
        // lumencast-core's events-out feature defaults to sending OSC to 127.0.0.1:9000, the
        // same port the bus listens on here (DEFAULT_OSC_PORT == this crate's OSC_PORT). Document
        // that none of the addresses it emits are taken as a person update or a cue, so even when
        // it loops straight back into the bus, the output can never actuate the input. (The one
        // shared name, /lumencast/people, needs a leading device string; the output's bare float
        // count is rejected, not mistaken for people.)
        let emitted: Vec<(&str, Vec<OscType>)> = vec![
            ("/lumencast/person/enter", vec![1i32.into()]),
            ("/lumencast/person/leave", vec![1i32.into()]),
            ("/lumencast/count", vec![3i32.into()]),
            ("/lumencast/zone/door-side/enter", vec![1i32.into()]),
            ("/lumencast/zone/door-side/leave", vec![1i32.into()]),
            ("/lumencast/zone/door-side/count", vec![2i32.into()]),
            ("/lumencast/empty", vec![]),
            ("/lumencast/first", vec![]),
            ("/lumencast/people", vec![2.0f32.into()]),
        ];
        for (addr, args) in emitted {
            let out = parse_osc(&packet(addr, args));
            assert!(
                out.iter().all(|m| m.is_err()) && !out.is_empty(),
                "{addr} must be rejected by the bus, got {out:?}"
            );
        }
    }

    #[test]
    fn cue_triggers() {
        let cue = |addr: &str, args: Vec<OscType>| parse_osc(&packet(addr, args));
        let action = |r: &[Result<Message, ProtocolError>]| match r {
            [Ok(Message::Cue(c))] => Some((c.action, c.number, c.on)),
            _ => None,
        };
        assert_eq!(action(&cue("/lumencast/go", vec![])), Some((CueAction::Go, None, None)));
        assert_eq!(action(&cue("/lumencast/go", vec![1.0f32.into()])), Some((CueAction::Go, None, None)));
        assert!(cue("/lumencast/go", vec![0.0f32.into()]).is_empty(), "a button let go does not fire");
        assert_eq!(action(&cue("/lumencast/back", vec![true.into()])), Some((CueAction::Back, None, None)));
        assert_eq!(action(&cue("/lumencast/release", vec![])), Some((CueAction::Release, None, None)));
        assert_eq!(action(&cue("/lumencast/cue", vec![2.5f32.into()])), Some((CueAction::Jump, Some(2.5), None)));
        assert_eq!(action(&cue("/lumencast/cue", vec![3i32.into()])), Some((CueAction::Jump, Some(3.0), None)));
        assert!(cue("/lumencast/cue", vec![0i32.into()]).is_empty());
        assert_eq!(
            action(&cue("/lumencast/blackout", vec![1i32.into()])),
            Some((CueAction::Blackout, None, Some(true)))
        );
        assert_eq!(
            action(&cue("/lumencast/blackout", vec![0i32.into()])),
            Some((CueAction::Blackout, None, Some(false)))
        );
        for (addr, args) in [
            ("/lumencast/cue", vec![]),
            ("/lumencast/cue", vec![(-2.0f32).into()]),
            ("/lumencast/cue", vec![f32::NAN.into()]),
            ("/lumencast/cue", vec!["three".to_string().into()]),
            ("/lumencast/blackout", vec![]),
        ] {
            let got = cue(addr, args.clone());
            assert!(got.len() == 1 && got[0].is_err(), "{addr} {args:?}: {got:?}");
        }
    }

    #[test]
    fn bundles_are_unpacked() {
        let msg = |n: &str| {
            OscPacket::Message(OscMessage { addr: format!("/lumencast/value/{n}"), args: vec![1.0f32.into()] })
        };
        let inner =
            OscPacket::Bundle(OscBundle { timetag: OscTime { seconds: 0, fractional: 1 }, content: vec![msg("b")] });
        let outer = OscPacket::Bundle(OscBundle {
            timetag: OscTime { seconds: 0, fractional: 1 },
            content: vec![msg("a"), inner],
        });
        let got = parse_osc(&encoder::encode(&outer).unwrap());
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(Result::is_ok));
    }

    #[test]
    fn refuses_garbage_and_bad_arguments() {
        assert!(parse_osc(b"").iter().all(Result::is_err));
        assert!(parse_osc(b"\x00\x01garbage").iter().all(Result::is_err));
        assert!(parse_osc(&[0xffu8; 300]).iter().all(Result::is_err));
        for (addr, args) in [
            ("/lumencast/people", vec![1i32.into()]),
            ("/lumencast/people", vec!["td".to_string().into(), 1i32.into(), 1.0f32.into()]),
            ("/lumencast/people", vec!["td".to_string().into(), (-1i32).into(), 0f32.into(), 0f32.into(), 0f32.into()]),
            (
                "/lumencast/people",
                vec!["td".to_string().into(), 1i32.into(), f32::NAN.into(), 0f32.into(), 0f32.into()],
            ),
            ("/lumencast/value/x", vec![]),
            ("/lumencast/value/x", vec!["high".to_string().into()]),
            ("/lumencast/value/x", vec![f32::INFINITY.into()]),
            ("/lumencast/value/", vec![1.0f32.into()]),
            ("/lumencast/touch", vec![2.0f32.into(), 0.5f32.into()]),
            ("/other/thing", vec![]),
        ] {
            let got = parse_osc(&packet(addr, args.clone()));
            assert!(got.len() == 1 && got[0].is_err(), "{addr} {args:?}: {got:?}");
        }
        assert!(matches!(parse_osc(&vec![0u8; MAX_MESSAGE_BYTES + 1])[0], Err(ProtocolError::TooLarge(_))));
    }
}
