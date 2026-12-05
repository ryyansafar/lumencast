//! Painting the canvas: the raster (image, test card, blackout veil, border), every surface's
//! outline (selected ones in white over a black halo, design spec §4.7; masks hatched, on top;
//! the one under the mouse brighter, the ones being dragged tinted and flashes mirrored, like on
//! the projectors), the handles of the surface being edited, the marquee and the drawing
//! previews.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumencast_core::Shape;

use crate::canvas::{Canvas, Drag, Frame, Look, CLOSE_RADIUS, GRAB_RADIUS, HANDLE_HOVER_RADIUS, HANDLE_RADIUS};
use crate::guide_fx::Kind;
use crate::icons;
use crate::state::EditorState;
use crate::testcard;
use crate::textures::uv01;
use crate::theme::{self, *};
use crate::widgets::{dashed_rect, pill_label};

impl Canvas {
    pub(crate) fn paint_raster(&self, painter: &egui::Painter, frame: &Frame, output: egui::TextureId, look: &Look) {
        painter.rect_filled(frame.rect, RADIUS_RASTER, RASTER);
        painter.image(output, frame.rect, uv01(), Color32::WHITE);
        if let Some((card, gain, labels)) = look.card {
            testcard::paint(painter, frame.rect, card, gain, labels);
        }
        if let Some((tex, to_camera)) = look.people_mask {
            crate::people_mask_live::paint_warped(painter, frame.rect, tex, &to_camera);
        }
        if look.blackout {
            painter.rect_filled(frame.rect, 0, Color32::from_black_alpha(178));
            painter.text(frame.rect.center(), egui::Align2::CENTER_CENTER, "BLACKOUT", theme::display(), DANGER);
        }
        let border = if look.live { LIVE } else { LINE_STRONG };
        painter.rect_stroke(frame.rect, RADIUS_RASTER, Stroke::new(STROKE_HAIRLINE, border), egui::StrokeKind::Outside);
    }

