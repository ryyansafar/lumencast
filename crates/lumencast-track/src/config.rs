//! Tracker settings with defaults for a 30 fps webcam watching people, plus validation.

use std::fmt;

use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Everything that can go wrong, with a message meant for the person setting up the show.
#[derive(Clone, Debug, PartialEq)]
pub enum TrackError {
    /// A [`TrackConfig`] value is out of range.
    InvalidConfig(String),
    /// The frame handed to [`crate::PeopleTracker::process`] does not match its size.
    InvalidFrame(String),
    /// The calibration points do not define a usable mapping.
    InvalidCalibration(String),
}

impl fmt::Display for TrackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrackError::InvalidConfig(m) => write!(f, "invalid tracking setting: {m}"),
            TrackError::InvalidFrame(m) => write!(f, "invalid camera frame: {m}"),
            TrackError::InvalidCalibration(m) => write!(f, "invalid calibration: {m}"),
        }
    }
}

impl std::error::Error for TrackError {}

/// How foreground (people) is told apart from the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetectMode {
    /// Compare with a learned picture of the empty scene. Sees people standing still. Needs a
    /// stable scene: keep the projection out of view or cover it with ignore zones.
    #[default]
    Background,
    /// Compare with the last few frames. Only sees people while they move, but copes with a
    /// background that keeps changing.
    Motion,
}

/// How reported positions are smoothed over time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Smoothing {
    /// Raw blob positions.
    Off,
    /// Exponential moving average per frame; `alpha` 1 = no smoothing, 0.1 = very smooth.
    Ema { alpha: f32 },
    /// One-euro filter (Casiez et al. 2012): heavy smoothing when still, little lag when
    /// moving. `min_cutoff` (Hz) sets the smoothing at rest, `beta` how fast the cutoff rises
    /// with speed (in normalized frame units per second), `d_cutoff` (Hz) smooths the speed.
    OneEuro { min_cutoff: f32, beta: f32, d_cutoff: f32 },
}

impl Default for Smoothing {
    fn default() -> Self {
        Smoothing::OneEuro { min_cutoff: 1.0, beta: 80.0, d_cutoff: 1.0 }
    }
}

/// Tracker settings. Every field has a default, so a stored config only needs what changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackConfig {
    /// Working grid width in cells; frames are box-filtered down to this (default 320).
    pub grid_width: u32,
    /// Working grid height in cells (default 180).
    pub grid_height: u32,
    /// Background (default) or motion detection.
    pub mode: DetectMode,
    /// Luma difference (0..255) a cell needs from the background (or a recent frame in motion
    /// mode), after removing global brightness changes, to count as a person (default 18).
    pub threshold: f32,
    /// Frames averaged into the empty-scene background at start and after
    /// [`crate::PeopleTracker::learn_background_now`] (default 30, one second).
    pub learn_frames: u32,
    /// Per-frame rate at which the background follows the scene where nobody is (default
    /// 0.002: lighting drift is followed within a few minutes; global flashes are removed by
    /// brightness compensation, not by learning).
    pub learning_rate: f32,
    /// Something that stays foreground this many frames is taken into the background (a
    /// dropped bag, a person standing still for a very long time). Default 1800 (60 s at
    /// 30 fps); 0 never absorbs anything.
    pub absorb_after_frames: u32,
    /// Per-frame rate of that absorption once it starts (default 0.03: fades in about 2 s).
    pub absorb_rate: f32,
    /// Motion mode: how many previous frames are compared with the current one (default 3).
    pub motion_window: u32,
    /// Motion mode: extra dilation (cells) of the moving pixels, so a moving body becomes one
    /// blob rather than its edges (default 3).
    pub motion_dilate: u32,
    /// Closing radius in cells (dilate, then erode) that joins the parts of one body after
    /// the 3x3 majority filter removed speckles (default 2; larger also joins nearby people).
    pub close_radius: u32,
    /// Holes in a blob up to this fraction of the frame are filled (default 0.01).
    pub max_hole_area: f32,
    /// Blobs smaller than this fraction of the frame are ignored (default 0.002, about 11 x 11
    /// cells of the default grid).
    pub min_area: f32,
    /// Largest movement per frame, in frame heights, for a blob to keep a person's id
    /// (default 0.1). The allowed jump grows while the person is out of sight.
    pub max_jump: f32,
    /// Frames a person keeps their id after disappearing, e.g. behind a pole (default 15).
    pub linger: u32,
    /// Consecutive frames a new blob must be seen before it becomes a person (default 3).
    pub confirm: u32,
    /// Most people reported, largest first (default 8).
    pub max_people: u32,
    /// Position smoothing (default one-euro).
    pub smoothing: Smoothing,
    /// Blur radius in cells of the soft silhouette mask (default 4; 0 = same as the binary mask).
    pub glow_radius: u32,
    /// Flip x in everything reported (people and masks), for a mirror-like show. Ignore zones
    /// and calibration stay in the camera's own, unmirrored, picture.
    pub mirror: bool,
    /// Polygons in normalized camera coordinates (0..1, x right, y down, unmirrored) where
    /// nothing counts as a person, e.g. the projection itself or a moving screen.
    pub ignore_zones: Vec<Vec<Vec2>>,
}

