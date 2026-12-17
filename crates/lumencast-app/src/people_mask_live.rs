//! "Don't light people" in the editor: each frame, for every projector whose people mask (or
//! shadow outline) is on, the camera's newest person mask (from the people pipeline: the fused
//! segmentation, projection-aware and tracker masks) goes through the core's `MaskProcessor` and
//! is handed to the renderer with the camera ← projector homography; the shadow outline
//! (`shadow_outline_live`) draws from the same processing. The jobs are handed to the mask
//! thread (`mask_worker`) from `feed_engine` and the results picked up just before the outputs
//! are drawn, so it keeps updating whenever the outputs are drawn (the editor in front, or
//! behind with an output window visible) without holding up the editor's frame.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use glam::{DMat3, DVec2};
use lumencast_core::people::{CameraPeople, PeopleFrame};
use lumencast_core::people_mask::{cells_per_projector_px, mapping, CameraToProjector, PeopleMask, REFERENCE_LINES};
use lumencast_core::people_mask_fx::{MaskFrame, MaskParams, MaskProcessor};
use lumencast_core::space::{placement_pinhole, ProjectorCalibration};
use lumencast_core::{Homography, Project};
use lumencast_render::people_mask::{PeopleMaskInput, PeopleMasks};
use lumencast_render::shadow_outline::ShadowOutlines;

use crate::mask_worker::{MaskBatch, MaskJob, MaskWorker, WAIT};
use crate::shadow_outline_live::{LiveOutline, OutlineFrame};

/// One projector's mask at work.
pub struct LiveMask {
    /// The newest processed mask (from the mask thread).
    pub frame: MaskFrame,
    /// Its grid, once the first mask arrived.
    grid: Option<(u32, u32)>,
    /// How the camera maps onto the projector now (`None`: not aligned).
    pub mapping: Option<CameraToProjector>,
    /// The camera picture the mask comes from (its frame key), and its label.
    pub camera: Option<Option<String>>,
    pub camera_label: String,
    /// New masks over the last second, in frame time.
    pub(crate) rate: MaskRate,
    last_counter: Option<u64>,
    /// CPU time of the last processing step, milliseconds.
    pub cost_ms: f32,
    /// The camera's models, as the Cameras panel says it (`silhouette 9 ms`).
    pub models: String,
    /// "Don't light people" is on (the processing may run for the outline alone).
    pub mask_on: bool,
    /// The shadow outline, while it is on.
    pub outline: Option<LiveOutline>,
    /// What the layers were last drawn with: kept so that when the camera (or its mapping)
    /// disappears the held, then fading mask is still drawn where it was.
    last_step: Option<Step>,
    /// Frame time the camera (or its mapping) went, while the last step is still drawn.
    lost_at: Option<f64>,
    /// What reached the renderer in the newest frame.
    pub drawn: Drawn,
    /// The strength the mask was drawn with (safety envelope times Black / Dim).
    pub drawn_strength: f32,
    /// Frame time of the newest frame.
    pub(crate) now: f64,
    /// Frame time the mask thread was last too late (the last masks were used).
    pub(crate) late_at: Option<f64>,
}

/// What a projector's people layers drew in the newest frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drawn {
    /// Nothing reached the renderer.
    #[default]
    Nothing,
    /// Drawn from the camera's current mapping.
    Live,
    /// The camera (or its mapping) is gone: drawn where it last was, holding then fading.
    Held,
}

/// New masks per second, counted over the last second of frame time.
#[derive(Default)]
pub(crate) struct MaskRate {
    times: std::collections::VecDeque<f64>,
    since: Option<f64>,
}

impl MaskRate {
    pub(crate) fn note(&mut self, now: f64) {
        self.since.get_or_insert(now);
        while self.times.front().is_some_and(|t| now - *t >= 1.0) {
            self.times.pop_front();
        }
    }

    pub(crate) fn tick(&mut self, now: f64) {
        self.note(now);
        self.times.push_back(now);
    }

    pub fn rate(&self, now: f64) -> f32 {
        let n = self.times.iter().filter(|t| now - **t < 1.0).count();
        let span = self.since.map_or(1.0, |s| (now - s).clamp(0.25, 1.0));
        n as f32 / span as f32
    }
}

