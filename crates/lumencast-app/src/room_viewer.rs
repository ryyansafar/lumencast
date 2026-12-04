//! The viewer in the 3D room: for every projector showing a Scene, where the viewer of its first
//! Scene surface stands (the surface's Quick placement, measured from where its corners land on
//! the room's walls), a marker there, and "View from viewer", which puts the room's camera at
//! that eye so the illusion can be checked from the sweet spot.

use eframe::egui::{self, Align2, Rect, Stroke, Vec2 as V2};
use glam::{Vec2, Vec3};
use lumencast_core::{Project, Projector, Shape, SourceKind, Surface};
use lumencast_render::playground::Playground;

use crate::theme::*;
use crate::widgets;

/// Where one Scene surface's viewer stands in the room.
pub struct Spot {
    pub surface: u32,
    pub eye: Vec3,
    pub centre: Vec3,
    pub corners: [Vec3; 4],
}

/// One entry per projector with a Scene surface: its first Scene surface's viewer, or that
/// surface's id when its corners do not all land on the room.
pub fn spots(project: &Project, room: &Playground) -> Vec<Result<Spot, u32>> {
    let scene = |s: &&Surface| !s.is_mask() && matches!(s.source.kind, SourceKind::Scene { .. });
    project
        .projectors
        .iter()
        .filter_map(|p| p.surfaces.iter().find(scene).map(|s| spot(p, s, room).ok_or(s.id)))
        .collect()
}

fn spot(p: &Projector, s: &Surface, room: &Playground) -> Option<Spot> {
    let uv = match &s.shape {
        Shape::Quad { corners } => *corners,
        Shape::Polygon { points } => {
            let lo = points.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
            let hi = points.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
            [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)]
        }
    };
    let w = uv.map(|c| room.image_point_in_room(p, c));
    let [tl, tr, br, bl] = [w[0]?, w[1]?, w[2]?, w[3]?];
    let centre = (tl + tr + br + bl) * 0.25;
    let x = ((tr - tl) + (br - bl)).normalize_or_zero();
    let up = ((tl - bl) + (tr - br)).normalize_or_zero();
    // Out of the wall, towards the projector (and so the audience).
    let mut z = x.cross(up).normalize_or_zero();
    if z.dot(Vec3::from(p.placement.position) - centre) < 0.0 {
        z = -z;
    }
    let y = (up - z * up.dot(z)).normalize_or_zero();
    if x == Vec3::ZERO || y == Vec3::ZERO || z == Vec3::ZERO {
        return None;
    }
    let v = s.world.viewer;
    let eye = (bl + br) * 0.5 + x * v.offset + y * v.height + z * v.distance;
    Some(Spot { surface: s.id, eye, centre, corners: [tl, tr, br, bl] })
}

/// Puts the room's camera at the viewer's eye, looking at the surface.
pub fn look_from(room: &mut Playground, spot: &Spot) {
    let d = spot.eye - spot.centre;
    let dist = d.length().max(0.1);
    room.camera.target = spot.centre;
    room.camera.dist = dist;
    room.camera.pitch = (d.y / dist).clamp(-1.0, 1.0).asin();
    room.camera.yaw = d.x.atan2(d.z);
}

