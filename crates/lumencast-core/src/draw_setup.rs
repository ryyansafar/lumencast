//! The drawing camera: which camera's hands draw on a projector's Drawable walls, and when a
//! hand counts as drawing.
//!
//! It is kept per projector because a camera's alignment is per projector and camera, and every
//! Drawable wall on one projector is on the same wall: the camera chosen for that wall (often the
//! one closest to it, for a workshop) drives all of them. Without one ("Auto") a Drawable wall
//! works as before: its own camera, in the room when calibrated, else in the picture.
//!
//! With a drawing camera only that camera's hands draw, mapped straight through its alignment
//! with the projector (camera picture → projector image, exact for a hand on the flat wall from
//! any angle), so people seen by other cameras cannot paint.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::drawing::HandSample;
use crate::hand_tip::TrackedTip;
use crate::touch_align::WallBand;

/// When a hand draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawWhen {
    /// Touching wall when the camera looks along the wall (its alignment shows a wall band),
    /// else Pointer held.
    #[default]
    Auto,
    /// Only while the hand is on the wall: inside the wall band of a camera along the wall, or
    /// within reach of the wall in the room (calibrated cameras).
    Touching,
    /// Hold the hand still for the hold time to start a stroke, move to draw; the stroke lifts
    /// when the hand is lost or stays still. For a camera facing the wall.
    Held,
}

impl DrawWhen {
    pub const ALL: [DrawWhen; 3] = [DrawWhen::Auto, DrawWhen::Touching, DrawWhen::Held];

    pub fn label(self) -> &'static str {
        match self {
            DrawWhen::Auto => "Auto",
            DrawWhen::Touching => "Touching wall",
            DrawWhen::Held => "Pointer held",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            DrawWhen::Auto => "auto",
            DrawWhen::Touching => "touching",
            DrawWhen::Held => "held",
        }
    }

    pub fn parse(s: &str) -> Option<DrawWhen> {
        match s.trim().to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
            "auto" => Some(DrawWhen::Auto),
            "touching" | "touch" | "touchingwall" | "wall" => Some(DrawWhen::Touching),
            "held" | "hold" | "pointerheld" | "dwell" => Some(DrawWhen::Held),
            _ => None,
        }
    }
}

fn yes() -> bool {
    true
}

/// A projector's drawing camera.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawSetup {
    pub projector: u32,
    /// `None`: the first camera found.
    pub camera: Option<String>,
    pub when: DrawWhen,
    /// Show a ring on the wall where each hand points (filled while it draws).
    #[serde(default = "yes")]
    pub cursor: bool,
}

impl Default for DrawSetup {
    fn default() -> Self {
        Self { projector: 1, camera: None, when: DrawWhen::Auto, cursor: true }
    }
}

impl DrawSetup {
    pub fn new(projector: u32, camera: Option<String>) -> Self {
        Self { projector, camera, ..Self::default() }
    }

    pub fn check(&self) -> Result<(), String> {
        if self.camera.as_deref().is_some_and(|n| n.trim().is_empty() || n.chars().any(char::is_control)) {
            return Err(format!("P{} drawing camera: a camera name must be on one line", self.projector));
        }
        Ok(())
    }

    /// One line for `list`.
    pub fn describe(&self) -> String {
        let cam = self.camera.as_deref().unwrap_or("default camera");
        let cursor = if self.cursor { ", cursor on" } else { "" };
        format!(
            "P{} drawing camera: {cam}, draw when {}{cursor}",
            self.projector,
            self.when.label().to_ascii_lowercase()
        )
    }

    /// What Auto means for a camera with (or without) a wall band.
    pub fn resolved(&self, band: bool) -> DrawWhen {
        match self.when {
            DrawWhen::Auto if band => DrawWhen::Touching,
            DrawWhen::Auto => DrawWhen::Held,
            w => w,
        }
    }
}