impl Default for TrackConfig {
    fn default() -> Self {
        Self {
            grid_width: 320,
            grid_height: 180,
            mode: DetectMode::Background,
            threshold: 18.0,
            learn_frames: 30,
            learning_rate: 0.002,
            absorb_after_frames: 1800,
            absorb_rate: 0.03,
            motion_window: 3,
            motion_dilate: 3,
            close_radius: 2,
            max_hole_area: 0.01,
            min_area: 0.002,
            max_jump: 0.1,
            linger: 15,
            confirm: 3,
            max_people: 8,
            smoothing: Smoothing::default(),
            glow_radius: 4,
            mirror: false,
            ignore_zones: Vec::new(),
        }
    }
}

fn range<T: PartialOrd + fmt::Display + Copy>(name: &str, v: T, lo: T, hi: T) -> Result<(), TrackError> {
    if v >= lo && v <= hi {
        Ok(())
    } else {
        Err(TrackError::InvalidConfig(format!("{name} must be between {lo} and {hi} (got {v})")))
    }
}

/// Like [`range`] for floats, also rejecting NaN and infinities by name.
fn frange(name: &str, v: f32, lo: f32, hi: f32) -> Result<(), TrackError> {
    if !v.is_finite() {
        return Err(TrackError::InvalidConfig(format!("{name} must be a number (got {v})")));
    }
    range(name, v, lo, hi)
}

impl TrackConfig {
    /// Checks every value, naming the first one that is out of range.
    pub fn validate(&self) -> Result<(), TrackError> {
        range("grid_width", self.grid_width, 16, 1280)?;
        range("grid_height", self.grid_height, 9, 720)?;
        frange("threshold", self.threshold, 1.0, 254.0)?;
        range("learn_frames", self.learn_frames, 1, 600)?;
        frange("learning_rate", self.learning_rate, 0.0, 1.0)?;
        range("absorb_after_frames", self.absorb_after_frames, 0, 60_000)?;
        frange("absorb_rate", self.absorb_rate, 1e-4, 1.0)?;
        range("motion_window", self.motion_window, 1, 8)?;
        range("motion_dilate", self.motion_dilate, 0, 8)?;
        range("close_radius", self.close_radius, 0, 8)?;
        frange("max_hole_area", self.max_hole_area, 0.0, 0.5)?;
        frange("min_area", self.min_area, 0.0, 0.5)?;
        frange("max_jump", self.max_jump, 1e-3, 2.0)?;
        range("linger", self.linger, 0, 300)?;
        range("confirm", self.confirm, 1, 30)?;
        range("max_people", self.max_people, 1, 64)?;
        range("glow_radius", self.glow_radius, 0, 16)?;
        match self.smoothing {
            Smoothing::Off => {}
            Smoothing::Ema { alpha } => frange("smoothing alpha", alpha, 1e-3, 1.0)?,
            Smoothing::OneEuro { min_cutoff, beta, d_cutoff } => {
                frange("smoothing min_cutoff", min_cutoff, 1e-3, 100.0)?;
                frange("smoothing beta", beta, 0.0, 10_000.0)?;
                frange("smoothing d_cutoff", d_cutoff, 1e-3, 100.0)?;
            }
        }
        for (i, zone) in self.ignore_zones.iter().enumerate() {
            if zone.len() < 3 {
                return Err(TrackError::InvalidConfig(format!("ignore zone {} needs at least 3 points", i + 1)));
            }
            if zone.iter().any(|p| !p.is_finite()) {
                return Err(TrackError::InvalidConfig(format!(
                    "ignore zone {} has a point that is not a number",
                    i + 1
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_round_trip() {
        let c = TrackConfig::default();
        c.validate().unwrap();
        let text = ron::to_string(&c).unwrap();
        assert_eq!(ron::from_str::<TrackConfig>(&text).unwrap(), c);
    }

    #[test]
    fn partial_config_takes_defaults() {
        let c: TrackConfig = ron::from_str("(mirror: true, mode: Motion)").unwrap();
        assert!(c.mirror);
        assert_eq!(c.mode, DetectMode::Motion);
        assert_eq!(c.grid_width, 320);
    }

    #[test]
    fn nonsense_is_rejected_with_the_field_name() {
        let bad = [
            TrackConfig { grid_width: 0, ..Default::default() },
            TrackConfig { threshold: f32::NAN, ..Default::default() },
            TrackConfig { min_area: -0.1, ..Default::default() },
            TrackConfig { confirm: 0, ..Default::default() },
            TrackConfig { smoothing: Smoothing::Ema { alpha: 0.0 }, ..Default::default() },
            TrackConfig { ignore_zones: vec![vec![Vec2::ZERO, Vec2::ONE]], ..Default::default() },
        ];
        let names = ["grid_width", "threshold", "min_area", "confirm", "alpha", "ignore zone 1"];
        for (c, name) in bad.iter().zip(names) {
            let e = c.validate().unwrap_err().to_string();
            assert!(e.contains(name), "{e}");
        }
    }
}
