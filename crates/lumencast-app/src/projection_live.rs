//! "Ignore the projection" in the editor: for every projector whose people mask has it on, the
//! camera's new pictures are compared with what the projector showed one camera delay ago
//! (small copies read back after each frame, `lumencast_render::output_tap`) through the light
//! model learned in the Align window (`camera_light`). The projection-aware mask goes into the
//! people pipeline's fusion, so every effect on that camera sees people the projection would
//! otherwise camouflage.
//!
//! Light models are saved in the data folder (`light/P1-<camera>-<alignment>.ron`, about 30 KB
//! each): they describe this camera and projector in this room, they are too big to sit in a
//! project file that is autosaved and undone, and keying them by the alignment means a new
//! alignment (the camera moved) asks for the light to be learned again by itself.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use glam::DMat3;
use lumencast_core::light_model::{alignment_key, LightModel};
use lumencast_core::people::Mask;
use lumencast_core::people_fusion::ProjectionMask;
use lumencast_core::people_mask::alignment_for;
use lumencast_core::projection_subtract::{
    Layer, OutputFrame, Picture as AwarePicture, SubtractFrame, SubtractHealth, Subtractor,
};
use lumencast_core::Project;
use lumencast_render::output_tap::OutputTap;
use lumencast_render::{wgpu, Engine};

use crate::job_thread::JobThread;
use crate::people::Picture;

/// What "Ignore the projection" is doing on one projector.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum AwareState {
    #[default]
    Off,
    /// The camera is not aligned to the projector.
    NotAligned,
    /// Aligned, but the light was never learned for this alignment.
    NeedsLight,
    /// Learning the light now.
    Learning,
    /// Learned; no picture or projector copy yet.
    Waiting,
    Working {
        /// Share of the lit area found as people.
        coverage: f32,
    },
    /// Most of the lit area differed from the learned light: paused.
    Paused,
    /// The empty wall stopped matching: the camera moved.
    Moved,
}

impl AwareState {
    /// The People block's line.
    pub fn line(&self) -> String {
        match self {
            AwareState::Off => "Off".into(),
            AwareState::NotAligned => "Align the camera to this projector first".into(),
            AwareState::NeedsLight => "Needs light calibration".into(),
            AwareState::Learning => "Learning how the projection looks…".into(),
            AwareState::Waiting => "Waiting for the camera".into(),
            AwareState::Working { coverage } => format!("Working (people in {:.0}% of the lit area)", coverage * 100.0),
            AwareState::Paused => "Paused: most of the picture differs from the learned light".into(),
            AwareState::Moved => "Camera seems to have moved: align again".into(),
        }
    }

    /// What to do next, with the exact command, when it cannot work yet (`needs a light
    /// calibration first: align-camera 1 default light`): for the reply to `people-mask <P>
    /// ignore-projection on`, `status` and Health, after "Ignore the projection".
    pub fn advice(&self, id: u32, camera: Option<&str>) -> Option<String> {
        let cam = camera_word(camera);
        match self {
            AwareState::NotAligned => Some(format!(
                "needs the camera aligned first: align-camera {id} {cam} start, then \
                 align-camera {id} {cam} light"
            )),
            AwareState::NeedsLight => Some(format!("needs a light calibration first: align-camera {id} {cam} light")),
            _ => None,
        }
    }

    /// The Health line, if something needs doing.
    pub fn warning(&self, id: u32) -> Option<String> {
        let text = match self {
            AwareState::NotAligned => "align the camera first (Align webcam to projector…)",
            AwareState::NeedsLight => "learn how the projection looks (Align webcam to projector…)",
            AwareState::Paused => "paused, most of the picture differs from the learned light (learn it again?)",
            AwareState::Moved => "camera seems to have moved: align again",
            _ => return None,
        };
        Some(format!("Ignore the projection on P{id}: {text}"))
    }
}

/// A camera as the command language writes it (`default`, or quoted when it has spaces).
pub fn camera_word(camera: Option<&str>) -> String {
    match camera {
        None => "default".into(),
        Some(c) if c.contains(char::is_whitespace) => format!("\"{c}\""),
        Some(c) => c.into(),
    }
}

/// One camera picture's work for the projection-aware mask thread.
pub struct AwareJob {
    pub now: f64,
    pub picture: Picture,
    pub mirror: bool,
    /// Each projector lighting the view: its model, camera → projector mapping and the copy of
    /// what it showed one camera delay ago.
    pub layers: Vec<(Arc<LightModel>, DMat3, OutputFrame)>,
    pub hint: Option<Mask>,
}

/// Its result.
#[derive(Clone)]
pub struct AwareResult {
    pub frame: SubtractFrame,
    pub cost_ms: f32,
}

