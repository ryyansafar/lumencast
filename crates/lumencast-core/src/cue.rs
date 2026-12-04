//! Cues: prepared looks a show steps through with one key (GO), with timed fades.
//!
//! A [`Cue`] stores a [`Look`] per surface: everything about *what* the surface shows (its
//! source, React, opacity, shown or hidden) and nothing about *where* it is (shape, points, role,
//! lock, Quick placement). Firing a cue can therefore never move the mapping.
//!
//! **Tracking:** surfaces a cue does not mention keep the look they have when it fires, as on a
//! lighting console. A cue recorded from every surface (the default) is complete; a cue recorded
//! from a few selected surfaces only changes those.
//!
//! Playback (GO, Back, fades, follow timers) is [`crate::cue_player::CuePlayer`]; this module is
//! the saved part: the list, its numbers and its checks.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::project::Project;
use crate::scene::{DEPTH_RANGE, LIGHT_RANGE, PUNCH_RANGE};
use crate::source::{React, Source, SourceKind};
use crate::surface::{check_range, Surface, SCALE_MAX, SCALE_MIN, SPEED_MAX, SPEED_MIN};

/// Longest fade, in seconds.
pub const FADE_MAX: f32 = 30.0;
/// The fade of a new cue.
pub const DEFAULT_FADE: Duration = Duration::from_secs(2);
/// Longest follow time, in seconds (one hour).
pub const FOLLOW_MAX: f32 = 3600.0;
/// Most cues in one list.
pub const MAX_CUES: usize = 999;
/// Most on-enter commands per cue, and the longest one.
pub const MAX_ON_ENTER: usize = 16;
pub const MAX_COMMAND_LEN: usize = 200;
/// Cue numbers run from just above 0 to this.
pub const NUMBER_MAX: f32 = 9999.0;
/// Two cue numbers closer than this are the same number.
pub const NUMBER_EPSILON: f32 = 0.0005;

/// What a surface shows, without where it is: a snapshot of its source (whatever kind it is,
/// including kinds added later), React, opacity and whether it is shown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub source: Source,
    #[serde(default)]
    pub react: Option<React>,
    pub opacity: f32,
    pub enabled: bool,
}

impl Look {
    /// The look of `s` right now.
    pub fn of(s: &Surface) -> Look {
        Look { source: s.source.clone(), react: s.react.clone(), opacity: s.opacity, enabled: s.enabled }
    }

    /// Gives `s` this look. Shape, points, role, lock and placement are left alone.
    pub fn apply(&self, s: &mut Surface) {
        s.source = self.source.clone();
        s.react = self.react.clone();
        s.opacity = self.opacity;
        s.enabled = self.enabled;
    }

    /// Checks every number, naming what is wrong (`what` starts each message).
    pub fn check(&self, what: &str) -> Result<(), String> {
        let src = &self.source;
        check_range(&format!("{what} opacity"), self.opacity, 0.0, 1.0)?;
        check_range(&format!("{what} speed"), src.speed, SPEED_MIN, SPEED_MAX)?;
        check_range(&format!("{what} scale"), src.scale, SCALE_MIN, SCALE_MAX)?;
        for (name, c) in [("colour", src.color_a), ("second colour", src.color_b)] {
            for v in c {
                check_range(&format!("{what} {name}"), v, 0.0, 1.0)?;
            }
        }
        if let Some(r) = &self.react {
            check_range(&format!("{what} sensitivity"), r.sensitivity, 0.0, 1.0)?;
            check_range(&format!("{what} rest level"), r.rest, 0.0, 1.0)?;
        }
        match &src.kind {
            SourceKind::Image { path } if path.trim().is_empty() => Err(format!("{what} has an empty image path")),
            SourceKind::Scene { depth, punch, light, .. } => {
                check_range(&format!("{what} scene depth"), *depth, DEPTH_RANGE.0, DEPTH_RANGE.1)?;
                check_range(&format!("{what} scene punch"), *punch, PUNCH_RANGE.0, PUNCH_RANGE.1)?;
                check_range(&format!("{what} scene light"), *light, LIGHT_RANGE.0, LIGHT_RANGE.1).map(|_| ())
            }
            _ => Ok(()),
        }
    }
}

