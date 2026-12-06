//! People for the interactive effects: every camera that watches people (plugged-in and network
//! cameras from the camera hub, movie files played as cameras, the simulation's virtual cameras)
//! goes through the same pipeline: tracker, pose and segmentation workers per camera, people in
//! the camera's picture, people in the room for calibrated cameras (triangulated when two or more
//! see the same person), merged with the sensor bus's people, predicted 80 ms ahead, with a
//! primary viewer. The result is a [`PeopleFrame`] handed to the renderer every frame.

mod fusion;
pub mod record;
mod workers;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use glam::{Vec2, Vec3};
use lumencast_core::people::{
    fuse, CameraPeople, Keypoint, Mask, Observation, PeopleFrame, Person2D, RoomPerson, KEYPOINTS,
};
use lumencast_core::people_fusion::ProjectionMask;
use lumencast_core::people_setup::{is_hub_camera, CameraSetup, VIDEO_CAMERA, VIRTUAL_CAMERA};
use lumencast_core::people_sim::{render_picture, virtual_view, Crowd};
use lumencast_core::space::CameraCalibration;
use lumencast_core::{Project, SourceKind};
use lumencast_sensors::{MergerConfig, PeopleMerger, SourceId, SourceKind as SensorKind};
use lumencast_video::{VideoOptions, VideoPlayer};

pub use record::Recorder;
pub use workers::CameraWorkers;

/// "Ignore the projection" for one camera's new picture: the camera key, the picture, the
/// camera's Mirror and the last fused person mask (kept out of the wall's fits). Returns the
/// projection-aware mask while it is healthy.
pub type ProjectionHook<'a> = dyn FnMut(&Option<String>, &Picture, bool, Option<&Mask>) -> Option<ProjectionMask> + 'a;

/// A camera picture for the Cameras panel's thumbnails and for the workers.
#[derive(Clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub counter: u64,
}

/// A movie file played as a camera.
struct VideoCamera {
    player: Option<VideoPlayer>,
    error: Option<String>,
}

/// Size of the simulation's rendered camera pictures (for the panel and the real models).
const SIM_PICTURE: (u32, u32) = (320, 180);

/// The people pipeline of the editor.
pub struct PeopleHub {
    workers: HashMap<Option<String>, CameraWorkers>,
    /// Fusion and held people per camera.
    states: HashMap<Option<String>, fusion::CameraState>,
    videos: HashMap<String, VideoCamera>,
    merger: PeopleMerger,
    pictures: HashMap<Option<String>, Picture>,
    frame: PeopleFrame,
    started: Instant,
    counter: u64,
    pub recorder: Option<Recorder>,
    /// Cameras the Cameras panel shows (they run while it is open).
    pub panel: Vec<Option<String>>,
    /// The panel shows silhouette masks (their cameras run the segmentation model).
    pub panel_masks: bool,
    /// The project's folder, for movie files played as cameras with relative paths.
    pub root: Option<std::path::PathBuf>,
    /// A fixed clock for the simulation (tests and screenshots).
    pub frozen_time: Option<f64>,
    /// The simulated people this frame (empty when not simulating), for the Room view.
    pub crowd: Vec<lumencast_core::people_sim::SimPerson>,
    /// The camera Touch the dots watches (its hands, with the person mask), while it runs.
    pub touch_camera: Option<Option<String>>,
}

impl Default for PeopleHub {
    fn default() -> Self {
        Self {
            workers: HashMap::new(),
            states: HashMap::new(),
            videos: HashMap::new(),
            merger: PeopleMerger::new(MergerConfig::default()),
            pictures: HashMap::new(),
            frame: PeopleFrame::default(),
            started: Instant::now(),
            counter: 0,
            recorder: None,
            panel: Vec::new(),
            panel_masks: false,
            root: None,
            frozen_time: None,
            crowd: Vec::new(),
            touch_camera: None,
        }
    }
}

/// Every camera people are watched with, in a stable order: the Cameras panel's, the ones added
/// for tracking, and the ones the people effects use.
pub fn people_cameras(project: &Project, panel: &[Option<String>]) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::new();
    let mut add = |c: Option<String>| {
        if !out.contains(&c) {
            out.push(c);
        }
    };
    for c in &project.people.cameras {
        add(c.camera.clone());
    }
    for m in project.people.masks.iter().filter(|m| m.enabled) {
        add(m.camera.clone());
    }
    for s in project.surfaces().filter(|s| !s.is_mask()) {
        if let Some(view) = s.source.kind.camera_view() {
            add(view.camera.clone());
        }
    }
    for d in &project.people.drawing {
        add(d.camera.clone());
    }
    for c in panel {
        add(c.clone());
    }
    out
}