impl LiveMask {
    pub(crate) fn new() -> Self {
        Self {
            frame: MaskFrame::default(),
            grid: None,
            mapping: None,
            camera: None,
            camera_label: String::new(),
            rate: MaskRate::default(),
            last_counter: None,
            cost_ms: 0.0,
            models: String::new(),
            mask_on: false,
            outline: None,
            last_step: None,
            lost_at: None,
            drawn: Drawn::Nothing,
            drawn_strength: 0.0,
            now: 0.0,
            late_at: None,
        }
    }

    /// This frame's step: the fresh one (remembered), or without one (no camera or mapping)
    /// the last one, so the held and fading mask stays where it was.
    fn retain_step(&mut self, fresh: Option<Step>, now: f64) -> Option<Step> {
        match fresh {
            Some(step) => {
                self.last_step = Some(step.clone());
                self.lost_at = None;
                Some(step)
            }
            None => {
                let step = self.last_step.clone()?;
                self.lost_at.get_or_insert(now);
                Some(step)
            }
        }
    }

    /// After the mask thread's result: whether this frame's (possibly held) step is drawn. A
    /// held step is dropped once its mask has faded out.
    fn keep_drawing(&mut self) -> bool {
        if self.frame.mask.width == 0 {
            self.drawn = Drawn::Nothing;
            return false;
        }
        if self.lost_at.is_none() {
            self.drawn = Drawn::Live;
            return true;
        }
        if self.frame.envelope > 0.0 {
            self.drawn = Drawn::Held;
            return true;
        }
        self.last_step = None;
        self.lost_at = None;
        self.drawn = Drawn::Nothing;
        false
    }
}

/// What the renderer draws over the outputs this frame.
#[derive(Default)]
pub struct PeopleLayers {
    pub masks: PeopleMasks,
    pub outlines: ShadowOutlines,
}

/// Every projector's people mask.
#[derive(Default)]
pub struct PeopleMaskRuntime {
    pub masks: HashMap<u32, LiveMask>,
    /// Tint the masks over the editor's raster and the Cameras panel.
    pub preview: bool,
    /// Projectors whose camera is being aligned: their mask stays off meanwhile.
    pub paused: Vec<u32>,
    /// "Show mask" textures by projector, with the mask counter they show.
    textures: HashMap<u32, (eframe::egui::TextureHandle, u64)>,
    worker: MaskWorker,
    /// The jobs handed to the mask thread this frame: their number, the time, and what each
    /// projector's layers are drawn with.
    pending: Option<(u64, f64, HashMap<u32, Step>)>,
}

/// The tint "Show mask" uses (never projected).
pub const PREVIEW_TINT: [u8; 3] = [255, 64, 160];

/// A mask as a tinted, translucent picture.
pub fn tinted(mask: &lumencast_core::people::Mask) -> eframe::egui::ColorImage {
    let [r, g, b] = PREVIEW_TINT;
    let pixels = mask
        .alpha
        .iter()
        .map(|a| eframe::egui::Color32::from_rgba_unmultiplied(r, g, b, (u32::from(*a) * 150 / 255) as u8))
        .collect();
    eframe::egui::ColorImage::new([mask.width as usize, mask.height as usize], pixels)
}

/// Paints a camera-space texture over `rect` (a projector image) warped by `to_camera`
/// (projector image → camera picture), as a fine mesh.
pub fn paint_warped(
    painter: &eframe::egui::Painter,
    rect: eframe::egui::Rect,
    tex: eframe::egui::TextureId,
    to_camera: &DMat3,
) {
    use eframe::egui::{epaint::Vertex, Color32, Mesh, Pos2};
    const N: u32 = 24;
    let mut mesh = Mesh::with_texture(tex);
    for j in 0..=N {
        for i in 0..=N {
            let p = DVec2::new(f64::from(i) / f64::from(N), f64::from(j) / f64::from(N));
            let uv = lumencast_core::people_mask::apply(to_camera, p).unwrap_or(DVec2::splat(-1.0));
            let pos = Pos2::new(rect.left() + p.x as f32 * rect.width(), rect.top() + p.y as f32 * rect.height());
            // Outside the camera picture the texture's clamped edge would smear: use no tint.
            let inside = (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y);
            let color = if inside { Color32::WHITE } else { Color32::TRANSPARENT };
            mesh.vertices.push(Vertex { pos, uv: Pos2::new(uv.x as f32, uv.y as f32), color });
        }
    }
    for j in 0..N {
        for i in 0..N {
            let a = j * (N + 1) + i;
            mesh.add_triangle(a, a + 1, a + N + 2);
            mesh.add_triangle(a, a + N + 2, a + N + 1);
        }
    }
    painter.add(mesh);
}

