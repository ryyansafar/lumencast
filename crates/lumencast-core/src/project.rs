//! The project file: one or more projectors, each with its own output and surfaces, plus the
//! 3D practice room they sit in.

use std::path::Path;

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::scene::{check_placement, QuickPlacement, DEPTH_RANGE, LIGHT_RANGE, PUNCH_RANGE};
use crate::soft_edge::EdgeFade;
use crate::source::{resolve_media, store_media, SourceKind};
use crate::surface::{check_range, Pattern, Role, Shape, Source, Surface};

/// Bumped whenever the on-disk format changes incompatibly.
pub const PROJECT_FORMAT: u32 = 2;
pub const MIN_OUTPUT_SIZE: u32 = 64;
pub const MAX_OUTPUT_SIZE: u32 = 8192;
pub const MAX_PROJECTORS: usize = 16;
/// Most surfaces a project may hold, across all projectors — a generous ceiling that still stops a
/// looping or malicious control client from growing the project without bound.
pub const MAX_SURFACES: usize = 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format: u32,
    pub name: String,
    pub projectors: Vec<Projector>,
    #[serde(default)]
    pub room: RoomConfig,
    /// Cameras watching people, their tracking settings, sensors and the people simulation.
    #[serde(default, skip_serializing_if = "crate::people_setup::PeopleSetup::is_default")]
    pub people: crate::people_setup::PeopleSetup,
    /// People events sent to music software over OSC and MIDI. Older files have none.
    #[serde(default, skip_serializing_if = "crate::people_events::EventsConfig::is_default")]
    pub events: crate::people_events::EventsConfig,
    /// Next projector id (P1, P2, ...). Projectors and surfaces are numbered separately. Older
    /// files without these fields get them from the ids already in use when they are loaded.
    #[serde(default)]
    pub next_projector_id: u32,
    /// Next surface id (S1, S2, ...).
    #[serde(default)]
    pub next_surface_id: u32,
    /// The real room: scan, measured wall size, camera and projector calibrations.
    #[serde(default, skip_serializing_if = "crate::space::Space::is_default")]
    pub space: crate::space::Space,
    /// The cue list (see `cue.rs`). Older files have none.
    #[serde(default, skip_serializing_if = "crate::cue::CueList::is_empty")]
    pub cues: crate::cue::CueList,
}

/// Where a projector's image goes. A display that is not connected falls back to a window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OutputTarget {
    /// A window on this computer that shows exactly what the projector would show.
    #[default]
    Virtual,
    /// A borderless window covering the named display (the real projector).
    Display { name: String },
    /// No window: only shown in the 3D practice room.
    RoomOnly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Projector {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub target: OutputTarget,
    /// Runtime state only: never written to or read from project files, so a show always
    /// starts lit and a saved blackout can never surprise anyone.
    #[serde(skip)]
    pub blackout: bool,
    pub surfaces: Vec<Surface>,
    #[serde(default)]
    pub placement: Placement,
    /// The whole image fades to black towards its border. Older files have none (off); not
    /// written while it is off with the default width.
    #[serde(default, skip_serializing_if = "EdgeFade::is_default")]
    pub edge_fade: EdgeFade,
}

/// Where the projector stands in the 3D practice room and what lens it has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub position: [f32; 3],
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    /// Throw distance divided by image width (from the projector's spec sheet).
    pub throw_ratio: f32,
    /// Vertical lens shift in image heights (0 = centred, 0.5 = bottom edge on the lens axis).
    pub lens_shift_v: f32,
    pub brightness: f32,
    /// Turn of the image around the lens axis, degrees (set by calibration; usually 0).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub roll_deg: f32,
    /// Horizontal lens shift in image widths (positive: the image moves right; set by
    /// calibration, usually 0).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lens_shift_h: f32,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            position: [0.0, 1.4, 2.6],
            yaw_deg: 0.0,
            pitch_deg: -6.0,
            throw_ratio: 1.2,
            lens_shift_v: 0.0,
            brightness: 1.6,
            roll_deg: 0.0,
            lens_shift_h: 0.0,
        }
    }
}