    pub(crate) fn paint_surfaces(
        &self,
        painter: &egui::Painter,
        frame: &Frame,
        st: &EditorState,
        hover: Option<Pos2>,
        look: &Look,
    ) {
        let hovered = hover.and_then(|p| st.current().hit_test(frame.to_norm(p)));
        let edit = st.edit_surface();
        let picked = st.selected_points();
        let moving = matches!(self.drag, Some(Drag::Move { .. }));
        let flashes: Vec<(u32, f32)> =
            [Kind::Nudge, Kind::Identify].into_iter().flat_map(|k| look.fx.surfaces(k, look.now)).collect();
        // Masks are drawn (and hit) over every content surface, so they are painted last.
        for s in st.current().draw_order() {
            let selected = st.selection.contains(s.id);
            let pts: Vec<Pos2> = s.shape.points().iter().map(|p| frame.to_screen(*p)).collect();
            if s.is_mask() {
                crate::masks::paint_mask(painter, &pts);
            }
            // Folded and collapsed outlines are amber, as in the hint row and the projector guides.
            let folded = s.shape.problem().is_some();
            if moving && selected && !s.locked {
                fill(painter, &pts, ACCENT.gamma_multiply(0.18));
            }
            if let Some((_, level)) = flashes.iter().find(|(id, _)| *id == s.id) {
                fill(painter, &pts, Color32::from_white_alpha((60.0 * level) as u8));
            }
            if selected {
                let color = if folded { WARN } else { OUTLINE };
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(STROKE_SELECTION + 2.0, OUTLINE_HALO)));
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(STROKE_SELECTION, color)));
            } else {
                let color = if folded {
                    WARN
                } else if hovered == Some(s.id) && !moving {
                    Color32::from_white_alpha(220)
                } else if s.enabled {
                    Color32::from_white_alpha(90)
                } else {
                    TEXT_3
                };
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(STROKE_HAIRLINE, color)));
            }
            if selected || hovered == Some(s.id) {
                let at = frame.to_screen(s.shape.centroid());
                let name = if s.locked { format!("{} {}", icons::LOCK, s.name) } else { s.name.clone() };
                pill_label(painter, at, &name, caption(), TEXT_2, Color32::from_black_alpha(153));
            }
            if edit != Some(s.id) {
                continue;
            }
            let is_quad = matches!(s.shape, Shape::Quad { .. });
            for (i, p) in pts.iter().enumerate() {
                let on = picked.contains(&i);
                let hot = hover.is_some_and(|h| h.distance(*p) <= GRAB_RADIUS) || on;
                let r = if hot { HANDLE_HOVER_RADIUS } else { HANDLE_RADIUS };
                if folded {
                    painter.circle_filled(*p, r + 6.0, WARN.gamma_multiply(0.35));
                }
                if on {
                    let c = if is_quad { HANDLES[i % 4] } else { OUTLINE };
                    painter.circle_filled(*p, 4.0, OUTLINE_HALO);
                    painter.circle_filled(*p, 3.0, c);
                }
                if is_quad {
                    let c = HANDLES[i % 4];
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE + 2.0, OUTLINE_HALO));
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE, c));
                } else {
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE + 2.0, OUTLINE_HALO));
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE, OUTLINE));
                    if i == 0 {
                        painter.circle_filled(*p, 4.0, OUTLINE);
                    }
                    let at = *p + egui::vec2(r + 6.0, -r - 2.0);
                    pill_label(painter, at, &format!("{}", i + 1), mono(), OUTLINE, Color32::from_black_alpha(153));
                }
            }
        }
    }

    pub(crate) fn paint_previews(&self, painter: &egui::Painter, frame: &Frame, resp: &egui::Response) {
        let stroke = Stroke::new(STROKE_SELECTION, OUTLINE);
        let halo = Stroke::new(STROKE_SELECTION + 2.0, OUTLINE_HALO);
        match (&self.drag, resp.interact_pointer_pos()) {
            (Some(Drag::NewRect { start }), Some(pos)) => {
                let r = Rect::from_two_pos(frame.to_screen(*start), pos);
                painter.rect_stroke(r, 0.0, halo, egui::StrokeKind::Middle);
                painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
            }
            // The marquee: a faint accent fill, solid edge; dashed while Alt picks only
            // surfaces that lie fully inside.
            (Some(Drag::Marquee { start, inside, .. }), Some(pos)) => {
                let r = Rect::from_two_pos(frame.to_screen(*start), pos);
                painter.rect_filled(r, 0.0, ACCENT.gamma_multiply(0.08));
                if *inside {
                    dashed_rect(painter, r.expand(1.0), OUTLINE_HALO);
                    dashed_rect(painter, r, ACCENT);
                } else {
                    painter.rect_stroke(
                        r,
                        0.0,
                        Stroke::new(STROKE_HAIRLINE + 2.0, OUTLINE_HALO),
                        egui::StrokeKind::Middle,
                    );
                    painter.rect_stroke(r, 0.0, Stroke::new(STROKE_HAIRLINE, ACCENT), egui::StrokeKind::Middle);
                }
            }
            _ => {}
        }
        if !self.pen.is_empty() {
            let mut pts: Vec<Pos2> = self.pen.iter().map(|p| frame.to_screen(*p)).collect();
            for (i, p) in pts.iter().enumerate() {
                painter.circle_stroke(*p, 6.0, Stroke::new(2.0, OUTLINE));
                if i == 0 {
                    painter.circle_filled(*p, 3.0, OUTLINE);
                }
            }
            let first = pts[0];
            if let Some(h) = resp.hover_pos() {
                if h.distance(first) < CLOSE_RADIUS && pts.len() >= 3 {
                    painter.circle_stroke(first, CLOSE_RADIUS, Stroke::new(STROKE_SELECTION, OUTLINE));
                }
                pts.push(h);
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
    }
}

/// Fills the outline `pts` (any simple polygon, concave too).
fn fill(painter: &egui::Painter, pts: &[Pos2], color: Color32) {
    let v: Vec<glam::Vec2> = pts.iter().map(|p| glam::Vec2::new(p.x, p.y)).collect();
    let mut mesh = egui::Mesh::default();
    for t in lumencast_render::guides::triangulate(&v) {
        let base = mesh.vertices.len() as u32;
        for p in t {
            mesh.colored_vertex(Pos2::new(p.x, p.y), color);
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}