/// Where the people stand, metres out from the wall (for a mapping from calibrations).
fn people_depth(frame: &PeopleFrame) -> Option<f32> {
    let z: Vec<f32> = frame.room.iter().map(|p| p.feet.z).filter(|z| z.is_finite()).collect();
    // In 5 cm steps, so the mapping (and what is derived from it) only changes when they move.
    (!z.is_empty()).then(|| (z.iter().sum::<f32>() / z.len() as f32 / 0.05).round() * 0.05)
}

/// The camera → projector mapping for `cam` on projector `id`. A virtual camera in the
/// practice room may use the projector's placement when it has no calibration: in the
/// simulation the placement is exactly where the projector is.
pub fn mapping_for(project: &Project, frame: &PeopleFrame, id: u32, cam: &CameraPeople) -> Option<CameraToProjector> {
    let depth = people_depth(frame);
    let key = cam.key.as_deref();
    if let Some(m) = mapping(&project.space, id, key, cam.calibration.as_ref(), depth) {
        return Some(m);
    }
    if !cam.simulated || project.space.projector(id).is_some_and(|p| p.pose.is_some()) {
        return None;
    }
    let p = project.projector(id)?;
    let (intrinsics, pose) = placement_pinhole(&p.placement, p.width, p.height);
    let placed = ProjectorCalibration { projector: id, intrinsics, pose: Some(pose), error_px: None, dots: Vec::new() };
    lumencast_core::people_mask::calibrated_mapping(&placed, cam.calibration.as_ref()?, depth.unwrap_or(0.0))
}

/// One frame's mask processing, for the layers drawn from it.
#[derive(Clone, Debug, PartialEq)]
struct Step {
    params: MaskParams,
    /// Grid cells per projector pixel at 1080 lines.
    cells_per_px: f32,
    /// Projector image → camera picture.
    to_camera: DMat3,
}

fn matrix_key(m: &DMat3) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for v in m.to_cols_array() {
        ((v * 1e6).round() as i64).hash(&mut h);
    }
    h.finish()
}

impl PeopleMaskRuntime {
    /// Early in a frame: hands every projector whose mask or outline is on to the mask thread.
    pub fn submit(&mut self, project: &Project, frame: &PeopleFrame, now: f64) {
        let watched: Vec<u32> =
            project.projectors.iter().map(|p| p.id).filter(|id| project.people.watches_shadows(*id)).collect();
        self.masks.retain(|id, _| watched.contains(id));
        let mut jobs = Vec::new();
        let mut steps = HashMap::new();
        for id in watched {
            let settings = project.people.mask(id).cloned().unwrap_or_else(|| PeopleMask::new(id));
            let live = self.masks.entry(id).or_insert_with(LiveMask::new);
            live.mask_on = settings.enabled;
            if project.people.outline(id).is_none_or(|o| !o.enabled) {
                live.outline = None;
            }
            let Some((job, fresh)) = self.job(project, frame, id, &settings, now) else { continue };
            jobs.push(job);
            let Some(live) = self.masks.get_mut(&id) else { continue };
            live.now = now;
            if let Some(step) = live.retain_step(fresh, now) {
                steps.insert(id, step);
            } else {
                live.drawn = Drawn::Nothing;
                live.drawn_strength = 0.0;
            }
        }
        let n = self.worker.submit(MaskBatch { now, jobs });
        self.pending = Some((n, now, steps));
    }

    /// Just before the outputs are drawn: picks up the mask thread's results and returns what
    /// the renderer draws (`None` when nothing was handed over since the last call).
    pub fn collect(&mut self, project: &Project) -> Option<PeopleLayers> {
        let (n, now, steps) = self.pending.take()?;
        match self.worker.wait(n, WAIT) {
            Some(results) => {
                for (id, r) in results {
                    let Some(live) = self.masks.get_mut(&id) else { continue };
                    live.frame = r.frame;
                    live.grid = r.grid;
                    if let Some(ms) = r.cost_ms {
                        live.cost_ms = ms;
                    }
                }
            }
            None => {
                log::warn!("the people masks took longer than {} ms; using the last ones", WAIT.as_millis());
                for id in steps.keys() {
                    if let Some(live) = self.masks.get_mut(id) {
                        live.late_at = Some(now);
                    }
                }
            }
        }
        Some(self.layers(project, now, &steps))
    }