/// The 3D practice room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomConfig {
    pub ambient: f32,
    #[serde(default)]
    pub model_path: Option<String>,
    /// A box standing in the 3D room (an object to map onto). Only projects that have one show
    /// one; older files have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_box: Option<RoomBox>,
}

impl Default for RoomConfig {
    fn default() -> Self {
        Self { ambient: 0.08, model_path: None, room_box: None }
    }
}

/// A box on the floor of the 3D room, in the room view's metres: `x` left / right of the room's
/// middle, `z` the distance of its centre from the back wall; `size` is width, height, depth.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomBox {
    pub x: f32,
    pub z: f32,
    pub size: [f32; 3],
}

/// Box sizes and positions the Room panel and files accept, in metres.
pub const ROOM_BOX_SIZE: (f32, f32) = (0.1, 3.0);
pub const ROOM_BOX_X: (f32, f32) = (-3.5, 3.5);
pub const ROOM_BOX_Z: (f32, f32) = (0.1, 5.5);

impl Default for RoomBox {
    /// A 1 m cube 1.4 m out from the back wall, a little right of the middle.
    fn default() -> Self {
        Self { x: 0.9, z: 1.4, size: [1.0; 3] }
    }
}

impl RoomBox {
    /// The box's corners with the lowest and the highest coordinates, in the 3D room's world
    /// frame (the back wall is at z = -3).
    pub fn world_bounds(&self) -> (glam::Vec3, glam::Vec3) {
        let [w, h, d] = self.size;
        let centre = glam::Vec3::new(self.x, h * 0.5, -3.0 + self.z);
        let half = glam::Vec3::new(w, h, d) * 0.5;
        (centre - half, centre + half)
    }

    pub fn check(&self) -> Result<(), String> {
        check_range("room box left / right (m)", self.x, ROOM_BOX_X.0, ROOM_BOX_X.1)?;
        check_range("room box distance from the wall (m)", self.z, ROOM_BOX_Z.0, ROOM_BOX_Z.1)?;
        for v in self.size {
            check_range("room box size (m)", v, ROOM_BOX_SIZE.0, ROOM_BOX_SIZE.1)?;
        }
        Ok(())
    }
}

impl Default for Project {
    fn default() -> Self {
        let mut p = Self {
            format: PROJECT_FORMAT,
            name: "Untitled".into(),
            projectors: Vec::new(),
            room: RoomConfig::default(),
            people: Default::default(),
            events: Default::default(),
            next_projector_id: 1,
            next_surface_id: 1,
            space: Default::default(),
            cues: Default::default(),
        };
        let pid = p.add_projector();
        p.add_quad(pid, "", Shape::default_quad_corners()).expect("projector exists");
        p
    }
}

impl Project {
    /// Raises the id counters above every id in use (older files have no counters at all).
    fn fix_counters(&mut self) {
        let max_projector = self.projectors.iter().map(|p| p.id).max().unwrap_or(0);
        let max_surface = self.surfaces().map(|s| s.id).max().unwrap_or(0);
        self.next_projector_id = self.next_projector_id.max(max_projector + 1);
        self.next_surface_id = self.next_surface_id.max(max_surface + 1);
    }

    fn take_projector_id(&mut self) -> u32 {
        self.fix_counters();
        self.next_projector_id += 1;
        self.next_projector_id - 1
    }

    fn take_surface_id(&mut self) -> u32 {
        self.fix_counters();
        self.next_surface_id += 1;
        self.next_surface_id - 1
    }

    /// Copies the runtime blackout state of projectors that exist in `other` (matched by id), so
    /// undo, redo and reloading a file never switch a blacked-out projector back on.
    pub fn keep_blackout_from(&mut self, other: &Project) {
        for p in &mut self.projectors {
            p.blackout = other.projector(p.id).is_some_and(|o| o.blackout);
        }
    }