/// The markers: a ball at each eye, its lines of sight to the surface's corners, and a ring on
/// the floor below it (where to stand).
pub fn paint(painter: &egui::Painter, rect: Rect, room: &Playground, spots: &[Result<Spot, u32>]) {
    let screen =
        |w: Vec3| room.world_to_view(w).map(|uv| rect.min + V2::new(uv.x * rect.width(), uv.y * rect.height()));
    for spot in spots.iter().flatten() {
        let Some(eye) = screen(spot.eye) else { continue };
        for c in spot.corners.iter().filter_map(|c| screen(*c)) {
            painter.line_segment([eye, c], Stroke::new(1.0, TEXT_3));
        }
        if let Some(floor) = screen(Vec3::new(spot.eye.x, 0.0, spot.eye.z)) {
            painter.extend(egui::Shape::dashed_line(&[eye, floor], Stroke::new(1.0, TEXT_2), 4.0, 3.0));
            painter.circle_stroke(floor, 7.0, Stroke::new(STROKE_SELECTION, TEXT_2));
        }
        let r = screen(spot.eye + Vec3::Y * 0.12).map_or(8.0, |top| (top - eye).length()).clamp(5.0, 28.0);
        painter.circle_filled(eye, r + 1.5, OUTLINE_HALO);
        painter.circle_filled(eye, r, TEXT_1);
        painter.circle_filled(eye - V2::splat(0.35 * r), 0.35 * r, OUTLINE);
        let label = format!("Viewer · S{}", spot.surface);
        painter.text(eye + V2::new(r + 6.0, 0.0), Align2::LEFT_CENTER, label, mono(), OUTLINE);
    }
}

/// The "View from viewer" switch at the top left of the room view (or why there is none).
/// Returns whether the camera should be at the viewer's eye.
pub fn toggle(ui: &mut egui::Ui, rect: Rect, spots: &[Result<Spot, u32>], on: bool) -> bool {
    if spots.is_empty() {
        return false;
    }
    let area = Rect::from_min_size(rect.min + V2::splat(GAP_12), V2::new(rect.width() - 2.0 * GAP_12, CONTROL_H));
    let mut on = on && spots.iter().any(Result::is_ok);
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            if spots.iter().any(Result::is_ok) {
                let label = if on { "Free view" } else { "View from viewer" };
                let tip = "Look from where the viewer stands, to check the illusion from the sweet spot";
                if widgets::tool_button(ui, V2::new(150.0, CONTROL_H_SMALL), "", label, on).on_hover_text(tip).clicked()
                {
                    on = !on;
                }
            }
            if let Some(id) = spots.iter().find_map(|s| s.as_ref().err()) {
                let note = format!("S{id}: its corners are not all on the room's walls, so its viewer is not shown");
                ui.label(egui::RichText::new(note).small().color(TEXT_2));
            }
        },
    );
    on
}

#[cfg(test)]
mod tests {
    use lumencast_core::Command;
    use lumencast_render::snapshot::headless_device;

    use super::*;

    #[test]
    fn the_viewer_stands_in_front_of_the_wall_at_the_given_distance() {
        let Ok((_i, _a, device, _q)) = headless_device() else { return eprintln!("no GPU; skipping") };
        let room = Playground::new(&device);
        let mut p = Project::default();
        assert!(spots(&p, &room).is_empty(), "no scene, no viewer");
        // A quad wholly on the back wall, clear of the floor and of the room's box (right).
        for line in ["source 1 scene window", "viewer 1 2.5 1.3 0", "points 1 0.15 0.15 0.45 0.15 0.45 0.45 0.15 0.45"]
        {
            Command::parse(line).unwrap().apply(&mut p).unwrap();
        }
        let found = spots(&p, &room);
        let spot = found[0].as_ref().unwrap_or_else(|id| panic!("S{id} not on the walls"));
        // The surface lands on the back wall (z = -3); the viewer is 2.5 m in front of it, 1.3 m
        // above the surface's bottom edge.
        assert!(spot.corners.iter().all(|c| (c.z + 3.0).abs() < 1e-3), "{:?}", spot.corners);
        assert!((spot.eye.z - (-3.0 + 2.5)).abs() < 0.05, "{:?}", spot.eye);
        let bottom = (spot.corners[2].y + spot.corners[3].y) * 0.5;
        assert!((spot.eye.y - bottom - 1.3).abs() < 0.05, "{:?} over {bottom}", spot.eye);
        assert!((spot.eye.x - spot.centre.x).abs() < 0.05, "no offset: in front of the centre {:?}", spot.eye);
        let mut room = room;
        look_from(&mut room, spot);
        let at = room.world_to_view(spot.centre).unwrap();
        assert!((at - Vec2::splat(0.5)).length() < 0.02, "the camera looks at the surface: {at}");
    }
}