    /// What the renderer draws from the newest masks.
    fn layers(&mut self, project: &Project, now: f64, steps: &HashMap<u32, Step>) -> PeopleLayers {
        let mut out = PeopleLayers::default();
        for (id, step) in steps {
            let settings = project.people.mask(*id).cloned().unwrap_or_else(|| PeopleMask::new(*id));
            let outline = project.people.outline(*id).filter(|o| o.enabled);
            let Some(live) = self.masks.get_mut(id) else { continue };
            live.drawn_strength = 0.0;
            if !live.keep_drawing() {
                continue;
            }
            let f = &live.frame;
            if let Some(o) = outline {
                let of = OutlineFrame {
                    now,
                    frame: f,
                    params: step.params,
                    cells_per_px: step.cells_per_px,
                    to_camera: &step.to_camera,
                };
                if let Some(input) = live.outline.get_or_insert_with(LiveOutline::default).update(o, &of) {
                    out.outlines.insert(*id, input);
                }
            }
            if settings.enabled {
                let h = Homography(step.to_camera).oriented_at(DVec2::splat(0.5));
                let strength = f.envelope * settings.strength();
                live.drawn_strength = strength;
                out.masks.insert(*id, PeopleMaskInput { mask: f.mask.clone(), cam_from_proj: h.to_gpu(), strength });
            }
        }
        out
    }

    /// Projector `id`'s job for the mask thread, and what its layers are drawn with (`None`
    /// without a camera or a mapping: the job then only lets the mask fade).
    fn job(
        &mut self,
        project: &Project,
        frame: &PeopleFrame,
        id: u32,
        settings: &PeopleMask,
        now: f64,
    ) -> Option<(MaskJob, Option<Step>)> {
        let p = project.projector(id)?;
        let live = self.masks.get_mut(&id)?;
        let cam = frame.camera(settings.camera.as_deref());
        live.camera = cam.map(|c| c.key.clone());
        live.camera_label = cam.map_or_else(
            || crate::cameras_panel::camera_label(&settings.camera),
            |c| if c.simulated { crate::cameras_panel::camera_label(&c.key) } else { c.label.clone() },
        );
        live.mapping = cam.and_then(|c| mapping_for(project, frame, id, c));
        let zero = MaskParams { grow_cells: 0.0, feather_cells: 0.0 };
        let idle = MaskJob { projector: id, mask: None, params: zero, mapping: None };
        let (Some(cam), Some(map)) = (cam, live.mapping.as_ref()) else { return Some((idle, None)) };
        let Some(to_camera) = map.inverse() else { return Some((idle, None)) };
        let mask = cam.mask.as_ref().filter(|_| !self.paused.contains(&id));
        let grid = mask.map(|m| MaskProcessor::grid_for(m.width, m.height)).or(live.grid);
        let (params, cells_per_px) = match grid {
            Some(grid) => {
                let lines = p.height as f32 / REFERENCE_LINES;
                let k = cells_per_projector_px(&to_camera, (p.width, p.height), grid) * lines;
                (MaskParams { grow_cells: settings.grow * k, feather_cells: settings.feather * k }, k)
            }
            None => (zero, 0.0),
        };
        live.rate.note(now);
        if let Some(m) = mask {
            if live.last_counter != Some(m.counter) {
                live.last_counter = Some(m.counter);
                live.rate.tick(now);
            }
        }
        let job = MaskJob {
            projector: id,
            mask: mask.cloned(),
            params,
            mapping: Some((matrix_key(&map.matrix), map.matrix)),
        };
        Some((job, Some(Step { params, cells_per_px, to_camera })))
    }

