//! What the people mask and the shadow outline say about themselves (`status`, the Health
//! lines, the line under the settings): always what is actually drawn on the projector, so a
//! lit wall is never reported as a working mask.

use lumencast_core::people_mask_fx::{MaskHealth, COVERAGE_CAP, COVERAGE_HARD_CAP, SUDDEN_S};

use crate::people_mask_live::{Drawn, LiveMask};

/// How long `status` keeps saying the mask thread was late, seconds.
const LATE_SHOWN_S: f64 = 2.0;

impl LiveMask {
    /// What the Health line calls it: the people mask, or the outline when only it is on.
    fn what(&self) -> &'static str {
        if self.mask_on {
            "People mask"
        } else {
            "Shadow outline"
        }
    }

    /// The camera is gone (or stopped delivering) and the mask is still drawn, held or fading.
    fn lost_but_drawn(&self) -> bool {
        self.drawn == Drawn::Held || (self.drawn == Drawn::Live && self.frame.health == MaskHealth::CameraLost)
    }

    /// `camera lost — holding (0.4 s)` or `camera lost — fading (strength 0.42)`.
    fn lost_text(&self) -> String {
        let f = &self.frame;
        if f.hold_left_s() > 0.0 && f.envelope >= 0.999 {
            format!("camera lost — holding ({:.1} s)", f.hold_left_s())
        } else {
            format!("camera lost — fading (strength {:.2})", f.envelope)
        }
    }

    /// Why the coverage cap paused it: the rule that fired.
    fn paused_text(&self) -> String {
        if self.frame.jumped {
            format!("paused: coverage jumped (past {:.0}% within {SUDDEN_S} s)", COVERAGE_CAP * 100.0)
        } else {
            format!("paused: covers too much (over {:.0}%)", COVERAGE_HARD_CAP * 100.0)
        }
    }

    /// Why nothing reaches the projector.
    fn not_drawn_reason(&self) -> String {
        if self.camera.is_none() {
            return "no picture from its camera".into();
        }
        if self.mapping.is_none() {
            return "the camera is not aligned to the projector yet".into();
        }
        match self.frame.health {
            MaskHealth::CameraLost => "camera lost".into(),
            MaskHealth::TooMuch => self.paused_text(),
            MaskHealth::Waiting | MaskHealth::Working => "waiting for the camera".into(),
        }
    }

    /// The state word(s), always matching what is drawn.
    pub(crate) fn state(&self) -> String {
        if self.lost_but_drawn() {
            return self.lost_text();
        }
        if self.drawn == Drawn::Nothing {
            return format!("not drawn: {}", self.not_drawn_reason());
        }
        match self.frame.health {
            MaskHealth::TooMuch => self.paused_text(),
            MaskHealth::Working if self.rate.rate(self.now) > 0.0 => "working".into(),
            _ => "waiting for the camera".into(),
        }
    }

    /// `, mask late (using last)` while the mask thread was recently too slow.
    fn late_text(&self) -> &'static str {
        if self.late_at.is_some_and(|t| self.now - t < LATE_SHOWN_S) {
            ", mask late (using last)"
        } else {
            ""
        }
    }

    /// The Health line for projector `id`, if something is wrong.
    pub fn warning(&self, id: u32) -> Option<String> {
        let what = self.what();
        if self.lost_but_drawn() {
            return Some(format!("{what} on P{id}: {}", self.lost_text()));
        }
        if self.camera.is_none() {
            return Some(format!("{what} on P{id}: no picture from its camera"));
        }
        if self.drawn == Drawn::Nothing && self.mapping.is_none() {
            return Some(format!("{what} on P{id}: the camera is not aligned to the projector yet"));
        }
        let text = match self.frame.health {
            MaskHealth::CameraLost => "camera lost".to_string(),
            MaskHealth::TooMuch => self.paused_text(),
            other => other.warning()?.to_string(),
        };
        Some(format!("{what} on P{id}: {text}"))
    }

    /// The people mask's line: state, rate, cost, coverage.
    pub fn mask_status(&self, id: u32) -> String {
        let f = &self.frame;
        let source = if self.models.is_empty() { String::new() } else { format!(" [{}]", self.models) };
        format!(
            "people mask P{id} {} ({}{source}, {:.0} masks/s, {:.2} ms, covers {:.0}%, strength {:.2}{})",
            self.state(),
            self.camera_label,
            self.rate.rate(self.now),
            self.cost_ms,
            f.coverage * 100.0,
            self.drawn_strength,
            self.late_text()
        )
    }

    /// The shadow outline's line, while it is on.
    pub fn outline_status(&self, id: u32) -> Option<String> {
        let o = self.outline.as_ref()?;
        Some(format!("shadow outline P{id} {} ({}, {})", self.state(), self.camera_label, o.describe()))
    }

    /// One line for `status`: the people mask's and the outline's, whichever are on.
    pub fn status(&self, id: u32) -> String {
        let mask = self.mask_on.then(|| self.mask_status(id));
        let lines: Vec<String> = mask.into_iter().chain(self.outline_status(id)).collect();
        if lines.is_empty() {
            return self.mask_status(id);
        }
        lines.join("; ")
    }
}