    /// Takes every projector's people mask and shadow outline on/off switches from `other` (they
    /// may be switched during the locked show; nothing else may change there).
    pub fn keep_people_mask_switches_from(&mut self, other: &Project) {
        for m in &other.people.masks {
            if self.people.mask(m.projector).is_none_or(|mine| mine.enabled != m.enabled) {
                self.people.mask_mut(m.projector).enabled = m.enabled;
            }
        }
        for o in &other.people.outlines {
            if self.people.outline(o.projector).is_none_or(|mine| mine.enabled != o.enabled) {
                self.people.outline_mut(o.projector).enabled = o.enabled;
            }
        }
    }

    /// True if both would be written to a project file the same way (runtime state such as
    /// Blackout aside).
    pub fn same_file(&self, other: &Project) -> bool {
        let mut a = self.clone();
        a.keep_blackout_from(other);
        a == *other
    }

    /// One warning per projector whose target display is not in `connected` (the names from
    /// the host's display list). The core never looks at the OS itself.
    pub fn display_warnings(&self, connected: &[String]) -> Vec<String> {
        self.projectors.iter().filter_map(|p| p.display_warning(connected)).collect()
    }

    /// Adds a projector. New projectors are placed side by side so their beams don't overlap.
    pub fn add_projector(&mut self) -> u32 {
        let id = self.take_projector_id();
        let n = self.projectors.len();
        let mut placement = Placement::default();
        placement.position[0] = n as f32 * 2.2 - (n.min(1) as f32) * 1.1;
        self.projectors.push(Projector {
            id,
            name: format!("Projector {}", n + 1),
            width: 1920,
            height: 1080,
            target: OutputTarget::Virtual,
            blackout: false,
            surfaces: Vec::new(),
            placement,
            edge_fade: EdgeFade::default(),
        });
        id
    }

    pub fn remove_projector(&mut self, id: u32) -> Result<(), CoreError> {
        if self.projectors.len() <= 1 {
            return Err(CoreError::Invalid("a project needs at least one projector".into()));
        }
        let before = self.projectors.len();
        self.projectors.retain(|p| p.id != id);
        if before == self.projectors.len() {
            return Err(CoreError::NoProjector(id));
        }
        // Drop everything keyed to the removed projector so nothing lingers as an orphan: the
        // people-mask / shadow-outline / drawing-camera settings (which keep a camera alive and
        // make later `people-mask <id>` / `shadow-outline <id>` calls fail with NoProjector), the
        // `At P<id>` simulation camera (which otherwise stays the default sim camera), and its
        // calibration and touch alignments (which keep showing in `list`). Ids are never reused.
        self.people.masks.retain(|m| m.projector != id);
        self.people.outlines.retain(|o| o.projector != id);
        self.people.drawing.retain(|d| d.projector != id);
        let sim_cam = format!("At P{id}");
        self.people.sim.cameras.retain(|c| c.name != sim_cam);
        self.space.projectors.retain(|p| p.projector != id);
        self.space.alignments.retain(|a| a.projector != id);
        Ok(())
    }

    pub fn projector(&self, id: u32) -> Option<&Projector> {
        self.projectors.iter().find(|p| p.id == id)
    }

    pub fn projector_mut(&mut self, id: u32) -> Option<&mut Projector> {
        self.projectors.iter_mut().find(|p| p.id == id)
    }

    pub fn add_quad(&mut self, projector: u32, name: &str, corners: [Vec2; 4]) -> Result<u32, CoreError> {
        self.add_surface(projector, name, Shape::Quad { corners })
    }

    pub fn add_polygon(&mut self, projector: u32, name: &str, points: Vec<Vec2>) -> Result<u32, CoreError> {
        if points.len() < 3 {
            return Err(CoreError::Invalid("a drawn shape needs at least 3 points".into()));
        }
        self.add_surface(projector, name, Shape::Polygon { points })
    }

