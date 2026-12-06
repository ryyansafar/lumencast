//! Scan & calibration in the editor (design/INTERACTIVE_SPACE.md): importing and aligning a
//! venue scan, the projector and camera calibration wizards, drawing surfaces on the scan, the
//! live check, and the targets they project. The maths lives in `lumencast_core::{calib, align,
//! space}`; this is the UI around it. Every change to the project goes through an undo step.

use glam::{Vec2, Vec3};
use lumencast_core::space::{self as sp, room_from_world, ScanAlign, ScanRef, Space, SurfaceAnchor};
use lumencast_render::guides::{Guide, Rgba};

use crate::actions::Action;
use crate::app::App;
use crate::calib_wizard::ProjectorWizard;
use crate::camera_wizard::CameraWizard;
use crate::room::RoomPick;
use crate::state::View;

/// The calibration tool that is open (at most one).
pub enum SpaceTool {
    Align(AlignWizard),
    Projector(ProjectorWizard),
    Camera(Box<CameraWizard>),
    Draw(DrawOnScan),
    /// Align a camera's picture to a projector's image (people mask, aligned effects).
    CameraAlign(Box<crate::camera_align::CameraAlign>),
}

#[derive(Default)]
pub struct SpaceTools {
    pub tool: Option<SpaceTool>,
    /// A room point the projectors mark for the live check: from a click on your feet in the
    /// camera picture, or from the people pipeline (`App::set_check_marker`).
    pub check_marker: Option<Vec3>,
    /// A scan was just imported: put it on the floor in front of the wall once it has loaded.
    pub place_new_scan: bool,
    /// Camera names for the Cameras list, and when they were read.
    pub camera_names: Vec<String>,
    pub names_read_at: Option<f64>,
    /// Space / Capture was pressed in the projector wizard's tap mode.
    pub capture_requested: bool,
}

impl SpaceTools {
    /// True if the room view's clicks should go to the open tool.
    pub fn wants_room_pick(&self) -> bool {
        match &self.tool {
            Some(SpaceTool::Align(w)) => w.step() != AlignStep::Done,
            Some(SpaceTool::Projector(w)) => w.started,
            Some(SpaceTool::Draw(_)) => true,
            Some(SpaceTool::CameraAlign(_)) => false,
            Some(SpaceTool::Camera(w)) => w.wants_room_point(),
            None => false,
        }
    }
}

/// The steps of aligning a scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignStep {
    Floor,
    Wall,
    Top,
    Done,
}

/// Align the scan: three clicks on the floor, two along the bottom of the main wall, and
/// optionally its top-left and top-right corners for its size.
#[derive(Clone, Debug, Default)]
pub struct AlignWizard {
    /// Clicks in the scan's own units.
    pub floor: Vec<Vec3>,
    pub wall: Vec<Vec3>,
    /// Room metres, once the floor and wall are set.
    pub top: Vec<Vec3>,
    pub done: bool,
}

impl AlignWizard {
    pub fn step(&self) -> AlignStep {
        if self.floor.len() < 3 {
            AlignStep::Floor
        } else if self.wall.len() < 2 {
            AlignStep::Wall
        } else if self.top.len() < 2 && !self.done {
            AlignStep::Top
        } else {
            AlignStep::Done
        }
    }

    pub fn instruction(&self) -> String {
        match self.step() {
            AlignStep::Floor => {
                format!("1. Click 3 points on the floor, spread out (not in a line): {} of 3.", self.floor.len())
            }
            AlignStep::Wall => format!(
                "2. Click 2 points along the bottom of the main wall, where it meets the floor: its left \
                 end first if you can (the left end becomes the origin). {} of 2.",
                self.wall.len()
            ),
            AlignStep::Top => format!(
                "3. Optional: click the wall's top-left and top-right corners to measure it ({} of 2), or Skip.",
                self.top.len()
            ),
            AlignStep::Done => "Aligned: the floor is y = 0, x runs along the main wall, z comes out of it.".into(),
        }
    }
}