#[cfg(test)]
mod tests {
    use lumencast_core::people_mask_fx::{LOST_AFTER_S, LOST_HOLD_S};

    use super::*;

    fn drawn(health: MaskHealth, envelope: f32, stale_s: f32, how: Drawn) -> LiveMask {
        let mut live = LiveMask::new();
        live.mask_on = true;
        live.camera = Some(Some("cam".into()));
        live.frame.health = health;
        live.frame.envelope = envelope;
        live.frame.stale_s = stale_s;
        live.drawn = how;
        live.drawn_strength = envelope;
        live
    }

    #[test]
    fn a_held_mask_says_camera_lost_holding_then_fading() {
        let held = drawn(MaskHealth::Working, 1.0, 0.8, Drawn::Held);
        let left = LOST_AFTER_S as f32 + LOST_HOLD_S - 0.8;
        let line = held.mask_status(1);
        assert!(line.starts_with(&format!("people mask P1 camera lost — holding ({left:.1} s)")), "{line}");
        assert!(!line.contains("working"), "{line}");
        assert_eq!(held.warning(1).unwrap(), format!("People mask on P1: camera lost — holding ({left:.1} s)"));
        let fading = drawn(MaskHealth::CameraLost, 0.42, 1.6, Drawn::Held);
        assert!(fading.mask_status(1).starts_with("people mask P1 camera lost — fading (strength 0.42)"));
        // A camera that is still there but stopped delivering says the same.
        let frozen = drawn(MaskHealth::CameraLost, 0.5, 1.7, Drawn::Live);
        assert!(frozen.mask_status(1).contains("camera lost — fading (strength 0.50)"));
    }

    #[test]
    fn nothing_drawn_says_not_drawn_and_why() {
        let mut gone = drawn(MaskHealth::CameraLost, 0.0, 3.0, Drawn::Nothing);
        gone.camera = None;
        let line = gone.mask_status(1);
        assert!(line.starts_with("people mask P1 not drawn: no picture from its camera"), "{line}");
        assert!(line.contains("strength 0.00"), "{line}");
        let unaligned = drawn(MaskHealth::Waiting, 0.0, 0.0, Drawn::Nothing);
        assert!(unaligned.mask_status(1).contains("not drawn: the camera is not aligned"));
    }

    #[test]
    fn working_needs_new_masks() {
        let mut live = drawn(MaskHealth::Working, 1.0, 0.0, Drawn::Live);
        live.now = 5.0;
        assert!(live.mask_status(1).starts_with("people mask P1 waiting for the camera ("), "0 masks/s");
        live.rate.note(3.0);
        for k in 1..=30 {
            live.rate.tick(4.0 + f64::from(k) / 30.0);
        }
        let line = live.mask_status(1);
        assert!(line.starts_with("people mask P1 working (") && line.contains("30 masks/s"), "{line}");
    }

    #[test]
    fn a_paused_mask_says_which_rule_fired() {
        let mut jumped = drawn(MaskHealth::TooMuch, 0.6, 0.0, Drawn::Live);
        jumped.frame.jumped = true;
        assert!(jumped.mask_status(1).starts_with("people mask P1 paused: coverage jumped (past 60% within 0.5 s)"));
        assert!(jumped.warning(1).unwrap().contains("coverage jumped"));
        let full = drawn(MaskHealth::TooMuch, 0.0, 0.0, Drawn::Live);
        assert!(full.mask_status(1).starts_with("people mask P1 paused: covers too much (over 90%)"));
    }

    #[test]
    fn a_late_mask_thread_shows_in_status_for_a_while() {
        let mut live = drawn(MaskHealth::Working, 1.0, 0.0, Drawn::Live);
        live.now = 10.0;
        live.late_at = Some(9.5);
        assert!(live.mask_status(1).ends_with(", mask late (using last))"), "{}", live.mask_status(1));
        live.now = 12.0;
        assert!(!live.mask_status(1).contains("late"));
    }
}