/// The work itself (the same on the thread and in tests).
pub fn run_job(sub: &mut Subtractor, job: AwareJob) -> AwareResult {
    let started = Instant::now();
    let layers: Vec<Layer> =
        job.layers.iter().map(|(m, to, f)| Layer { model: m.as_ref(), to_projector: *to, frame: f }).collect();
    let p = &job.picture;
    let pic = AwarePicture { width: p.width, height: p.height, rgba: &p.rgba, counter: p.counter, mirror: job.mirror };
    let frame = sub.update(job.now, &pic, &layers, job.hint.as_ref()).clone();
    AwareResult { frame, cost_ms: started.elapsed().as_secs_f32() * 1000.0 }
}

/// One camera's projection-aware mask at work, on a thread of its own: each new picture is
/// handed over and the newest result used (at most one picture behind, like the other models).
struct LiveCamera {
    thread: JobThread<AwareJob, AwareResult>,
    submitted: Option<u64>,
}

impl Default for LiveCamera {
    fn default() -> Self {
        let mut sub = Subtractor::new();
        Self { thread: JobThread::start("ignore the projection", move |job| run_job(&mut sub, job)), submitted: None }
    }
}

/// A light model looked up for an alignment key (`None`: none is saved for it).
type Looked = (u64, Option<Arc<LightModel>>);

/// Every projector's "Ignore the projection".
#[derive(Default)]
pub struct ProjectionRuntime {
    pub tap: OutputTap,
    /// Where light models are saved (the app's data folder).
    pub data_dir: PathBuf,
    /// Light models by (projector, camera): the alignment key they were looked up for, and the
    /// model if one is saved for it.
    models: HashMap<(u32, Option<String>), Looked>,
    cams: HashMap<Option<String>, LiveCamera>,
    states: HashMap<u32, AwareState>,
    /// Each projector's camera, for the advice's commands.
    cameras: HashMap<u32, Option<String>>,
    /// The (projector, camera) whose light is being learned (its mask waits meanwhile).
    pub learning: Option<(u32, Option<String>)>,
}

/// The folder light models are saved in.
pub fn light_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("light")
}

/// The projectors with "Ignore the projection" on, with their camera.
fn pairs(project: &Project) -> Vec<(u32, Option<String>)> {
    let ids: Vec<u32> = project.projectors.iter().map(|p| p.id).collect();
    project
        .people
        .masks
        .iter()
        .filter(|m| m.ignore_projection && ids.contains(&m.projector))
        .map(|m| (m.projector, m.camera.clone()))
        .collect()
}

impl ProjectionRuntime {
    /// What it is doing on projector `id`.
    pub fn state(&self, id: u32) -> AwareState {
        self.states.get(&id).cloned().unwrap_or_default()
    }

    /// The light model saved for `projector` and `camera` with their current alignment.
    pub fn model(&mut self, project: &Project, projector: u32, camera: &Option<String>) -> Option<&LightModel> {
        let m = alignment_for(&project.space, projector, camera.as_deref())?.matrix()?;
        let key = alignment_key(&m);
        let slot = self.models.entry((projector, camera.clone())).or_insert((key ^ 1, None));
        if slot.0 != key {
            *slot = (key, load(&self.data_dir, projector, camera.as_deref(), key).map(Arc::new));
        }
        slot.1.as_deref()
    }

    /// Saves a learned model and uses it from now on.
    pub fn save(&mut self, model: LightModel) -> Result<PathBuf, String> {
        let dir = light_dir(&self.data_dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
        let path = dir.join(LightModel::file_name(model.projector, model.camera.as_deref(), model.alignment));
        let text = ron::to_string(&model).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("could not save {}: {e}", path.display()))?;
        self.cams.clear();
        self.models.insert((model.projector, model.camera.clone()), (model.alignment, Some(Arc::new(model))));
        Ok(path)
    }

    /// Once a frame before the people pipeline: works out every projector's state from the
    /// alignments and saved models (pictures refine it in [`Self::mask_for`]).
    pub fn begin_frame(&mut self, project: &Project) {
        let pairs = pairs(project);
        self.states.retain(|id, _| pairs.iter().any(|(p, _)| p == id));
        self.cameras = pairs.iter().cloned().collect();
        self.cams.retain(|k, _| pairs.iter().any(|(_, c)| c == k));
        for (id, cam) in pairs {
            let aligned = alignment_for(&project.space, id, cam.as_deref()).and_then(|a| a.matrix()).is_some();
            let state = if self.learning.as_ref().is_some_and(|(p, c)| *p == id && *c == cam) {
                AwareState::Learning
            } else if !aligned {
                AwareState::NotAligned
            } else if self.model(project, id, &cam).is_none() {
                AwareState::NeedsLight
            } else {
                match self.states.get(&id) {
                    Some(s @ (AwareState::Working { .. } | AwareState::Paused | AwareState::Moved)) => s.clone(),
                    _ => AwareState::Waiting,
                }
            };
            self.states.insert(id, state);
        }
    }