/// Draw a surface on the scan: click a flat part, then its corners.
#[derive(Clone, Debug, Default)]
pub struct DrawOnScan {
    /// A point on the chosen plane and its normal (world).
    pub plane: Option<(Vec3, Vec3)>,
    /// Corners on that plane (world).
    pub points: Vec<Vec3>,
}

/// The four corners in TL, TR, BR, BL order as they appear on the projector image.
fn quad_order(uv: &[Vec2]) -> [usize; 4] {
    let mut by_y = [0, 1, 2, 3];
    by_y.sort_by(|a, b| uv[*a].y.total_cmp(&uv[*b].y));
    let (mut top, mut bottom) = ([by_y[0], by_y[1]], [by_y[2], by_y[3]]);
    top.sort_by(|a, b| uv[*a].x.total_cmp(&uv[*b].x));
    bottom.sort_by(|a, b| uv[*a].x.total_cmp(&uv[*b].x));
    [top[0], top[1], bottom[1], bottom[0]]
}

pub const BLACK: Rgba = [0, 0, 0, 255];
pub const WHITE: Rgba = [255, 255, 255, 255];
pub const GOLD: Rgba = [255, 196, 40, 255];

/// A projected target: where (0..1 on the projector image), its number, and whether it is the
/// one being measured now.
pub struct Target {
    pub at: Vec2,
    pub label: String,
    pub current: bool,
    pub done: bool,
}

/// High-contrast numbered targets on black: white discs with a dark centre point (easy to click
/// precisely, and their centroid is their centre for a camera), the current one larger with a
/// gold ring.
pub fn target_guides(targets: &[Target], black: bool) -> Vec<Guide> {
    let mut g = Vec::new();
    if black {
        g.push(Guide::Fill {
            points: vec![Vec2::new(-0.01, -0.01), Vec2::new(1.01, -0.01), Vec2::ONE * 1.01, Vec2::new(-0.01, 1.01)],
            color: BLACK,
        });
    }
    for t in targets {
        let r = if t.current { 16.0 } else { 11.0 };
        let fill = if t.done && !t.current { [150, 150, 150, 255] } else { WHITE };
        g.push(Guide::Ring { at: t.at, radius: r * 0.5, width: r, color: fill, halo: true });
        g.push(Guide::Ring { at: t.at, radius: 1.5, width: 3.0, color: BLACK, halo: false });
        if t.current {
            g.push(Guide::Ring { at: t.at, radius: r + 10.0, width: 4.0, color: GOLD, halo: true });
        }
        if !t.label.is_empty() {
            let color = if t.current { GOLD } else { WHITE };
            g.push(Guide::Label { at: t.at, offset: Vec2::new(r + 6.0, -r - 22.0), text: t.label.clone(), color });
        }
    }
    g
}

/// Plays a short sound (macOS system sound; elsewhere nothing).
pub fn chime() {
    #[cfg(target_os = "macos")]
    if let Err(e) = std::process::Command::new("afplay").arg("/System/Library/Sounds/Glass.aiff").spawn() {
        log::debug!("no chime: {e}");
    }
}

