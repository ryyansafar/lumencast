//! "Learn how the projection looks" in the Align window: the projector shows black, white, red,
//! green, blue and a mid grey (every other projector black), and the camera picture of each is
//! taken once it has settled (two pictures averaged). The time from each switch to the camera
//! picture changing is the camera's delay. Then the light model is fitted
//! (`lumencast_core::light_model`) and saved for this alignment (`projection_live`).

use lumencast_core::light_model::{latency_of, median, GridPicture, LightModel, LightPattern, LIGHT_GRID};

use crate::app::App;
use crate::camera_align::{AlignMode, CameraAlign};
use crate::space_ui::chime;
use crate::tap_source::Picture;

/// The shortest wait after a switch before a picture counts, seconds.
pub const LIGHT_SETTLE: f64 = 0.35;
/// The longest wait for the picture to settle, seconds.
const SETTLE_MAX: f64 = 1.2;
/// Pictures averaged per pattern.
const SHOTS: usize = 2;
/// No new picture for this long: the camera stopped, seconds.
const STALLED: f64 = 3.0;
/// The delay assumed when none could be timed, seconds.
const DEFAULT_LATENCY: f64 = 0.1;

/// The patterns being shown and the pictures taken.
pub struct LightLearn {
    /// The pattern shown now (index into [`LightPattern::ALL`]).
    pub i: usize,
    switched: f64,
    seen: u64,
    last_picture: f64,
    samples: Vec<(f64, f32)>,
    shots: Vec<GridPicture>,
    caps: Vec<(LightPattern, GridPicture)>,
    delays: Vec<f64>,
    before: Option<f32>,
    started: f64,
    frames: u32,
}

/// What the learning ended with: the pictures, the camera's delay and the frame rate.
pub struct Learned {
    pub captures: Vec<(LightPattern, GridPicture)>,
    pub latency_s: f64,
    pub fps: f64,
}

/// The average of a few pictures.
fn average(shots: &[GridPicture]) -> GridPicture {
    let mut out = shots[0].clone();
    for (i, c) in out.rgb.iter_mut().enumerate() {
        *c = [0, 1, 2].map(|k| shots.iter().map(|s| s.rgb[i][k]).sum::<f32>() / shots.len() as f32);
    }
    out
}

impl LightLearn {
    pub fn new(now: f64) -> Self {
        Self {
            i: 0,
            switched: now,
            seen: 0,
            last_picture: now,
            samples: Vec::new(),
            shots: Vec::new(),
            caps: Vec::new(),
            delays: Vec::new(),
            before: None,
            started: now,
            frames: 0,
        }
    }

    /// The pattern on the projector now (`None` once done).
    pub fn pattern(&self) -> Option<LightPattern> {
        LightPattern::ALL.get(self.i).copied()
    }

    /// `Learning the light: green (4 of 6)`.
    pub fn progress(&self) -> String {
        match self.pattern() {
            Some(p) => format!("Learning the light: {} ({} of {})", p.label(), self.i + 1, LightPattern::ALL.len()),
            None => "Learned the light".into(),
        }
    }

    /// Has the picture settled: past [`LIGHT_SETTLE`] and the last pictures agree (or waited
    /// long enough)?
    fn settled(&self, now: f64) -> bool {
        let waited = now - self.switched;
        if waited < LIGHT_SETTLE {
            return false;
        }
        let recent: Vec<f32> = self.samples.iter().rev().take(3).map(|(_, v)| *v).collect();
        let steady = recent.len() == 3 && {
            let (lo, hi) = recent.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            hi - lo <= 0.02 * hi.max(0.02)
        };
        steady || waited >= SETTLE_MAX
    }

    /// One frame at `now` with the camera's newest picture (`mirror`: the camera's Mirror).
    /// Returns the result once every pattern is taken, or what went wrong.
    pub fn step(&mut self, now: f64, pic: Option<&Picture>, mirror: bool) -> Option<Result<Learned, String>> {
        self.frames += 1;
        let pattern = self.pattern()?;
        let Some(p) = pic.filter(|p| p.counter != self.seen) else {
            return (now - self.last_picture > STALLED).then(|| Err("the camera stopped sending pictures".into()));
        };
        self.seen = p.counter;
        self.last_picture = now;
        let g = GridPicture::of(p.width, p.height, &p.rgba, mirror, LIGHT_GRID, 2);
        self.samples.push((now, g.mean_luma()));
        if !self.settled(now) {
            return None;
        }
        self.shots.push(g);
        if self.shots.len() < SHOTS {
            return None;
        }
        let shot = average(&self.shots);
        let after = shot.mean_luma();
        if let Some(d) = self.before.and_then(|b| latency_of(self.switched, &self.samples, b, after)) {
            self.delays.push(d);
        }
        self.before = Some(after);
        self.caps.push((pattern, shot));
        self.i += 1;
        self.switched = now;
        self.samples.clear();
        self.shots.clear();
        if self.pattern().is_some() {
            return None;
        }
        let fps = f64::from(self.frames) / (now - self.started).max(1e-3);
        let latency_s = median(&self.delays).unwrap_or(DEFAULT_LATENCY);
        Some(Ok(Learned { captures: std::mem::take(&mut self.caps), latency_s, fps }))
    }
}

