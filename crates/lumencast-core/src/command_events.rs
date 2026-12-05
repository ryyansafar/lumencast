//! Commands for people events sent to music software (`events …`, `zone …`). Most of them are
//! saved in the project; `events test` is live: a running editor sends one of every message.

use crate::command::{num, strip_quotes};
use crate::error::CoreError;
use crate::people_events::{EventZone, OscTarget, ZoneArea};
use crate::project::Project;

/// One events-out command.
#[derive(Clone, Debug, PartialEq)]
pub enum EventsCmd {
    Enabled(bool),
    Osc {
        host: String,
        port: u16,
    },
    Midi {
        port: Option<String>,
        virtual_output: bool,
    },
    Channel(u8),
    ZoneAdd(EventZone),
    ZoneRemove(String),
    /// Live: send one of every message so the receiving app can be checked.
    Test,
}

impl EventsCmd {
    pub fn is_live(&self) -> bool {
        matches!(self, EventsCmd::Test)
    }
}

fn projector_id(word: Option<&&str>) -> Result<u32, CoreError> {
    let w = word.ok_or_else(|| CoreError::Parse("missing projector id".into()))?;
    w.strip_prefix(['p', 'P'])
        .unwrap_or(w)
        .parse()
        .map_err(|_| CoreError::Parse(format!("'{w}' is not a valid projector id")))
}

fn floats(words: &[&str], start: usize) -> Result<[f32; 4], CoreError> {
    let mut out = [0.0; 4];
    for (i, v) in out.iter_mut().enumerate() {
        let n: f32 = num(words, start + i, "zone corner")?;
        if !n.is_finite() {
            return Err(CoreError::Parse("zone corners must be numbers".into()));
        }
        *v = n;
    }
    Ok(out)
}

/// Parses `events …` and `zone …`; `None` for every other command.
pub(crate) fn parse_events(verb: &str, line: &str, words: &[&str]) -> Option<Result<crate::Command, CoreError>> {
    let cmd = match verb {
        "events" => match words.get(1).map(|w| w.to_ascii_lowercase()).as_deref() {
            Some("on") => EventsCmd::Enabled(true),
            Some("off") => EventsCmd::Enabled(false),
            Some("osc") => {
                let host = strip_quotes(words.get(2).copied().unwrap_or_default());
                if host.is_empty() {
                    return Some(Err(CoreError::Parse("missing OSC host".into())));
                }
                let port = match num::<u16>(words, 3, "OSC port") {
                    Ok(port) if port > 0 => port,
                    Ok(_) => return Some(Err(CoreError::Invalid("the OSC port must be 1 to 65535".into()))),
                    Err(e) => return Some(Err(e)),
                };
                EventsCmd::Osc { host: host.into(), port }
            }
            Some("midi") => {
                let rest_text = line.split_whitespace().skip(2).collect::<Vec<_>>().join(" ");
                let rest = strip_quotes(&rest_text);
                match rest.to_ascii_lowercase().as_str() {
                    "" => return Some(Err(CoreError::Parse("expected a MIDI port name, virtual or off".into()))),
                    "off" | "none" => EventsCmd::Midi { port: None, virtual_output: false },
                    "virtual" | "lumencast" | "lumencast (virtual)" => EventsCmd::Midi { port: None, virtual_output: true },
                    _ => EventsCmd::Midi { port: Some(rest.into()), virtual_output: false },
                }
            }
            Some("channel") => match num::<u8>(words, 2, "MIDI channel") {
                Ok(channel) if (1..=16).contains(&channel) => EventsCmd::Channel(channel),
                Ok(_) => return Some(Err(CoreError::Invalid("the MIDI channel must be 1 to 16".into()))),
                Err(e) => return Some(Err(e)),
            },
            Some("test") => EventsCmd::Test,
            _ => return Some(Err(CoreError::Parse("use: events on|off | events osc <host> <port> | events midi <port>|virtual|off | events channel <1..16> | events test".into()))),
        },
        "zone" => match words.get(1).map(|w| w.to_ascii_lowercase()).as_deref() {
            Some("add") => {
                let Some(kind_at) = words.iter().enumerate().skip(2).find(|(_, w)| ["floor", "projector"].contains(&w.to_ascii_lowercase().as_str())).map(|(i, _)| i) else {
                    return Some(Err(CoreError::Parse("use: zone add <name> floor x0 z0 x1 z1 | zone add <name> projector <P> x0 y0 x1 y1".into())));
                };
                if kind_at == 2 {
                    return Some(Err(CoreError::Parse("missing zone name".into())));
                }
                let name = strip_quotes(&words[2..kind_at].join(" ")).to_string();
                let kind = words[kind_at].to_ascii_lowercase();
                let zone = match kind.as_str() {
                    "floor" => {
                        let [x0, z0, x1, z1] = match floats(words, kind_at + 1) {
                            Ok(v) => v,
                            Err(e) => return Some(Err(e)),
                        };
                        EventZone { name, area: ZoneArea::Floor { x0, z0, x1, z1 }, midi_note: None }
                    }
                    "projector" => {
                        let projector = match projector_id(words.get(kind_at + 1)) {
                            Ok(id) => id,
                            Err(e) => return Some(Err(e)),
                        };
                        let [x0, y0, x1, y1] = match floats(words, kind_at + 2) {
                            Ok(v) => v,
                            Err(e) => return Some(Err(e)),
                        };
                        EventZone { name, area: ZoneArea::Projector { projector, x0, y0, x1, y1 }, midi_note: None }
                    }
                    _ => return Some(Err(CoreError::Parse("use: zone add <name> floor x0 z0 x1 z1 | zone add <name> projector <P> x0 y0 x1 y1".into()))),
                };
                if let Err(e) = zone.area.check(&format!("event zone '{}'", zone.name)) {
                    return Some(Err(CoreError::Invalid(e)));
                }
                EventsCmd::ZoneAdd(zone)
            }
            Some("remove") | Some("delete") => {
                let name = strip_quotes(&words[2..].join(" ")).to_string();
                if name.is_empty() {
                    return Some(Err(CoreError::Parse("missing zone name".into())));
                }
                EventsCmd::ZoneRemove(name)
            }
            _ => return Some(Err(CoreError::Parse("use: zone add <name> floor ... | zone add <name> projector ... | zone remove <name>".into()))),
        },
        _ => return None,
    };
    Some(Ok(crate::Command::Events(cmd)))
}