    /// The "Show mask" texture of projector `id` and its projector → camera map, when the
    /// preview is on and the mask works.
    pub fn preview_texture(
        &mut self,
        ctx: &eframe::egui::Context,
        id: u32,
    ) -> Option<(eframe::egui::TextureId, DMat3)> {
        if !self.preview {
            return None;
        }
        let live = self.masks.get(&id)?;
        let to_camera = live.mapping.as_ref()?.inverse()?;
        let mask = &live.frame.mask;
        if mask.width == 0 {
            return None;
        }
        let entry = self.textures.entry(id);
        let (tex, counter) = entry.or_insert_with(|| {
            (
                ctx.load_texture(format!("people mask {id}"), tinted(mask), eframe::egui::TextureOptions::LINEAR),
                mask.counter,
            )
        });
        if *counter != mask.counter {
            tex.set(tinted(mask), eframe::egui::TextureOptions::LINEAR);
            *counter = mask.counter;
        }
        Some((tex.id(), to_camera))
    }

    /// Health lines for every mask that has a problem.
    pub fn warnings(&self) -> Vec<String> {
        let mut ids: Vec<&u32> = self.masks.keys().collect();
        ids.sort();
        ids.into_iter().filter_map(|id| self.masks[id].warning(*id)).collect()
    }

    /// `; people mask P1 working (…)` for `status`, empty without masks.
    pub fn status_suffix(&self) -> String {
        let mut ids: Vec<&u32> = self.masks.keys().collect();
        ids.sort();
        ids.into_iter().map(|id| format!("; {}", self.masks[id].status(*id))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::people::Mask;

    fn step(k: f64) -> Step {
        Step {
            params: MaskParams { grow_cells: 2.0, feather_cells: 1.0 },
            cells_per_px: 0.5,
            to_camera: DMat3::from_scale(DVec2::splat(k)),
        }
    }

    fn with_mask(live: &mut LiveMask, envelope: f32) {
        live.frame.mask = Mask { width: 4, height: 4, alpha: std::sync::Arc::new(vec![255; 16]), counter: 1 };
        live.frame.envelope = envelope;
    }

    #[test]
    fn without_a_fresh_step_the_last_one_is_drawn_until_the_mask_has_faded() {
        let mut live = LiveMask::new();
        assert_eq!(live.retain_step(None, 0.0), None, "nothing to hold before the first step");
        assert_eq!(live.retain_step(Some(step(1.0)), 0.1), Some(step(1.0)));
        with_mask(&mut live, 1.0);
        assert!(live.keep_drawing());
        assert_eq!(live.drawn, Drawn::Live);
        // The camera disappears: the last step is used, held while the envelope lasts.
        assert_eq!(live.retain_step(None, 0.2), Some(step(1.0)));
        assert!(live.keep_drawing());
        assert_eq!(live.drawn, Drawn::Held);
        assert_eq!(live.lost_at, Some(0.2));
        with_mask(&mut live, 0.3);
        assert_eq!(live.retain_step(None, 1.5), Some(step(1.0)));
        assert!(live.keep_drawing(), "still fading");
        assert_eq!(live.lost_at, Some(0.2), "lost since the first frame without it");
        // Faded out: dropped, and nothing is drawn any more.
        with_mask(&mut live, 0.0);
        assert_eq!(live.retain_step(None, 2.5), Some(step(1.0)));
        assert!(!live.keep_drawing());
        assert_eq!(live.drawn, Drawn::Nothing);
        assert_eq!(live.retain_step(None, 2.6), None);
        // The camera comes back with another mapping: drawn live from it.
        assert_eq!(live.retain_step(Some(step(2.0)), 3.0), Some(step(2.0)));
        assert_eq!(live.lost_at, None);
        with_mask(&mut live, 0.1);
        assert!(live.keep_drawing());
        assert_eq!(live.drawn, Drawn::Live);
    }

    #[test]
    fn nothing_is_drawn_before_the_first_mask() {
        let mut live = LiveMask::new();
        live.retain_step(Some(step(1.0)), 0.0);
        assert!(!live.keep_drawing());
        assert_eq!(live.drawn, Drawn::Nothing);
    }

    #[test]
    fn the_rate_counts_new_masks_over_the_last_second_of_frame_time() {
        let mut r = MaskRate::default();
        assert_eq!(r.rate(0.0), 0.0);
        for k in 0..40 {
            r.tick(f64::from(k) / 20.0);
        }
        assert!((r.rate(39.0 / 20.0) - 20.0).abs() < 1.01, "{}", r.rate(39.0 / 20.0));
        r.note(5.0);
        assert_eq!(r.rate(5.0), 0.0, "none for a while: 0");
    }
}