    /// The projection-aware mask of camera `key` for its picture at `now` (the editor's clock),
    /// while healthy. `hint`: the last fused person mask.
    pub fn mask_for(
        &mut self,
        project: &Project,
        now: f64,
        key: &Option<String>,
        pic: &Picture,
        mirror: bool,
        hint: Option<&Mask>,
    ) -> Option<ProjectionMask> {
        let ids: Vec<u32> =
            pairs(project).into_iter().filter(|(id, c)| c == key && self.ready(*id)).map(|(id, _)| id).collect();
        if ids.is_empty() {
            return None;
        }
        let cam = self.cams.entry(key.clone()).or_default();
        if cam.submitted != Some(pic.counter) {
            let mut layers = Vec::new();
            for id in &ids {
                let Some(model) = self.models.get(&(*id, key.clone())).and_then(|(_, m)| m.clone()) else { continue };
                let Some(m) = alignment_for(&project.space, *id, key.as_deref()).and_then(|a| a.matrix()) else {
                    continue;
                };
                let Some(frame) = self.tap.frame_at(*id, now - f64::from(model.latency_s)) else { continue };
                layers.push((model, m, frame.clone()));
            }
            if !layers.is_empty() {
                cam.submitted = Some(pic.counter);
                let job = AwareJob { now, picture: pic.clone(), mirror, layers, hint: hint.cloned() };
                cam.thread.submit(job);
            }
        }
        let (_, r) = cam.thread.latest()?;
        let state = match r.frame.health {
            SubtractHealth::Waiting => AwareState::Waiting,
            SubtractHealth::Working => AwareState::Working { coverage: r.frame.coverage },
            SubtractHealth::Flooded => AwareState::Paused,
            SubtractHealth::Moved => AwareState::Moved,
        };
        for id in &ids {
            self.states.insert(*id, state.clone());
        }
        let f = r.frame;
        (f.health == SubtractHealth::Working).then_some(ProjectionMask { mask: f.mask, inside: f.inside })
    }

    fn ready(&self, id: u32) -> bool {
        !matches!(
            self.state(id),
            AwareState::Off | AwareState::NotAligned | AwareState::NeedsLight | AwareState::Learning
        )
    }

    /// After the outputs are drawn at `now`: copies what each learned projector shows (only
    /// those; nothing at all when the feature is off) and picks up finished copies.
    pub fn capture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, engine: &Engine, now: f64) {
        let ids: Vec<u32> = self.states.keys().copied().filter(|id| self.ready(*id)).collect();
        self.tap.retain(&ids);
        for id in &ids {
            if let Some(out) = engine.output(*id) {
                self.tap.capture(device, queue, *id, out, now);
            }
        }
        self.tap.poll(device);
    }

    /// `; ignore the projection P1 working (…, 0.6 ms)` for `status`, empty when off.
    pub fn status_suffix(&self, project: &Project) -> String {
        let mut out = String::new();
        for (id, cam) in pairs(project) {
            let cost = self.cams.get(&cam).and_then(|c| c.thread.latest());
            let cost = cost.map_or(String::new(), |(_, r)| format!(", {:.2} ms", r.cost_ms));
            let state = self.state(id);
            let line = match state.advice(id, cam.as_deref()) {
                Some(advice) => format!(" {advice}"),
                None => format!(": {}", state.line()),
            };
            out.push_str(&format!("; ignore the projection P{id}{line}{cost}"));
        }
        out
    }

    /// Health lines for every projector where it needs something.
    pub fn warnings(&self) -> Vec<String> {
        let mut ids: Vec<&u32> = self.states.keys().collect();
        ids.sort();
        ids.into_iter()
            .filter_map(|id| {
                let state = &self.states[id];
                let cam = self.cameras.get(id).and_then(|c| c.as_deref());
                state.advice(*id, cam).map(|a| format!("Ignore the projection {a}")).or_else(|| state.warning(*id))
            })
            .collect()
    }

    /// The advice for projector `id` right after `people-mask <id> ignore-projection on`,
    /// worked out from the project as it is now (before the next frame).
    pub fn advice_now(&mut self, project: &Project, id: u32) -> Option<String> {
        self.begin_frame(project);
        let camera = project.people.mask(id)?.camera.clone();
        self.state(id).advice(id, camera.as_deref()).map(|a| format!("Ignore the projection {a}"))
    }
}

fn load(data_dir: &Path, projector: u32, camera: Option<&str>, key: u64) -> Option<LightModel> {
    let path = light_dir(data_dir).join(LightModel::file_name(projector, camera, key));
    let text = std::fs::read_to_string(&path).ok()?;
    match ron::from_str::<LightModel>(&text) {
        Ok(m) if m.check().is_ok() && m.alignment == key && m.projector == projector => Some(m),
        Ok(_) => {
            log::warn!("{} does not match this projector and alignment; ignored", path.display());
            None
        }
        Err(e) => {
            log::warn!("could not read {}: {e}", path.display());
            None
        }
    }
}

#[cfg(test)]
#[path = "projection_live_tests.rs"]
mod tests;