/// Applies a saved events-out setting (`events test` is answered by the editor instead).
pub(crate) fn apply_events(cmd: &EventsCmd, project: &mut Project) -> Result<String, CoreError> {
    let events = &mut project.events;
    match cmd {
        EventsCmd::Enabled(on) => {
            events.enabled = *on;
            Ok(format!("events out {}", if *on { "on" } else { "off" }))
        }
        EventsCmd::Osc { host, port } => {
            events.osc_targets = vec![OscTarget { host: host.clone(), port: *port }];
            Ok(format!("events OSC to {host}:{port}"))
        }
        EventsCmd::Midi { port, virtual_output } => {
            events.midi_port = port.clone();
            events.midi_virtual = *virtual_output;
            Ok(format!("events MIDI {}", events.midi_label()))
        }
        EventsCmd::Channel(channel) => {
            events.midi_channel = *channel;
            Ok(format!("events MIDI channel {channel}"))
        }
        EventsCmd::ZoneAdd(zone) => {
            if let ZoneArea::Projector { projector, .. } = zone.area {
                if project.projector(projector).is_none() {
                    return Err(CoreError::Invalid(format!("there is no projector P{projector}")));
                }
            }
            let events = &mut project.events;
            if events.zones.iter().any(|z| z.name == zone.name) {
                return Err(CoreError::Invalid(format!("there is already an event zone called '{}'", zone.name)));
            }
            events.zones.push(zone.clone());
            Ok(format!("added event zone '{}'", zone.name))
        }
        EventsCmd::ZoneRemove(name) => {
            let before = events.zones.len();
            events.zones.retain(|z| z.name != *name);
            if before == events.zones.len() {
                Err(CoreError::Invalid(format!("there is no event zone called '{name}'")))
            } else {
                Ok(format!("removed event zone '{name}'"))
            }
        }
        EventsCmd::Test => Err(CoreError::Invalid("events test needs a running editor (lumencast)".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;

    #[test]
    fn parses_and_applies_events_commands() {
        assert_eq!(Command::parse("events on"), Ok(Command::Events(EventsCmd::Enabled(true))));
        assert_eq!(
            Command::parse("events osc 192.168.1.20 9001"),
            Ok(Command::Events(EventsCmd::Osc { host: "192.168.1.20".into(), port: 9001 }))
        );
        assert_eq!(
            Command::parse("events midi virtual"),
            Ok(Command::Events(EventsCmd::Midi { port: None, virtual_output: true }))
        );
        assert_eq!(
            Command::parse("events midi IAC Driver Bus 1"),
            Ok(Command::Events(EventsCmd::Midi { port: Some("IAC Driver Bus 1".into()), virtual_output: false }))
        );
        assert!(Command::parse("events osc host 0").is_err());
        assert!(Command::parse("events midi").is_err());

        let mut p = Project::default();
        for line in ["events on", "events osc 127.0.0.1 9010", "events midi virtual"] {
            let cmd = Command::parse(line).unwrap();
            assert!(cmd.apply(&mut p).is_ok(), "{line}");
        }
        assert!(p.events.enabled && p.events.midi_virtual);
        assert_eq!(p.events.osc_targets[0].port, 9010);
        assert!(Command::parse("events test").unwrap().apply(&mut p).is_err());
    }

    #[test]
    fn parses_and_applies_zones() {
        let floor = Command::parse("zone add door floor 0 0 2 1.5").unwrap();
        let Command::Events(EventsCmd::ZoneAdd(zone)) = &floor else { panic!("zone") };
        assert_eq!(zone.area, ZoneArea::Floor { x0: 0.0, z0: 0.0, x1: 2.0, z1: 1.5 });
        let proj = Command::parse("zone add left projector P1 0 0 0.5 1").unwrap();
        let mut p = Project::default();
        floor.apply(&mut p).unwrap();
        proj.apply(&mut p).unwrap();
        assert_eq!(p.events.zones.len(), 2);
        assert!(Command::parse("zone add door floor 0 0 1 1").unwrap().apply(&mut p).is_err());
        assert!(Command::parse("zone remove door").unwrap().apply(&mut p).is_ok());
        assert!(Command::parse("zone remove door").unwrap().apply(&mut p).is_err());
        assert!(Command::parse("zone add bad floor 1 1 0 0").is_err());
        assert!(Command::parse("zone add bad projector 9 0 0 1 1").unwrap().apply(&mut p).is_err());
    }
}