    /// Adds a surface; an empty `name` becomes "Surface <id>".
    fn add_surface(&mut self, projector: u32, name: &str, shape: Shape) -> Result<u32, CoreError> {
        if self.projector(projector).is_none() {
            return Err(CoreError::NoProjector(projector));
        }
        if self.surface_count() >= MAX_SURFACES {
            return Err(CoreError::Invalid(format!("a project already has the most surfaces ({MAX_SURFACES})")));
        }
        let id = self.take_surface_id();
        let name = if name.trim().is_empty() { format!("Surface {id}") } else { name.to_string() };
        let count = self.surface_count();
        let pattern = if count == 0 { Pattern::TestCard } else { Pattern::ALL[2 + count % (Pattern::ALL.len() - 2)] };
        let source = Source { pattern, ..Source::default() };
        let (role, world) = (Role::Content, QuickPlacement::default());
        let surface = Surface {
            id,
            name,
            enabled: true,
            opacity: 1.0,
            shape,
            source,
            react: None,
            locked: false,
            role,
            world,
            mask_edge: Default::default(),
            soft_edges: Default::default(),
        };
        self.projector_mut(projector).expect("checked above").surfaces.push(surface);
        Ok(id)
    }

    pub fn surface_count(&self) -> usize {
        self.projectors.iter().map(|p| p.surfaces.len()).sum()
    }

    pub fn surfaces(&self) -> impl Iterator<Item = &Surface> {
        self.projectors.iter().flat_map(|p| p.surfaces.iter())
    }

    pub fn surface(&self, id: u32) -> Option<&Surface> {
        self.surfaces().find(|s| s.id == id)
    }

    pub fn surface_mut(&mut self, id: u32) -> Option<&mut Surface> {
        self.projectors.iter_mut().flat_map(|p| p.surfaces.iter_mut()).find(|s| s.id == id)
    }

    /// The projector a surface belongs to.
    pub fn owner_of(&self, surface: u32) -> Option<u32> {
        self.projectors.iter().find(|p| p.surfaces.iter().any(|s| s.id == surface)).map(|p| p.id)
    }

    pub fn remove_surface(&mut self, id: u32) -> bool {
        self.projectors.iter_mut().any(|p| {
            let before = p.surfaces.len();
            p.surfaces.retain(|s| s.id != id);
            before != p.surfaces.len()
        })
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if self.format != PROJECT_FORMAT {
            return Err(CoreError::Invalid(format!(
                "project format {} is not supported (expected {PROJECT_FORMAT})",
                self.format
            )));
        }
        if self.projectors.is_empty() || self.projectors.len() > MAX_PROJECTORS {
            return Err(CoreError::Invalid(format!("a project needs 1 to {MAX_PROJECTORS} projectors")));
        }
        let size_ok = |v: u32| (MIN_OUTPUT_SIZE..=MAX_OUTPUT_SIZE).contains(&v);
        for p in &self.projectors {
            if !size_ok(p.width) || !size_ok(p.height) {
                return Err(CoreError::Invalid(format!(
                    "{}: output size {}x{} must be between {MIN_OUTPUT_SIZE} and {MAX_OUTPUT_SIZE}",
                    p.name, p.width, p.height
                )));
            }
            if p.placement.throw_ratio <= 0.0 || !p.placement.throw_ratio.is_finite() {
                return Err(CoreError::Invalid(format!(
                    "{}: throw ratio must be greater than 0, got {}",
                    p.name, p.placement.throw_ratio
                )));
            }
            let pl = &p.placement;
            let angles = [pl.yaw_deg, pl.pitch_deg, pl.roll_deg, pl.lens_shift_v, pl.lens_shift_h, pl.brightness];
            if !pl.position.iter().chain(&angles).all(|v| v.is_finite()) {
                return Err(CoreError::Invalid(format!("{}: its placement in the room is not a number", p.name)));
            }
            p.edge_fade.check().map_err(|e| CoreError::Invalid(format!("{}: {e}", p.name)))?;
            for s in &p.surfaces {
                if !s.shape.is_valid() {
                    return Err(CoreError::Invalid(format!("surface {} has an invalid shape", s.id)));
                }
                if !(0.0..=1.0).contains(&s.opacity) {
                    return Err(CoreError::Invalid(format!("surface {} opacity must be 0..1", s.id)));
                }
                if let SourceKind::Image { path } = &s.source.kind {
                    if path.trim().is_empty() {
                        return Err(CoreError::Invalid(format!("surface {} has an empty image path", s.id)));
                    }
                }
                if let Some(r) = &s.react {
                    let check = |what: &str, v: f32| check_range(&format!("surface {} {what}", s.id), v, 0.0, 1.0);
                    check("sensitivity", r.sensitivity).and(check("rest level", r.rest)).map_err(CoreError::Invalid)?;
                }
                if let SourceKind::Scene { depth, punch, light, .. } = &s.source.kind {
                    let check = |what: &str, v: f32, (lo, hi): (f32, f32)| {
                        check_range(&format!("surface {} scene {what}", s.id), v, lo, hi)
                    };
                    check("depth", *depth, DEPTH_RANGE)
                        .and(check("punch", *punch, PUNCH_RANGE))
                        .and(check("light", *light, LIGHT_RANGE))
                        .map_err(CoreError::Invalid)?;
                }
                check_placement(&format!("surface {}", s.id), &s.world).map_err(CoreError::Invalid)?;
                s.mask_edge.check(&format!("surface {}", s.id)).map_err(CoreError::Invalid)?;
                s.soft_edges.check().map_err(|e| CoreError::Invalid(format!("surface {}: {e}", s.id)))?;
                s.source.kind.check(&format!("surface {}", s.id)).map_err(CoreError::Invalid)?;
            }
        }
        if let Some(b) = &self.room.room_box {
            b.check().map_err(CoreError::Invalid)?;
        }
        self.people.check().map_err(CoreError::Invalid)?;
        let projector_ids: Vec<u32> = self.projectors.iter().map(|p| p.id).collect();
        self.events.check(&projector_ids).map_err(CoreError::Invalid)?;
        self.cues.validate().map_err(CoreError::Invalid)
    }