impl App {
    /// `align-camera <projector> <camera> light`, or the button: learns how the projection
    /// looks to the camera (needs the alignment).
    pub(crate) fn start_light_learn(&mut self, projector: u32, camera: Option<String>) -> Result<String, String> {
        if self.st.locked() {
            return Err(crate::control::LOCKED_REPLY.into());
        }
        if self.st.project.projector(projector).is_none() {
            return Err(format!("there is no projector {projector}"));
        }
        let cam = camera.as_deref().unwrap_or("default").to_string();
        let aligned = lumencast_core::people_mask::alignment_for(&self.st.project.space, projector, camera.as_deref())
            .is_some_and(|a| a.matrix().is_some());
        if !aligned {
            return Err(format!("align the camera to P{projector} first: align-camera {projector} {cam} start"));
        }
        let mut w = match self.space.tool.take() {
            Some(crate::space_ui::SpaceTool::CameraAlign(w)) if w.projector == projector && w.camera == camera => w,
            _ => Box::new(CameraAlign::new(projector, camera)),
        };
        w.start_light(self.now);
        self.space.tool = Some(crate::space_ui::SpaceTool::CameraAlign(w));
        Ok(format!(
            "learning how the projection looks on P{projector} with '{cam}': the projector shows black, white, red, \
             green, blue and grey (about 3 s); keep people out of the picture"
        ))
    }

    /// One frame of learning the light.
    pub(crate) fn light_tick(&mut self, w: &mut CameraAlign) {
        if w.light.is_none() {
            return;
        }
        let pic = self.align_picture(w);
        let mirror = self.st.project.people.camera(w.camera.as_deref()).mirror;
        self.projection.learning = Some((w.projector, w.camera.clone()));
        let Some(learn) = w.light.as_mut() else { return };
        let Some(result) = learn.step(self.now, pic.as_ref(), mirror) else { return };
        w.light = None;
        w.running = false;
        self.projection.learning = None;
        match result.and_then(|l| self.fit_light(w, l)) {
            Ok(text) => {
                w.message = Some((false, text));
                chime();
            }
            Err(e) => w.message = Some((true, format!("Could not learn the light: {e}."))),
        }
    }

    /// Fits and saves the light model from what was learned.
    fn fit_light(&mut self, w: &CameraAlign, l: crate::camera_light::Learned) -> Result<String, String> {
        let space = &self.st.project.space;
        let m = lumencast_core::people_mask::alignment_for(space, w.projector, w.camera.as_deref())
            .and_then(|a| a.matrix())
            .ok_or("the alignment is gone")?;
        let mut model = LightModel::fit(w.projector, w.camera.clone(), &l.captures, &m)?;
        model.latency_s = l.latency_s as f32;
        model.latency_frames = (l.latency_s * l.fps) as f32;
        let (_, poor) = model.rating();
        let text = format!("Learned how the projection looks: {}.", model.describe());
        self.projection.save(model)?;
        self.st.status = format!("Learned the light of P{}", w.projector);
        Ok(if poor { format!("{text} Dim the room and try again.") } else { text })
    }
}

impl CameraAlign {
    /// Starts learning the light at `now`.
    pub fn start_light(&mut self, now: f64) {
        self.mode = AlignMode::Light;
        self.running = true;
        self.light = Some(LightLearn::new(now));
        self.touch = None;
        self.errors.clear();
        self.message = None;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn picture(level: u8, counter: u64) -> Picture {
        let rgba = (0..64 * 36).flat_map(|_| [level, level, level, 255]).collect();
        Picture { width: 64, height: 36, rgba: Arc::new(rgba), counter }
    }

    /// The camera shows each pattern's level `delay` seconds after the switch.
    #[test]
    fn learning_takes_every_pattern_and_times_the_camera() {
        let mut l = LightLearn::new(0.0);
        let delay = 0.1;
        let mut shown: Vec<(f64, u8)> = vec![(0.0, 0)];
        let mut counter = 0;
        let mut t = 0.0;
        let mut result = None;
        while t < 10.0 && result.is_none() {
            t += 1.0 / 60.0;
            // A new camera picture every other frame, delayed.
            let pattern = l.pattern();
            if shown.last().map(|(_, v)| Some(*v) != pattern.map(|p| p.rgb()[1])).unwrap_or(true) {
                shown.push((t, pattern.map_or(0, |p| p.rgb()[1])));
            }
            let level = shown.iter().rev().find(|(at, _)| t - at >= delay).map_or(0, |(_, v)| *v);
            let pic = (counter % 2 == 0).then(|| picture(level, counter / 2 + 1));
            counter += 1;
            result = l.step(t, pic.as_ref(), false);
        }
        let learned = result.expect("finished").expect("no error");
        assert_eq!(learned.captures.len(), LightPattern::ALL.len());
        assert!((learned.latency_s - delay).abs() < 0.05, "the camera's delay: {}", learned.latency_s);
        assert!(t < 5.0, "a few seconds: {t}");
        assert!((50.0..70.0).contains(&learned.fps));
    }

    #[test]
    fn a_camera_that_stops_is_reported() {
        let mut l = LightLearn::new(0.0);
        assert!(l.step(0.1, Some(&picture(0, 1)), false).is_none());
        let r = l.step(3.5, None, false).unwrap();
        assert!(r.err().unwrap().contains("stopped"));
    }
}
