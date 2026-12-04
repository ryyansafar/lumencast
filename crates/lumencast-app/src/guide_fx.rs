//! Short highlights on the projector guides, so the wall shows what you just touched: a ring
//! pulse when a point or edge is pressed, a 200 ms flash after a keyboard nudge and a 400 ms
//! identify-style pulse when a surface is picked in the list. Nothing animates while idle, and
//! with Reduce motion on each highlight simply shows, unchanging, for its time.

/// How long each highlight lasts, in seconds.
pub const PRESS_PULSE: f64 = 0.3;
pub const NUDGE_FLASH: f64 = 0.2;
pub const IDENTIFY_FLASH: f64 = 0.4;

/// What a highlight is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Point(u32, usize),
    Edge(u32, usize),
    Surface(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A point or edge was pressed: its ring pulses outwards once.
    Press,
    /// Moved with the arrow keys: a flash that fades.
    Nudge,
    /// Picked in the list: a pulse up and down, like Identify.
    Identify,
}

impl Kind {
    pub fn duration(self) -> f64 {
        match self {
            Kind::Press => PRESS_PULSE,
            Kind::Nudge => NUDGE_FLASH,
            Kind::Identify => IDENTIFY_FLASH,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Effect {
    target: Target,
    kind: Kind,
    start: f64,
}

#[derive(Debug, Default)]
pub struct Effects {
    effects: Vec<Effect>,
    /// What was pressed last frame, so a press starts its pulse only once.
    pressed: Option<Target>,
    pub reduce_motion: bool,
}

/// No highlights (offline renders, tests).
pub static NONE: Effects = Effects { effects: Vec::new(), pressed: None, reduce_motion: false };

impl Effects {
    /// Starts (or restarts) a highlight on `target`.
    pub fn start(&mut self, target: Target, kind: Kind, now: f64) {
        self.effects.retain(|e| !(e.target == target && e.kind == kind));
        self.effects.push(Effect { target, kind, start: now });
    }

    /// Call every frame with what is pressed (dragged) now: a new press pulses once.
    pub fn observe_press(&mut self, pressed: Option<Target>, now: f64) {
        if let Some(t) = pressed.filter(|t| self.pressed != Some(*t)) {
            self.start(t, Kind::Press, now);
        }
        self.pressed = pressed;
    }

    /// How far a running highlight has got (0 at its start, towards 1 at its end), or `None`.
    pub fn progress(&self, kind: Kind, target: Target, now: f64) -> Option<f32> {
        self.effects
            .iter()
            .filter(|e| e.kind == kind && e.target == target)
            .map(|e| (now - e.start) / kind.duration())
            .filter(|t| (0.0..1.0 - 1e-6).contains(t))
            .map(|t| t as f32)
            .reduce(f32::min)
    }

    /// The strength (0..=1) of a running flash: Nudge fades out, Identify rises and falls. With
    /// Reduce motion it stays at full strength until it ends.
    pub fn level(&self, kind: Kind, target: Target, now: f64) -> Option<f32> {
        let t = self.progress(kind, target, now)?;
        Some(match kind {
            _ if self.reduce_motion => 1.0,
            Kind::Press | Kind::Nudge => 1.0 - t,
            Kind::Identify => (t * std::f32::consts::PI).sin(),
        })
    }

    /// The press pulse: how far it has grown (0..1), or `None` (also with Reduce motion: no
    /// pulse at all).
    pub fn pulse(&self, target: Target, now: f64) -> Option<f32> {
        (!self.reduce_motion).then(|| self.progress(Kind::Press, target, now)).flatten()
    }

    /// The surfaces with a running Nudge or Identify highlight and its level.
    pub fn surfaces(&self, kind: Kind, now: f64) -> Vec<(u32, f32)> {
        let mut out: Vec<(u32, f32)> = Vec::new();
        for e in self.effects.iter().filter(|e| e.kind == kind) {
            if let (Target::Surface(id), Some(l)) = (e.target, self.level(kind, e.target, now)) {
                if !out.iter().any(|(x, _)| *x == id) {
                    out.push((id, l));
                }
            }
        }
        out
    }

    /// True while any highlight is running.
    pub fn running(&self, now: f64) -> bool {
        self.effects.iter().any(|e| now - e.start < e.kind.duration() - 1e-6)
    }

    /// Forgets highlights that are over. Call once per frame.
    pub fn retain(&mut self, now: f64) {
        self.effects.retain(|e| now - e.start < e.kind.duration() - 1e-6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flashes_last_their_time_and_fade() {
        let mut fx = Effects::default();
        let p = Target::Point(1, 2);
        fx.start(p, Kind::Nudge, 10.0);
        assert_eq!(fx.level(Kind::Nudge, p, 10.0), Some(1.0));
        assert!((fx.level(Kind::Nudge, p, 10.1).unwrap() - 0.5).abs() < 1e-3, "half way through 200 ms");
        assert_eq!(fx.level(Kind::Nudge, p, 10.2), None, "gone after 200 ms");
        assert_eq!(fx.level(Kind::Nudge, Target::Point(1, 1), 10.1), None, "only on what moved");
        let s = Target::Surface(3);
        fx.start(s, Kind::Identify, 20.0);
        assert!(fx.level(Kind::Identify, s, 20.0).unwrap() < 0.01, "the pulse rises from nothing");
        assert!((fx.level(Kind::Identify, s, 20.2).unwrap() - 1.0).abs() < 1e-3, "peaks at 200 ms");
        assert!(fx.level(Kind::Identify, s, 20.39).is_some() && fx.level(Kind::Identify, s, 20.4).is_none());
        assert_eq!(fx.surfaces(Kind::Identify, 20.2).len(), 1);
        assert!(fx.running(20.3) && !fx.running(20.5));
        fx.retain(20.5);
        assert!(fx.surfaces(Kind::Identify, 20.2).is_empty(), "finished highlights are dropped");
    }

    #[test]
    fn a_press_pulses_once_and_reduce_motion_holds_still() {
        let mut fx = Effects::default();
        let p = Target::Point(1, 0);
        fx.observe_press(Some(p), 1.0);
        fx.observe_press(Some(p), 1.1);
        assert!((fx.pulse(p, 1.15).unwrap() - 0.5).abs() < 1e-3, "the pulse started at the press, not again");
        assert_eq!(fx.pulse(p, 1.3), None, "and is over after 300 ms");
        fx.observe_press(None, 2.0);
        fx.observe_press(Some(p), 2.5);
        assert!(fx.pulse(p, 2.5).is_some(), "a new press pulses again");
        fx.reduce_motion = true;
        assert_eq!(fx.pulse(p, 2.5), None, "no pulse with Reduce motion");
        fx.start(p, Kind::Nudge, 3.0);
        assert_eq!(fx.level(Kind::Nudge, p, 3.19), Some(1.0), "a steady flash, still 200 ms");
        assert_eq!(fx.level(Kind::Nudge, p, 3.2), None);
    }
}