/// One prepared state of the show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    /// Stable id (numbers can be changed; ids never are).
    pub id: u32,
    /// The number the operator types and sees: 1, 2, 2.5, ... Unique in the list, which is
    /// always sorted by it.
    pub number: f32,
    #[serde(default)]
    pub name: String,
    /// Notes for the operator, shown in the Show view.
    #[serde(default)]
    pub notes: String,
    /// The look of each surface this cue sets, by surface id. Surfaces not listed keep theirs.
    #[serde(default)]
    pub looks: BTreeMap<u32, Look>,
    /// Fade every output to black (a cue-level blackout, faded; the Blackout button is
    /// separate, instant and always wins).
    #[serde(default)]
    pub blackout: bool,
    /// How long the change takes (0 = a cut).
    #[serde(default = "default_fade", with = "secs")]
    pub fade: Duration,
    /// Go to the next cue by itself this long after this one starts.
    #[serde(default, with = "opt_secs")]
    pub follow: Option<Duration>,
    /// Text commands run when the cue starts, e.g. `blackout off 2`.
    #[serde(default)]
    pub on_enter: Vec<String>,
}

fn default_fade() -> Duration {
    DEFAULT_FADE
}

/// Durations are stored as seconds (`fade: 2.5`), rounded to the millisecond.
mod secs {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64((d.as_secs_f64() * 1000.0).round() / 1000.0)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
        let v = f64::deserialize(d)?;
        Duration::try_from_secs_f64(v).map_err(|_| serde::de::Error::custom(format!("{v} is not a valid time")))
    }
}