    /// Every camera the camera hub must run for this project, without duplicates: the ones the
    /// surfaces show or watch (React, people effects) and the ones tracking was turned on for.
    /// `None` is "the first camera found". Movie files and virtual cameras are not hub cameras.
    pub fn cameras_in_use(&self) -> Vec<Option<String>> {
        let mut out: Vec<Option<String>> = Vec::new();
        let tracked = self.people.cameras.iter().filter(|c| c.tracking).map(|c| c.camera.as_deref());
        let people = &self.people;
        let masks = people
            .masks
            .iter()
            .map(|m| (m.projector, m.camera.as_deref()))
            .chain(people.outlines.iter().filter(|o| people.mask(o.projector).is_none()).map(|o| (o.projector, None)))
            .filter(|(id, _)| people.watches_shadows(*id))
            .map(|(_, cam)| cam);
        for cam in self.surfaces().filter_map(Surface::camera).chain(tracked).chain(masks) {
            if !crate::people_setup::is_hub_camera(cam) {
                continue;
            }
            let cam = cam.map(str::to_string);
            if !out.contains(&cam) {
                out.push(cam);
            }
        }
        out
    }

    /// One warning per folded or collapsed surface outline (`validate` prints them; `--strict`
    /// fails on them).
    pub fn shape_warnings(&self) -> Vec<String> {
        self.surfaces()
            .filter_map(|s| s.shape.problem().map(|problem| format!("S{} '{}': {}", s.id, s.name, problem.describe())))
            .collect()
    }

    /// One warning per image file that cannot be found (masks never show theirs). `base` is the
    /// project file's folder.
    pub fn media_warnings(&self, base: Option<&Path>) -> Vec<String> {
        self.surfaces()
            .filter(|s| !s.is_mask())
            .flat_map(|s| s.source.media_paths().into_iter().map(move |p| (s, p)))
            .filter(|(_, path)| !resolve_media(base, path).is_file())
            .map(|(s, path)| match &s.source.kind {
                SourceKind::Image { .. } => {
                    format!("S{}: image '{path}' can't be found; the surface shows the test card", s.id)
                }
                SourceKind::Video { .. } => {
                    format!("S{}: video '{path}' can't be found; the surface shows the test card", s.id)
                }
                _ => format!("S{}: backdrop '{path}' can't be found; the pattern shows instead", s.id),
            })
            .collect()
    }