impl App {
    /// Runs the scan and calibration actions. Returns true if `action` was one.
    pub(crate) fn space_action(&mut self, action: Action) -> bool {
        match action {
            Action::ImportScan => self.import_scan_dialog(),
            Action::AlignScan => {
                if self.st.project.space.scan.is_none() {
                    self.st.status = "Import a scan first (File > Import Scan…)".into();
                } else {
                    self.st.view = View::Room;
                    self.space.tool = Some(SpaceTool::Align(AlignWizard::default()));
                }
            }
            Action::CalibrateProjector => {
                self.st.view = View::Room;
                self.space.tool = Some(SpaceTool::Projector(ProjectorWizard::new(&self.st.project, self.st.projector)));
            }
            Action::CalibrateCamera | Action::CheckCalibration => {
                let name = self.space_camera_name();
                match name {
                    Some(name) => {
                        let mut w = CameraWizard::new(&self.st.project, &name);
                        w.check = action == Action::CheckCalibration;
                        self.space.tool = Some(SpaceTool::Camera(Box::new(w)));
                    }
                    None => {
                        self.st.status = "No camera found. Plug one in (or allow camera access) and try again.".into()
                    }
                }
            }
            Action::DrawOnScan => {
                self.st.view = View::Room;
                self.space.tool = Some(SpaceTool::Draw(DrawOnScan::default()));
            }
            Action::CaptureTap => self.capture_tap(),
            Action::AlignCameraToProjector => {
                let pid = self.st.projector;
                let camera = self.st.project.people.mask(pid).and_then(|m| m.camera.clone());
                if let Err(e) = self.start_camera_align(pid, camera) {
                    self.st.status = e;
                }
            }
            _ => return false,
        }
        true
    }

    /// The camera to calibrate: the one last calibrated, else the first connected.
    fn space_camera_name(&mut self) -> Option<String> {
        let names = self.cameras.device_names();
        self.st.project.space.cameras.last().map(|c| c.camera.clone()).or_else(|| names.first().cloned())
    }

    /// A room point (the feet of the person the pose model follows, or a click on them) the
    /// projectors mark, so you can see the calibration is right ("the marker sits under your
    /// feet").
    pub(crate) fn set_check_marker(&mut self, room: Option<Vec3>) {
        self.space.check_marker = room;
    }

