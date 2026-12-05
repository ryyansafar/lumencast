//! Masks in the editor: how they look on the canvas (hatched, with a dark edge), their icon in
//! the surfaces list and the Mask tool button (Make mask / Make normal surface is a menu action:
//! `EditorState::toggle_mask`). Also the Scene icon, since the icon font has neither.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use lumencast_core::Surface;

use crate::state::{EditorState, Tool};
use crate::theme::*;

/// Hatch lines (45°, `spacing` apart) clipped to the polygon `pts` (even-odd rule).
pub fn hatch_segments(pts: &[Pos2], spacing: f32) -> Vec<[Pos2; 2]> {
    let n = pts.len();
    let mut out = Vec::new();
    if n < 3 || spacing <= 0.0 {
        return out;
    }
    let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.x - p.y), hi.max(p.x - p.y)));
    let mut c = (lo / spacing).ceil() * spacing;
    let mut xs = Vec::new();
    while c <= hi {
        // Where the line x - y = c crosses each edge, as x.
        xs.clear();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (fa, fb) = (a.x - a.y - c, b.x - b.y - c);
            if (fa > 0.0) != (fb > 0.0) {
                xs.push(a.x + (b.x - a.x) * fa / (fa - fb));
            }
        }
        xs.sort_by(f32::total_cmp);
        out.extend(xs.as_chunks::<2>().0.iter().map(|[a, b]| [Pos2::new(*a, *a - c), Pos2::new(*b, *b - c)]));
        c += spacing;
    }
    out
}

pub fn hatch_polygon(painter: &egui::Painter, pts: &[Pos2], spacing: f32, stroke: Stroke) {
    for segment in hatch_segments(pts, spacing) {
        painter.line_segment(segment, stroke);
    }
}

/// A mask on the canvas: hatched, with a dark band along its edge, under the usual outline.
pub fn paint_mask(painter: &egui::Painter, pts: &[Pos2]) {
    hatch_polygon(painter, pts, 9.0, Stroke::new(1.0, Color32::from_white_alpha(40)));
    painter.add(egui::Shape::closed_line(pts.to_vec(), Stroke::new(4.0, OUTLINE_HALO.gamma_multiply(0.75))));
    let mut ring = pts.to_vec();
    ring.push(pts[0]);
    painter.extend(egui::Shape::dashed_line(&ring, Stroke::new(1.0, TEXT_2), 6.0, 4.0));
}

/// The mask icon: a hatched square, 16 px, in `color`.
pub fn mask_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let r = Rect::from_center_size(center, Vec2::splat(12.0));
    painter.rect_stroke(r, 2, Stroke::new(1.5, color), egui::StrokeKind::Middle);
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    hatch_polygon(painter, &corners, 3.5, Stroke::new(1.0, color));
}

/// The scene icon: a frame looking into depth (a smaller frame inside, joined at the corners).
pub fn scene_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let outer = Rect::from_center_size(center, Vec2::new(14.0, 11.0));
    let inner = Rect::from_center_size(center + Vec2::new(1.0, -0.5), Vec2::new(5.0, 4.0));
    let stroke = Stroke::new(1.25, color);
    painter.rect_stroke(outer, 1, stroke, egui::StrokeKind::Middle);
    painter.rect_stroke(inner, 0, stroke, egui::StrokeKind::Middle);
    for (a, b) in [
        (outer.left_top(), inner.left_top()),
        (outer.right_top(), inner.right_top()),
        (outer.right_bottom(), inner.right_bottom()),
        (outer.left_bottom(), inner.left_bottom()),
    ] {
        painter.line_segment([a, b], stroke);
    }
}

/// The icon at the right end of a surfaces-list row for masks and scenes, painted at `at`
/// (other sources use the icon font). Returns false if the surface needs a font icon instead.
pub fn row_icon(painter: &egui::Painter, at: Pos2, s: &Surface, color: Color32) -> bool {
    if s.is_mask() {
        mask_icon(painter, at, color);
    } else if matches!(s.source.kind, lumencast_core::SourceKind::Scene { .. }) {
        scene_icon(painter, at, color);
    } else {
        return false;
    }
    true
}

/// The Mask tool button (the same size and colours as the other tools), with a line saying
/// what it is for.
pub fn tool_row(ui: &mut Ui, st: &mut EditorState, size: Vec2) {
    ui.horizontal(|ui| {
        let active = st.tool == Tool::Mask;
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, "Mask"));
        let (fill, text) = if active {
            (ACCENT_DIM, ACCENT)
        } else if resp.hovered() {
            (BG_3, TEXT_1)
        } else {
            (BG_2, TEXT_1)
        };
        ui.painter().rect_filled(rect, RADIUS_CONTROL, fill);
        let text = if ui.is_enabled() { text } else { TEXT_3 };
        let label = ui.painter().layout_no_wrap("Mask".into(), button(), text);
        let left = rect.center().x - (label.size().x + 20.0) / 2.0;
        mask_icon(ui.painter(), Pos2::new(left + 6.0, rect.center().y), text);
        ui.painter().galley(Pos2::new(left + 20.0, rect.center().y - label.size().y / 2.0), label, text);
        let tip = crate::menus::tip(
            "Drag a rectangle or click points round an object in front of the wall: it gets no light",
            crate::actions::Action::Tool(Tool::Mask),
        );
        if resp.on_hover_text(tip).clicked() {
            st.tool = Tool::Mask;
        }
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), size.y), Sense::hover());
        let caption = "Keeps light off objects";
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, caption, caption_font(), TEXT_2);
    });
}

fn caption_font() -> egui::FontId {
    caption()
}

#[cfg(test)]
mod tests {
    use lumencast_core::Project;

    use super::*;

    #[test]
    fn make_mask_and_back_is_one_undo_step_each() {
        let mut st = EditorState::new(Project::default(), None);
        st.selection.set([1]);
        st.toggle_mask();
        assert!(st.project.surface(1).unwrap().is_mask());
        assert_eq!(st.undo_depth(), 1);
        st.toggle_mask();
        assert!(!st.project.surface(1).unwrap().is_mask(), "a mask selected alone becomes content again");
        st.undo();
        assert!(st.project.surface(1).unwrap().is_mask());
        st.undo();
        assert!(!st.project.surface(1).unwrap().is_mask());
        st.selection.clear();
        st.toggle_mask();
        assert_eq!(st.undo_depth(), 0, "no step when nothing is selected");
    }

    #[test]
    fn hatching_stays_inside_the_shape() {
        let tri = [Pos2::new(0.0, 0.0), Pos2::new(100.0, 0.0), Pos2::new(0.0, 100.0)];
        let segments = hatch_segments(&tri, 10.0);
        assert!(segments.len() >= 8, "{} lines", segments.len());
        for [a, b] in segments {
            for p in [a, b] {
                assert!(p.x >= -0.01 && p.y >= -0.01 && p.x + p.y <= 100.01, "{p:?} is outside the triangle");
            }
        }
        // A concave L: the notch stays empty.
        let l = [(0.0, 0.0), (100.0, 0.0), (100.0, 40.0), (40.0, 40.0), (40.0, 100.0), (0.0, 100.0)]
            .map(|(x, y)| Pos2::new(x, y));
        for [a, b] in hatch_segments(&l, 7.0) {
            let mid = a + (b - a) * 0.5;
            assert!(!(mid.x > 41.0 && mid.y > 41.0), "a line crosses the notch at {mid:?}");
        }
        assert!(hatch_segments(&tri[..2], 10.0).is_empty());
    }
}