/// How touching the wall is told apart from hovering.
#[derive(Clone, Debug, PartialEq)]
pub enum TouchTest {
    /// The camera looks along the wall: a tip inside the band touches.
    Band(WallBand),
    /// Content points of the room's hands within reach of the wall (calibrated cameras): a tip
    /// near one of them touches.
    Room(Vec<Vec2>),
    /// Nothing measures it: held strokes.
    Unknown,
}

/// A tip this close (content units) to a room hand on the wall is that hand.
pub const ROOM_GATE: f32 = 0.08;

/// The Drawable wall's hand samples from the drawing camera's tips: `to_content` maps a camera
/// picture point onto the surface's content, `when` is already resolved (Touching or Held).
pub fn drawing_samples(
    tips: &[TrackedTip],
    to_content: impl Fn(Vec2) -> Option<Vec2>,
    when: DrawWhen,
    test: &TouchTest,
) -> Vec<HandSample> {
    let mut out = Vec::new();
    for t in tips {
        let Some(at) = to_content(t.tip.at) else { continue };
        let touching = match (when, test) {
            (DrawWhen::Touching, TouchTest::Band(b)) => Some(b.touches(t.tip.at)),
            (DrawWhen::Touching, TouchTest::Room(hands)) => Some(hands.iter().any(|h| h.distance(at) <= ROOM_GATE)),
            _ => None,
        };
        // Held strokes: a hand resting by the side never starts one.
        if touching.is_none() && !t.tip.raised {
            continue;
        }
        out.push(HandSample { person: u64::from(t.tip.person), hand: t.tip.hand, at, touching });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hand_tip::HandTip;

    fn tip(person: u32, at: Vec2, raised: bool) -> TrackedTip {
        TrackedTip { tip: HandTip { person, hand: 1, at, snapped: true, raised }, held: false }
    }

    #[test]
    fn auto_picks_touching_for_a_camera_along_the_wall_else_held() {
        let s = DrawSetup::new(1, Some("Wall cam".into()));
        assert_eq!(s.resolved(true), DrawWhen::Touching);
        assert_eq!(s.resolved(false), DrawWhen::Held);
        let held = DrawSetup { when: DrawWhen::Held, ..s.clone() };
        assert_eq!(held.resolved(true), DrawWhen::Held);
        assert!(s.describe().contains("Wall cam, draw when auto"));
        for w in DrawWhen::ALL {
            assert_eq!(DrawWhen::parse(w.key()), Some(w));
            assert_eq!(DrawWhen::parse(w.label()), Some(w));
        }
        let text = ron::to_string(&s).unwrap();
        assert_eq!(ron::from_str::<DrawSetup>(&text).unwrap(), s);
        assert!(DrawSetup::new(1, Some(" ".into())).check().is_err());
    }

    #[test]
    fn samples_follow_the_touch_test() {
        let aspect = 16.0 / 9.0;
        let line = |s: f32| Vec2::new(0.1 + 0.8 * s, 0.6 - 0.1 * s);
        let band = WallBand::fit(&(0..9).map(|i| line(i as f32 / 8.0)).collect::<Vec<_>>(), aspect).unwrap();
        let tips = [tip(1, line(0.5), true), tip(2, line(0.5) + Vec2::new(0.0, 0.1), true), tip(3, line(0.2), false)];
        let id = |p: Vec2| Some(p);
        let s = drawing_samples(&tips, id, DrawWhen::Touching, &TouchTest::Band(band));
        let touching: Vec<Option<bool>> = s.iter().map(|h| h.touching).collect();
        assert_eq!(touching, vec![Some(true), Some(false), Some(true)], "a lowered hand on the wall still draws");
        let held = drawing_samples(&tips, id, DrawWhen::Held, &TouchTest::Unknown);
        assert_eq!(held.len(), 2, "held: only raised hands");
        assert!(held.iter().all(|h| h.touching.is_none()));
        let room = TouchTest::Room(vec![line(0.5) + Vec2::new(0.03, 0.0)]);
        let s = drawing_samples(&tips[..2], id, DrawWhen::Touching, &room);
        assert_eq!(s.iter().map(|h| h.touching).collect::<Vec<_>>(), vec![Some(true), Some(false)]);
    }
}