    fn import_scan_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Import a scan of the venue (metres)")
            .add_filter("Scans", &["glb", "gltf", "obj", "ply"])
            .pick_file();
        if let Some(path) = picked {
            self.import_scan(&path);
        }
    }

    /// Uses `path` as the venue scan (relative to the project's folder when inside it), shows
    /// it in the Room view and opens the alignment.
    pub(crate) fn import_scan(&mut self, path: &std::path::Path) {
        let base = self.st.path.as_deref().and_then(std::path::Path::parent).map(std::path::Path::to_path_buf);
        self.st.checkpoint();
        self.st.project.space.scan = Some(ScanRef::new(lumencast_core::source::store_media(base.as_deref(), path)));
        self.space.place_new_scan = true;
        self.engine.playground.show_scan = true;
        self.st.view = View::Room;
        self.space.tool = Some(SpaceTool::Align(AlignWizard::default()));
        self.st.status = format!(
            "Loading the scan {}…",
            path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
        );
    }

    /// Once a frame: puts a freshly imported scan on the floor and keeps the open tool going.
    pub(crate) fn space_tick(&mut self) {
        if self.space.place_new_scan && !self.engine.playground.scan_loading() {
            // Wait until this very file is loaded (not the scan it replaces).
            let root = self.st.path.as_deref().and_then(std::path::Path::parent);
            let wanted =
                self.st.project.space.scan.as_ref().map(|s| lumencast_core::source::resolve_media(root, &s.path));
            let pg = &self.engine.playground;
            let bounds = pg.scan().filter(|s| Some(&s.path) == wanted.as_ref()).map(|s| s.bounds);
            if let (Some((lo, hi)), Some(scan)) = (bounds, self.st.project.space.scan.as_mut()) {
                self.space.place_new_scan = false;
                if scan.align.is_none() {
                    scan.transform = lumencast_core::align::initial_placement(lo, hi, scan.scale).to_cols_array();
                }
                self.st.status = pg.scan_status.clone();
            } else if wanted.is_none() || pg.scan_status.starts_with("Could not") {
                self.space.place_new_scan = false;
                self.st.status = pg.scan_status.clone();
            }
        }
        let mut tool = self.space.tool.take();
        self.cameras.align = None;
        self.pmask.paused.clear();
        self.projection.learning = None;
        self.people.touch_camera = None;
        match &mut tool {
            Some(SpaceTool::Camera(w)) => self.camera_tick(w),
            Some(SpaceTool::Projector(w)) => self.projector_tick(w),
            Some(SpaceTool::CameraAlign(w)) => self.camera_align_tick(w),
            _ => {}
        }
        if self.space.tool.is_none() {
            self.space.tool = tool;
        }
        let camera = match &self.space.tool {
            Some(SpaceTool::Camera(w)) => Some(w.camera.clone()),
            Some(SpaceTool::Projector(w)) => w.tap.as_ref().map(|t| t.camera.clone()),
            _ => None,
        };
        self.cameras.wizard = camera;
    }

    /// A point clicked in the room view while a tool asked for one.
    pub(crate) fn space_room_pick(&mut self, pick: RoomPick) {
        let mut tool = self.space.tool.take();
        match &mut tool {
            Some(SpaceTool::Align(w)) => self.align_pick(w, pick),
            Some(SpaceTool::Projector(w)) => self.projector_pick(w, pick.world),
            Some(SpaceTool::Draw(w)) => self.draw_pick(w, pick),
            Some(SpaceTool::CameraAlign(_)) => {}
            Some(SpaceTool::Camera(w)) => self.camera_room_pick(w, pick.world),
            None => {}
        }
        if self.space.tool.is_none() {
            self.space.tool = tool;
        }
    }

    fn align_pick(&mut self, w: &mut AlignWizard, pick: RoomPick) {
        if self.st.project.space.scan.is_none() || pick.scan.is_none() {
            self.st.status = "Click on the scan itself".into();
            return;
        }
        let to_scan = self.engine.playground.world_from_scan().inverse();
        match w.step() {
            AlignStep::Floor => w.floor.push(to_scan.transform_point3(pick.world)),
            AlignStep::Wall => {
                w.wall.push(to_scan.transform_point3(pick.world));
                if w.wall.len() == 2 {
                    self.apply_alignment(w);
                }
            }
            AlignStep::Top => {
                w.top.push(room_from_world(pick.world));
                if w.top.len() == 2 {
                    match lumencast_core::align::wall_size(w.top[0], w.top[1]) {
                        Some(size) => {
                            self.st.checkpoint();
                            self.st.project.space.wall_size = Some(size);
                            self.st.status = format!("Main wall: {:.2} m × {:.2} m", size.x, size.y);
                            w.done = true;
                        }
                        None => {
                            self.st.status =
                                "Those corners don't make a wall; click its top-left, then top-right".into();
                            w.top.clear();
                        }
                    }
                }
            }
            AlignStep::Done => {}
        }
    }

    fn apply_alignment(&mut self, w: &mut AlignWizard) {
        let inside = self.engine.playground.scan().map_or(Vec3::ZERO, |s| s.centre());
        let Some(before) = self.st.project.space.scan.clone() else { return };
        let mut scan = before.clone();
        scan.align = Some(ScanAlign { floor: [w.floor[0], w.floor[1], w.floor[2]], wall: [w.wall[0], w.wall[1]] });
        if scan.update_transform(inside) {
            self.st.checkpoint();
            self.st.project.space.scan = Some(scan);
            self.st.status = "Scan aligned: floor at y = 0, the main wall's left end is the origin".into();
        } else {
            self.st.status =
                "Those clicks don't define a floor and a wall; start again with three spread-out floor points".into();
            *w = AlignWizard::default();
        }
    }

    fn draw_pick(&mut self, w: &mut DrawOnScan, pick: RoomPick) {
        let Some((at, n)) = w.plane else {
            w.plane = self.plane_at(&pick);
            if w.plane.is_none() {
                self.st.status = "That spot is not flat enough; click the middle of a wall or a box side".into();
            }
            return;
        };
        // Corners go exactly onto the chosen plane.
        w.points.push(pick.world - n * n.dot(pick.world - at));
    }

    /// The flat surface around a clicked point (world): fitted to the scan, or the practice
    /// room's face (found with two more rays next to the click).
    fn plane_at(&self, pick: &RoomPick) -> Option<(Vec3, Vec3)> {
        let pg = &self.engine.playground;
        if let Some(hit) = &pick.scan {
            return pg.scan_plane(hit, 0.4).or(Some((hit.world, hit.normal)));
        }
        let eye = pg.view_ray(Vec2::splat(0.5)).0;
        let d = (pick.world - eye).normalize_or_zero();
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X) * 0.02;
        let up = side.cross(d).normalize_or(Vec3::Y) * 0.02;
        let a = pg.hit(eye, (pick.world + side - eye).normalize_or_zero())?;
        let b = pg.hit(eye, (pick.world + up - eye).normalize_or_zero())?;
        let mut n = (a - pick.world).cross(b - pick.world).normalize_or_zero();
        if n.dot(d) > 0.0 {
            n = -n;
        }
        (n != Vec3::ZERO).then_some((pick.world, n))
    }

    /// Makes the drawn outline a surface of the projector being edited, tied to the scan.
    pub(crate) fn finish_draw(&mut self, w: &DrawOnScan) -> Result<u32, String> {
        if w.points.len() < 3 {
            return Err("Click at least 3 corners on the plane".into());
        }
        let p = self.st.current().clone();
        let (k, pose) = match self.st.project.space.projector(p.id) {
            Some(sp::ProjectorCalibration { intrinsics, pose: Some(pose), .. }) => (*intrinsics, *pose),
            _ => sp::placement_pinhole(&p.placement, p.width, p.height),
        };
        let room: Vec<Vec3> = w.points.iter().map(|q| room_from_world(*q)).collect();
        let uv: Vec<Vec2> = room
            .iter()
            .map(|q| k.project(pose.to_device(*q)))
            .collect::<Option<_>>()
            .ok_or(format!("Some corners are behind P{}", p.id))?;
        if uv.iter().any(|q| !(-0.5..=1.5).contains(&q.x) || !(-0.5..=1.5).contains(&q.y)) {
            return Err(format!("Some corners are far outside P{}'s image", p.id));
        }
        let (room, uv) = if room.len() == 4 {
            let o = quad_order(&uv);
            (o.map(|i| room[i]).to_vec(), o.map(|i| uv[i]).to_vec())
        } else {
            (room, uv)
        };
        self.st.checkpoint();
        let id = if uv.len() == 4 {
            self.st.project.add_quad(p.id, "On the scan", [uv[0], uv[1], uv[2], uv[3]])
        } else {
            self.st.project.add_polygon(p.id, "On the scan", uv)
        }
        .map_err(|e| e.to_string())?;
        self.st.project.space.anchors.push(SurfaceAnchor { surface: id, points: room });
        Space::sync_anchors(&mut self.st.project);
        self.st.select_surface(Some(id));
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_corners_are_ordered_like_a_quad() {
        let uv = [Vec2::new(0.8, 0.7), Vec2::new(0.2, 0.25), Vec2::new(0.75, 0.2), Vec2::new(0.25, 0.75)];
        assert_eq!(quad_order(&uv), [1, 2, 0, 3], "TL, TR, BR, BL");
        let g = target_guides(&[Target { at: Vec2::splat(0.5), label: "1".into(), current: true, done: false }], true);
        assert!(matches!(g[0], Guide::Fill { color: BLACK, .. }), "black behind the targets");
        assert!(g.iter().any(|g| matches!(g, Guide::Label { text, .. } if text == "1")));
    }

    #[test]
    fn alignment_steps_follow_the_clicks() {
        let mut w = AlignWizard::default();
        assert_eq!(w.step(), AlignStep::Floor);
        w.floor = vec![Vec3::ZERO; 3];
        assert_eq!(w.step(), AlignStep::Wall);
        w.wall = vec![Vec3::ZERO; 2];
        assert_eq!(w.step(), AlignStep::Top);
        w.done = true;
        assert_eq!(w.step(), AlignStep::Done);
        assert!(w.instruction().starts_with("Aligned"));
    }
}