/// The calibration of camera `key` in the project, if it was calibrated (a calibration the
/// camera wizard started but has not solved yet does not count).
pub fn calibration_of(project: &Project, key: Option<&str>) -> Option<CameraCalibration> {
    let space = &project.space;
    match key {
        Some(k) => space.camera(k).filter(|c| c.is_calibrated()).cloned(),
        None => {
            let cams: Vec<&CameraCalibration> = space.cameras.iter().filter(|c| c.is_calibrated()).collect();
            cams.iter()
                .find(|c| c.camera.is_empty() || c.camera.eq_ignore_ascii_case("default"))
                .or_else(|| (cams.len() == 1).then(|| &cams[0]))
                .map(|c| (*c).clone())
        }
    }
}

fn person_from_pose(p: &lumencast_pose::TrackedPose) -> Person2D {
    let mut k = [Keypoint::default(); KEYPOINTS];
    for (dst, src) in k.iter_mut().zip(p.pose.keypoints.iter()) {
        *dst = Keypoint::new(src.x, src.y, if p.missed > 0 { src.score * 0.5 } else { src.score });
    }
    let (lo, hi) = (p.pose.bbox.min, p.pose.bbox.max);
    Person2D {
        id: p.id,
        centroid: (lo + hi) * 0.5,
        feet: Vec2::new((lo.x + hi.x) * 0.5, hi.y),
        bbox: [lo, hi],
        velocity: p.velocity,
        keypoints: Some(k),
        confidence: p.pose.score,
    }
}

fn person_from_blob(p: &lumencast_track::Person) -> Person2D {
    Person2D {
        id: p.id,
        centroid: p.centroid,
        feet: p.feet,
        bbox: [p.bbox.min, p.bbox.max],
        velocity: p.velocity,
        keypoints: None,
        confidence: p.confidence,
    }
}

impl PeopleHub {
    /// The newest frame (empty before the first update).
    pub fn frame(&self) -> &PeopleFrame {
        &self.frame
    }

    /// The newest picture of camera `key`, for thumbnails.
    pub fn picture(&self, key: &Option<String>) -> Option<&Picture> {
        self.pictures.get(key)
    }

    pub fn workers(&self, key: &Option<String>) -> Option<&CameraWorkers> {
        self.workers.get(key)
    }

    /// The pose model running on the camera `is_camera` picks out, if any, for the calibration
    /// wizards' tap mode and live check (so one camera never runs two pose models).
    pub fn shared_pose(&self, is_camera: impl Fn(Option<&str>) -> bool) -> Option<crate::tap_source::SharedPose> {
        self.workers.iter().filter(|(k, _)| is_camera(k.as_deref())).find_map(|(_, w)| {
            let p = w.pose.as_ref()?;
            Some(crate::tap_source::SharedPose { status: p.status(), latest: p.latest() })
        })
    }

    /// Why a movie played as a camera cannot play, if it cannot.
    pub fn video_error(&self, key: &str) -> Option<String> {
        self.videos.get(key).and_then(|v| v.error.clone())
    }

    /// Learn the empty room now on camera `key` (`None`: the first camera). False if that
    /// camera does not track people.
    pub fn learn_background(&self, key: Option<&str>) -> bool {
        let key = key.map(str::to_string);
        match self.workers.get(&key).and_then(|w| w.track.as_ref()) {
            Some(t) => {
                t.learn_background();
                true
            }
            None => false,
        }
    }

    /// People held right now (the camera lost them a moment ago), over every camera.
    pub fn held(&self) -> usize {
        self.states.values().map(|s| s.hold.held(self.frame.time)).sum()
    }