mod opt_secs {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(d: &Option<Duration>, s: S) -> Result<S::Ok, S::Error> {
        match d {
            Some(d) => s.serialize_some(&((d.as_secs_f64() * 1000.0).round() / 1000.0)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Duration>, D::Error> {
        match Option::<f64>::deserialize(d)? {
            Some(v) => Duration::try_from_secs_f64(v)
                .map(Some)
                .map_err(|_| serde::de::Error::custom(format!("{v} is not a valid time"))),
            None => Ok(None),
        }
    }
}

/// A cue number as people write it: `1`, `2.5`.
pub fn format_number(n: f32) -> String {
    let rounded = (n * 1000.0).round() / 1000.0;
    format!("{rounded}")
}

/// Reads a cue number (`2`, `2.5`, `Q2`), checking its range.
pub fn parse_number(s: &str) -> Result<f32, String> {
    let digits = s.trim().strip_prefix(['q', 'Q']).unwrap_or(s.trim());
    let n: f32 = digits.parse().map_err(|_| format!("'{s}' is not a cue number (e.g. 2 or 2.5)"))?;
    check_number(n)
}

fn check_number(n: f32) -> Result<f32, String> {
    if n.is_finite() && n > 0.0 && n <= NUMBER_MAX {
        Ok((n * 1000.0).round() / 1000.0)
    } else {
        Err(format!("cue numbers must be between 0.001 and {NUMBER_MAX}, got {n}"))
    }
}

/// Checks a fade time in seconds.
pub fn check_fade(seconds: f32) -> Result<Duration, String> {
    check_range("fade (s)", seconds, 0.0, FADE_MAX).map(Duration::from_secs_f32)
}

/// Checks a follow time in seconds.
pub fn check_follow(seconds: f32) -> Result<Duration, String> {
    check_range("follow (s)", seconds, 0.0, FOLLOW_MAX).map(Duration::from_secs_f32)
}

impl Cue {
    /// `Cue 2.5 'Sunset'` (or `Cue 2.5` without a name).
    pub fn label(&self) -> String {
        if self.name.trim().is_empty() {
            format!("Cue {}", format_number(self.number))
        } else {
            format!("Cue {} '{}'", format_number(self.number), self.name)
        }
    }

    /// The name, or `Cue <number>` when it has none.
    pub fn title(&self) -> String {
        if self.name.trim().is_empty() {
            format!("Cue {}", format_number(self.number))
        } else {
            self.name.clone()
        }
    }

    fn check(&self) -> Result<(), String> {
        let what = self.label();
        check_number(self.number).map_err(|e| format!("{what}: {e}"))?;
        check_range(&format!("{what} fade (s)"), self.fade.as_secs_f32(), 0.0, FADE_MAX)?;
        if let Some(f) = self.follow {
            check_range(&format!("{what} follow (s)"), f.as_secs_f32(), 0.0, FOLLOW_MAX)?;
        }
        if self.on_enter.len() > MAX_ON_ENTER {
            return Err(format!("{what}: at most {MAX_ON_ENTER} on-enter commands"));
        }
        if let Some(c) = self.on_enter.iter().find(|c| c.len() > MAX_COMMAND_LEN || c.contains(['\n', '\r'])) {
            return Err(format!(
                "{what}: on-enter command '{c}' must be one line of at most {MAX_COMMAND_LEN} characters"
            ));
        }
        self.looks.iter().try_for_each(|(id, look)| look.check(&format!("{what} S{id}")))
    }
}

/// The project's cues, in playback order (sorted by number).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CueList {
    pub cues: Vec<Cue>,
    /// The next cue id. Older lists without it get one above every id in use.
    #[serde(default)]
    pub next_id: u32,
}

impl CueList {
    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn get(&self, id: u32) -> Option<&Cue> {
        self.cues.iter().find(|c| c.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Cue> {
        self.cues.iter_mut().find(|c| c.id == id)
    }

    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.cues.iter().position(|c| c.id == id)
    }

    /// The cue with this number.
    pub fn by_number(&self, number: f32) -> Option<&Cue> {
        self.cues.iter().find(|c| (c.number - number).abs() < NUMBER_EPSILON)
    }

    /// The first cue after `number` (the first cue for `None`).
    pub fn after(&self, number: Option<f32>) -> Option<&Cue> {
        match number {
            Some(n) => self.cues.iter().find(|c| c.number > n + NUMBER_EPSILON),
            None => self.cues.first(),
        }
    }

    /// The last cue before `number`.
    pub fn before(&self, number: f32) -> Option<&Cue> {
        self.cues.iter().rev().find(|c| c.number < number - NUMBER_EPSILON)
    }

    /// A number for a new cue at the end: the next whole number after the last cue.
    pub fn next_number(&self) -> f32 {
        self.cues.last().map_or(1.0, |c| (c.number + 1.0).floor())
    }

    fn take_id(&mut self) -> u32 {
        let max = self.cues.iter().map(|c| c.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(max + 1);
        self.next_id += 1;
        self.next_id - 1
    }

    fn sort(&mut self) {
        self.cues.sort_by(|a, b| a.number.total_cmp(&b.number));
    }

    fn check_free(&self, number: f32, except: Option<u32>) -> Result<(), String> {
        match self.by_number(number) {
            Some(c) if Some(c.id) != except => Err(format!("there is already a cue {}", format_number(number))),
            _ => Ok(()),
        }
    }

    /// Adds a cue with these looks (at the end when `number` is `None`). Returns its id.
    pub fn record(&mut self, number: Option<f32>, name: &str, looks: BTreeMap<u32, Look>) -> Result<u32, String> {
        if self.cues.len() >= MAX_CUES {
            return Err(format!("a cue list holds at most {MAX_CUES} cues"));
        }
        let number = match number {
            Some(n) => check_number(n)?,
            None => self.next_number(),
        };
        self.check_free(number, None)?;
        let id = self.take_id();
        self.cues.push(Cue {
            id,
            number,
            name: name.trim().to_string(),
            notes: String::new(),
            looks,
            blackout: false,
            fade: DEFAULT_FADE,
            follow: None,
            on_enter: Vec::new(),
        });
        self.sort();
        Ok(id)
    }

    /// Gives a cue another number (the list is re-sorted).
    pub fn renumber(&mut self, id: u32, number: f32) -> Result<(), String> {
        let number = check_number(number)?;
        self.check_free(number, Some(id))?;
        self.get_mut(id).ok_or_else(|| format!("there is no cue with id {id}"))?.number = number;
        self.sort();
        Ok(())
    }

    /// Numbers every cue 1, 2, 3, ... in its current order.
    pub fn renumber_all(&mut self) {
        for (i, c) in self.cues.iter_mut().enumerate() {
            c.number = (i + 1) as f32;
        }
    }

    /// Moves a cue to position `to` in the list (drag to reorder): it gets a number between its
    /// new neighbours, or the whole list is renumbered 1, 2, 3, ... when they are too close.
    pub fn move_to(&mut self, id: u32, to: usize) {
        let Some(from) = self.index_of(id) else { return };
        let cue = self.cues.remove(from);
        let to = to.min(self.cues.len());
        let prev = to.checked_sub(1).and_then(|i| self.cues.get(i)).map(|c| c.number);
        let next = self.cues.get(to).map(|c| c.number);
        let number = match (prev, next) {
            (Some(a), Some(b)) => ((a + b) / 2.0 * 1000.0).round() / 1000.0,
            (Some(a), None) => (a + 1.0).floor(),
            (None, Some(b)) => ((b / 2.0) * 1000.0).round() / 1000.0,
            (None, None) => cue.number,
        };
        let fits = prev.is_none_or(|a| number > a + NUMBER_EPSILON)
            && next.is_none_or(|b| number < b - NUMBER_EPSILON)
            && number > 0.0;
        self.cues.insert(to, Cue { number, ..cue });
        if !fits {
            self.renumber_all();
        }
    }

    /// A copy of a cue, numbered between it and the next one. Returns the new id.
    pub fn duplicate(&mut self, id: u32) -> Result<u32, String> {
        let at = self.index_of(id).ok_or_else(|| format!("there is no cue with id {id}"))?;
        if self.cues.len() >= MAX_CUES {
            return Err(format!("a cue list holds at most {MAX_CUES} cues"));
        }
        let copy = Cue { id: self.take_id(), ..self.cues[at].clone() };
        let new_id = copy.id;
        self.cues.insert(at + 1, copy);
        self.move_to(new_id, at + 1);
        Ok(new_id)
    }

    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.cues.len();
        self.cues.retain(|c| c.id != id);
        before != self.cues.len()
    }

    /// Checks numbers (unique, in order), times, commands and every look.
    pub fn validate(&self) -> Result<(), String> {
        if self.cues.len() > MAX_CUES {
            return Err(format!("a cue list holds at most {MAX_CUES} cues"));
        }
        for w in self.cues.windows(2) {
            if w[1].number <= w[0].number + NUMBER_EPSILON / 2.0 {
                return Err(format!(
                    "cue numbers must be unique and in order ({} then {})",
                    format_number(w[0].number),
                    format_number(w[1].number)
                ));
            }
        }
        let mut ids: Vec<u32> = self.cues.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            return Err("cue ids must be unique".into());
        }
        self.cues.iter().try_for_each(Cue::check)
    }

    /// One line per cue, for `cues` and agents.
    pub fn describe(&self, current: Option<u32>) -> String {
        if self.cues.is_empty() {
            return "no cues yet (record one with 'cue-record [number] [name]')".into();
        }
        self.cues
            .iter()
            .map(|c| {
                let mark = if Some(c.id) == current { ">" } else { " " };
                let follow = c.follow.map_or(String::new(), |f| format!("  follow {:.1}s", f.as_secs_f32()));
                let black = if c.blackout { "  blackout" } else { "" };
                format!(
                    "{mark} {:>6}  {:<20} fade {:.1}s{follow}{black}  {} surface(s)",
                    format_number(c.number),
                    c.title(),
                    c.fade.as_secs_f32(),
                    c.looks.len()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Project {
    /// The current looks of every surface, or only of `only` (surfaces that do not exist are
    /// skipped). Geometry is never part of a look.
    pub fn capture_looks(&self, only: Option<&[u32]>) -> BTreeMap<u32, Look> {
        self.surfaces().filter(|s| only.is_none_or(|ids| ids.contains(&s.id))).map(|s| (s.id, Look::of(s))).collect()
    }
}