    /// Re-expresses image paths for a project that moves from folder `from` to `to` (Save as…),
    /// so relative paths keep pointing at the same files.
    pub fn rebase_media(&mut self, from: Option<&Path>, to: &Path) {
        for p in &mut self.projectors {
            for s in &mut p.surfaces {
                for path in s.source.media_paths_mut() {
                    let file = resolve_media(from, path);
                    let file = if file.is_relative() {
                        std::env::current_dir().map(|d| d.join(&file)).unwrap_or(file)
                    } else {
                        file
                    };
                    *path = store_media(Some(to), &file);
                }
            }
        }
    }

    pub fn to_ron(&self) -> Result<String, CoreError> {
        let cfg = ron::ser::PrettyConfig::new().depth_limit(7);
        ron::ser::to_string_pretty(self, cfg).map_err(|e| CoreError::Format(e.to_string()))
    }

    pub fn from_ron(text: &str) -> Result<Self, CoreError> {
        let mut p: Project = ron::from_str(text).map_err(|e| CoreError::Format(e.to_string()))?;
        p.prune_orphans();
        p.validate()?;
        p.fix_counters();
        Ok(p)
    }

    /// Drops people/space settings that name a projector no longer in the project. `remove_projector`
    /// keeps a live edit tidy; this heals a file saved before that pruning (or hand-edited), so an
    /// orphan mask/outline/drawing/alignment can never load, show in `list`, or keep a camera open
    /// for a projector that is gone.
    fn prune_orphans(&mut self) {
        let ids: std::collections::HashSet<u32> = self.projectors.iter().map(|p| p.id).collect();
        self.people.masks.retain(|m| ids.contains(&m.projector));
        self.people.outlines.retain(|o| ids.contains(&o.projector));
        self.people.drawing.retain(|d| ids.contains(&d.projector));
        self.space.projectors.retain(|p| ids.contains(&p.projector));
        self.space.alignments.retain(|a| ids.contains(&a.projector));
        self.people.sim.cameras.retain(|c| {
            // Keep every camera but an `At P<id>` one whose projector is gone.
            c.name.strip_prefix("At P").and_then(|s| s.parse::<u32>().ok()).is_none_or(|id| ids.contains(&id))
        });
    }

    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        self.validate()?;
        let text = self.to_ron()?;
        // Write to a temp file first so a crash never leaves a half-written project.
        let tmp = path.with_extension("ron.tmp");
        let io = |e: std::io::Error| CoreError::Io(path.display().to_string(), e.to_string());
        std::fs::write(&tmp, text).map_err(io)?;
        std::fs::rename(&tmp, path).map_err(io)
    }

    pub fn load(path: &Path) -> Result<Self, CoreError> {
        let text =
            std::fs::read_to_string(path).map_err(|e| CoreError::Io(path.display().to_string(), e.to_string()))?;
        Self::from_ron(&text)
    }
}

impl Projector {
    /// Short label used in replies and the editor, e.g. `P2 'Projector 2'`.
    pub fn label(&self) -> String {
        format!("P{} '{}'", self.id, self.name)
    }

    /// The warning for a display target that is not connected right now, if any.
    pub fn display_warning(&self, connected: &[String]) -> Option<String> {
        match &self.target {
            OutputTarget::Display { name } if !connected.iter().any(|c| c == name) => Some(format!(
                "display '{name}' is not connected right now; P{} will show in a virtual window until it is plugged in",
                self.id
            )),
            _ => None,
        }
    }

    pub fn aspect(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }

    /// Topmost surface under `p`: masks draw over every content surface, and within each group
    /// later surfaces draw on top.
    pub fn hit_test(&self, p: Vec2) -> Option<u32> {
        self.draw_order().rev().find(|s| s.shape.contains(p)).map(|s| s.id)
    }

    /// Topmost content surface (not a mask) under `p`.
    pub fn hit_test_content(&self, p: Vec2) -> Option<u32> {
        self.surfaces.iter().rev().find(|s| !s.is_mask() && s.shape.contains(p)).map(|s| s.id)
    }

    /// The surfaces in the order they are drawn: content in list order, then the masks.
    pub fn draw_order(&self) -> impl DoubleEndedIterator<Item = &Surface> {
        let content = self.surfaces.iter().filter(|s| !s.is_mask());
        content.chain(self.surfaces.iter().filter(|s| s.is_mask()))
    }
}