    /// One frame: reads every people camera (`hub_frame` gives a hub camera's newest picture),
    /// runs the workers and the simulation and builds the [`PeopleFrame`]. `show_locked`: the
    /// locked Show view, where the simulation only runs when explicitly allowed. `projection`
    /// gives a camera's projection-aware mask ("Ignore the projection").
    pub fn update(
        &mut self,
        project: &Project,
        hub_frame: impl Fn(Option<&str>) -> Option<Picture>,
        sensors: Vec<lumencast_sensors::PeopleFrame>,
        show_locked: bool,
        projection: &mut ProjectionHook,
    ) -> &PeopleFrame {
        self.sync_linger(project.people.hold_s);
        let time = self.frozen_time.unwrap_or_else(|| self.started.elapsed().as_secs_f64());
        let sim = &project.people.sim;
        let simulating = sim.enabled && (!show_locked || sim.allow_in_show);
        // While simulating, "the first camera found" is the first virtual camera.
        let default_alias: Option<String> = simulating.then(|| sim.cameras.first().map(|c| c.key())).flatten();
        let mut keys = people_cameras(project, &self.panel);
        let touch_camera = self.touch_camera.clone();
        if let Some(c) = touch_camera.clone().filter(|c| !keys.contains(c)) {
            keys.push(c);
        }
        if let Some(alias) = default_alias.clone().filter(|_| sim.through_models && keys.contains(&None)) {
            if !keys.contains(&Some(alias.clone())) {
                keys.push(Some(alias));
            }
        }
        let wants = |configured: &Option<String>, key: &Option<String>| {
            configured == key || (configured.is_none() && key.is_some() && *key == default_alias)
        };
        let masks_wanted = |key: &Option<String>| {
            project
                .surfaces()
                .any(|s| matches!(&s.source.kind, SourceKind::Silhouette(fx) if wants(&fx.view.camera, key)))
                || project.people.masks.iter().any(|m| m.enabled && wants(&m.camera, key))
                // Hand tips snap to the person mask: drawing cameras and Touch the dots want it.
                || project.people.drawing.iter().any(|d| wants(&d.camera, key))
                || touch_camera.as_ref().is_some_and(|c| wants(c, key))
        };
        // Pictures from the hub and from movie files.
        self.videos.retain(|k, _| keys.iter().any(|c| c.as_deref() == Some(k.as_str())));
        let mut pictures: HashMap<Option<String>, Picture> = HashMap::new();
        for key in &keys {
            let name = key.as_deref();
            if let Some(path) = name.and_then(|n| n.strip_prefix(VIDEO_CAMERA)) {
                if let Some(p) = self.video_picture(name.unwrap_or_default(), path, project) {
                    pictures.insert(key.clone(), p);
                }
            } else if is_hub_camera(name) {
                if let Some(p) = hub_frame(name) {
                    pictures.insert(key.clone(), p);
                }
            }
        }
        // The simulation.
        let crowd_people = simulating.then(|| Crowd::new(sim, project.space.wall_width()).at(time as f32));
        self.counter += 1;
        self.crowd = crowd_people.clone().unwrap_or_default();
        let mut sim_views: Vec<CameraPeople> = Vec::new();
        if let Some(people) = &crowd_people {
            for cam in &sim.cameras {
                let key = Some(cam.key());
                let wants_picture =
                    sim.through_models || self.panel.contains(&key) || touch_camera.as_ref() == Some(&key);
                if wants_picture {
                    let cal = cam.calibration();
                    let rgba = render_picture(&cal, people, SIM_PICTURE.0, SIM_PICTURE.1);
                    let p = Picture {
                        width: SIM_PICTURE.0,
                        height: SIM_PICTURE.1,
                        rgba: Arc::new(rgba),
                        counter: self.counter,
                    };
                    pictures.insert(key.clone(), p);
                }
                sim_views.push(virtual_view(cam, people, self.counter));
            }
        }
        // Workers: hub cameras and movies always; virtual cameras only through the real models.
        let worker_keys: Vec<Option<String>> = keys
            .iter()
            .filter(|k| !k.as_deref().is_some_and(|n| n.starts_with(VIRTUAL_CAMERA)) || sim.through_models)
            .filter(|k| pictures.contains_key(*k) || !k.as_deref().is_some_and(|n| n.starts_with(VIRTUAL_CAMERA)))
            .cloned()
            .collect();
        self.workers.retain(|k, _| worker_keys.contains(k));
        self.states.retain(|k, _| worker_keys.contains(k));
        let mut cameras: Vec<CameraPeople> = Vec::new();
        for key in &worker_keys {
            let setup = project.people.camera(key.as_deref());
            let wants_mask = masks_wanted(key) || (self.panel_masks && self.panel.contains(key));
            let label = key.clone().unwrap_or_else(|| "Default camera".into());
            let workers = self.workers.entry(key.clone()).or_insert_with(|| CameraWorkers::new(&label));
            workers.sync(&setup, wants_mask);
            if let Some(p) = pictures.get(key) {
                workers.feed(p.width, p.height, &p.rgba, p.counter, Instant::now());
            }
            let aspect = pictures.get(key).map_or(16.0 / 9.0, |p| p.width as f32 / p.height.max(1) as f32);
            let hint = self.frame.cameras.iter().find(|c| c.key == *key).and_then(|c| c.mask.as_ref());
            let aware = pictures.get(key).and_then(|p| projection(key, p, setup.mirror, hint));
            let state = self.states.entry(key.clone()).or_default();
            let view = camera_people(key.clone(), label, aspect, workers, &setup, state, aware.as_ref());
            let mut view = state.hold(time, view, project.people.hold_s);
            if let Some(real) = sim_views.iter().find(|v| v.key == *key) {
                view.simulated = true;
                view.calibration = real.calibration.clone();
            }
            if view.calibration.is_none() {
                view.calibration = calibration_of(project, key.as_deref());
            }
            cameras.push(view);
        }
        for v in sim_views {
            if !cameras.iter().any(|c| c.key == v.key) {
                cameras.push(v);
            }
        }
        if let Some(rec) = &mut self.recorder {
            if let Some(p) = pictures.get(&rec.camera) {
                rec.push(p);
            }
        }
        self.pictures = pictures;
        let room = self.room_people(&cameras, sensors);
        // While simulating, "the first camera found" is the simulation's first virtual camera,
        // so every effect (and people mask) on the default camera follows the simulated people;
        // a real camera chosen by name keeps its own picture.
        let default_camera = default_alias;
        self.frame = PeopleFrame { time, cameras, room, primary_viewer: self.merger.primary_id(), default_camera };
        &self.frame
    }

