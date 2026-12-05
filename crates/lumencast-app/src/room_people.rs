//! People in the 3D practice room: simulated mannequins as stick figures with their ids (and a
//! SIM badge), people the cameras and sensors put in the room as a foot ring and a head, and the
//! simulation's virtual cameras with their view cone.
//!
//! The room's frame (x along the main wall from its bottom-left corner, y up, z out of the wall)
//! is placed in the practice room with the main wall on its back wall (z = -3), centred.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2 as V2};
use glam::Vec3;
use lumencast_core::people::SKELETON;
use lumencast_core::people_sim::SimPerson;
use lumencast_core::{PeopleFrame, Project};
use lumencast_render::playground::Playground;

use crate::theme::*;

/// The practice room's back wall (the main wall) is at this z.
const BACK_WALL_Z: f32 = -3.0;

/// A room point (metres, room frame) in the practice room's world.
pub fn room_to_world(project: &Project, p: Vec3) -> Vec3 {
    let width = project.space.wall_size.map_or(4.0, |s| s.x);
    Vec3::new(p.x - width * 0.5, p.y, p.z + BACK_WALL_Z)
}

const SIM: Color32 = Color32::from_rgb(255, 196, 64);

/// Draws the people and the virtual cameras over the room view.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    room: &Playground,
    project: &Project,
    frame: &PeopleFrame,
    crowd: &[SimPerson],
) {
    let screen = |p: Vec3| {
        room.world_to_view(room_to_world(project, p))
            .map(|uv| rect.min + V2::new(uv.x * rect.width(), uv.y * rect.height()))
    };
    for person in crowd {
        let j = &person.joints;
        for (a, b) in SKELETON {
            if let (Some(pa), Some(pb)) = (screen(j[a]), screen(j[b])) {
                painter.line_segment([pa, pb], Stroke::new(4.0, OUTLINE_HALO));
                painter.line_segment([pa, pb], Stroke::new(2.0, SIM));
            }
        }
        // Spine and hips, so the figure reads as a body.
        for (a, b) in [(5, 11), (6, 12), (11, 12)] {
            if let (Some(pa), Some(pb)) = (screen(j[a]), screen(j[b])) {
                painter.line_segment([pa, pb], Stroke::new(2.0, SIM));
            }
        }
        let head = person.head();
        if let (Some(h), Some(top)) = (screen(head), screen(head + Vec3::Y * 0.11)) {
            let r = (top - h).length().clamp(3.0, 30.0);
            painter.circle(h, r, SIM.gamma_multiply(0.35), Stroke::new(2.0, SIM));
            badge(painter, h + V2::new(r + 4.0, -r), &format!("#{} SIM", person.id), SIM);
        }
    }
    for p in frame.room.iter().filter(|p| !p.simulated || crowd.is_empty()) {
        let color = if p.simulated { SIM } else { ACCENT };
        let Some(feet) = screen(p.feet) else { continue };
        let ring = screen(p.feet + Vec3::X * 0.3).map_or(10.0, |e| (e - feet).length()).clamp(4.0, 40.0);
        painter.circle_stroke(feet, ring, Stroke::new(2.0, color));
        let head = p.head.unwrap_or(p.feet + Vec3::Y * 1.6);
        if let Some(h) = screen(head) {
            painter.line_segment([feet, h], Stroke::new(1.5, color.gamma_multiply(0.6)));
            painter.circle_filled(h, 5.0, color);
            let primary = if frame.primary_viewer == Some(p.id) { " · viewer" } else { "" };
            badge(painter, h + V2::new(8.0, -8.0), &format!("#{}{primary}", p.id), color);
        }
    }
    if !project.people.sim.enabled {
        return;
    }
    for cam in &project.people.sim.cameras {
        let cal = cam.calibration();
        let Some(pose) = cal.pose else { continue };
        let Some(c) = screen(cam.position) else { continue };
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| {
            let dir = pose.rotation * cal.intrinsics.unproject(glam::Vec2::new(u, v)).normalize();
            screen(cam.position + dir * 0.6)
        });
        let pts: Vec<Pos2> = corners.iter().flatten().copied().collect();
        for p in &pts {
            painter.line_segment([c, *p], Stroke::new(1.5, SIM));
        }
        if pts.len() == 4 {
            painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5, SIM)));
        }
        painter.circle_filled(c, 6.0, SIM);
        badge(painter, c + V2::new(10.0, 6.0), &format!("{} (virtual)", cam.name), SIM);
    }
}

fn badge(painter: &egui::Painter, at: Pos2, text: &str, color: Color32) {
    let galley = painter.layout_no_wrap(text.to_string(), caption(), Color32::BLACK);
    let r = Rect::from_min_size(at, galley.size() + V2::new(8.0, 4.0));
    painter.rect_filled(r, 4.0, color);
    painter.galley(r.min + V2::new(4.0, 2.0), galley, Color32::BLACK);
}