    /// Room people the sensors and cameras lose are kept at least as long as camera people.
    fn sync_linger(&mut self, hold_s: f32) {
        let linger = hold_s.max(MergerConfig::default().linger);
        if (self.merger.config().linger - linger).abs() > 1e-4 {
            let cfg = MergerConfig { linger, ..self.merger.config().clone() };
            self.merger.set_config(cfg);
        }
    }

    fn video_picture(&mut self, key: &str, path: &str, project: &Project) -> Option<Picture> {
        let root = self.root.clone();
        let entry = self.videos.entry(key.to_string()).or_insert_with(|| {
            let _ = project;
            let file = lumencast_core::source::resolve_media(root.as_deref(), path);
            match VideoPlayer::open(&file, VideoOptions::default()) {
                Ok(player) => VideoCamera { player: Some(player), error: None },
                Err(e) => VideoCamera { player: None, error: Some(e.to_string()) },
            }
        });
        let f = entry.player.as_ref()?.latest_frame()?;
        Some(Picture { width: f.width, height: f.height, rgba: f.rgba.clone(), counter: f.counter })
    }

    /// People in the room from every calibrated camera (fused) and the sensors, merged.
    fn room_people(
        &mut self,
        cameras: &[CameraPeople],
        sensors: Vec<lumencast_sensors::PeopleFrame>,
    ) -> Vec<RoomPerson> {
        let now = Instant::now();
        let mut frames = sensors;
        for simulated in [false, true] {
            let obs: Vec<Observation> = cameras
                .iter()
                .enumerate()
                .filter(|(_, c)| c.simulated == simulated)
                .filter_map(|(i, c)| Some((i, c.calibration.as_ref()?, c)))
                .flat_map(|(i, cal, c)| c.people.iter().filter_map(move |p| Observation::of(i, cal, p)))
                .collect();
            if obs.is_empty() {
                continue;
            }
            let name = if simulated { "sim" } else { "cameras" };
            let people = fuse(&obs)
                .into_iter()
                .enumerate()
                .map(|(i, f)| lumencast_sensors::RoomPerson {
                    id: i as u64 + 1,
                    source: SourceId::new(SensorKind::Pose, name),
                    feet: f.feet,
                    head: Some(f.head),
                    hands: f.hands,
                    confidence: f.weight,
                    ..Default::default()
                })
                .collect();
            frames.push(lumencast_sensors::PeopleFrame {
                source: SourceId::new(SensorKind::Pose, name),
                received: now,
                frame: Some(self.counter),
                people,
            });
        }
        self.merger.update(&frames, now);
        self.merger
            .predicted()
            .into_iter()
            .map(|p| RoomPerson {
                id: p.id,
                feet: p.feet,
                head: p.head,
                hands: p.hands,
                velocity: p.velocity,
                confidence: p.confidence,
                simulated: p.source.name == "sim",
                source: p.source.to_string(),
            })
            .collect()
    }
}

/// What one camera's workers see now, with its person mask fused (`aware`: the
/// projection-aware mask while it is healthy).
fn camera_people(
    key: Option<String>,
    label: String,
    aspect: f32,
    w: &CameraWorkers,
    setup: &CameraSetup,
    state: &mut fusion::CameraState,
    aware: Option<&ProjectionMask>,
) -> CameraPeople {
    let blobs = w.people();
    let poses = w.poses();
    let mut people: Vec<Person2D> = match &poses {
        Some(r) if !r.people.is_empty() => r.people.iter().map(person_from_pose).collect(),
        _ => blobs.as_ref().map(|b| b.people.iter().map(person_from_blob).collect()).unwrap_or_default(),
    };
    // Masks go on in the picture the camera is calibrated in.
    let seg = w.segmentation().map(|s| {
        let m = Mask {
            width: s.mask.width,
            height: s.mask.height,
            alpha: Arc::new(s.mask.alpha.clone()),
            counter: s.frame,
        };
        setup.tracking_mask(m)
    });
    let tracker = match (&seg, &blobs) {
        (None, Some(b)) if !b.mask.soft.is_empty() => {
            let m = Mask {
                width: b.mask.width,
                height: b.mask.height,
                alpha: Arc::new(b.mask.soft.clone()),
                counter: b.frame,
            };
            Some(setup.tracking_mask(m))
        }
        _ => None,
    };
    let fused = state.fuse(&fusion::WorkerMasks { seg, tracker }, aware);
    let (mask, fallback) = fused.map_or((None, false), |(m, f)| (Some(m), f));
    // People go on in the picture the camera is calibrated in.
    people = people.into_iter().map(|p| setup.tracking_person(p)).collect();
    CameraPeople {
        key,
        label,
        aspect,
        people,
        mask,
        mask_is_fallback: fallback,
        motion: blobs.as_ref().map_or(0.0, |b| b.motion_amount),
        simulated: false,
        calibration: None,
    }
}

/// The level 0..1 React gets from people (`People count`: three or more is full; `Nearest`:
/// in room mode 4 m from the wall is nothing and touching it is full, else the biggest person
/// in the picture), scaled by the sensitivity like movement.
pub fn people_level(
    frame: &PeopleFrame,
    input: lumencast_core::ReactInput,
    camera: Option<&str>,
    sensitivity: f32,
) -> f32 {
    use lumencast_core::ReactInput;
    let gain = 0.25 + 1.75 * sensitivity.clamp(0.0, 1.0);
    let raw = match input {
        ReactInput::Movement => return 0.0,
        ReactInput::People => frame.count() as f32 / 3.0,
        ReactInput::Nearest => {
            match frame.room.iter().map(|p| p.feet.z).fold(None, |a: Option<f32>, z| Some(a.map_or(z, |a| a.min(z)))) {
                Some(z) => 1.0 - (z / 4.0).clamp(0.0, 1.0),
                None => frame.camera(camera).map_or(0.0, |c| c.people.iter().map(Person2D::height).fold(0.0, f32::max)),
            }
        }
    };
    (raw * gain).clamp(0.0, 1.0)
}

/// Room point of a person's head for lists (`people` command).
pub fn describe(frame: &PeopleFrame) -> String {
    let mut lines = Vec::new();
    for c in &frame.cameras {
        let cal = if c.calibration.is_some() { "calibrated" } else { "not calibrated" };
        let mask = match (&c.mask, c.mask_is_fallback) {
            (None, _) => "no silhouette",
            (Some(_), true) => "tracker silhouette",
            (Some(_), false) => "model silhouette",
        };
        let default = if c.key.is_some() && frame.default_camera == c.key { ", the default camera now" } else { "" };
        lines.push(format!("camera {}: {} people ({cal}, {mask}{default})", c.label, c.people.len()));
        for p in &c.people {
            let k = if p.keypoints.is_some() { "pose" } else { "blob" };
            lines.push(format!("  #{} at ({:.2}, {:.2}) in the picture, {k}", p.id, p.centroid.x, p.centroid.y));
        }
    }
    for p in &frame.room {
        let head = p.head.unwrap_or(p.feet + Vec3::Y * 1.6);
        let primary = if frame.primary_viewer == Some(p.id) { " (primary viewer)" } else { "" };
        let sim = if p.simulated { " SIM" } else { "" };
        lines.push(format!(
            "room #{}{sim}: feet ({:.2}, {:.2}) m, head {:.2} m high, from {}{primary}",
            p.id, p.feet.x, p.feet.z, head.y, p.source
        ));
    }
    if lines.is_empty() {
        "no camera is watching people (add one in the Cameras panel, or 'simulate on')".into()
    } else {
        lines.join("\n")
    }
}
