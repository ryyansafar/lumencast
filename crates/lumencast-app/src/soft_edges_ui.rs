//! Soft edges: the Look section's switch for the selected surface (with its width, curve and
//! which edges fade) and the Edges block of a projector's output popover (soft edges on every
//! surface at once, and the projector edge fade). Both are off unless switched on.

use eframe::egui::{self, RichText};
use lumencast_core::soft_edge::{PROJECTOR_FADE_RANGE, SOFT_WIDTH_RANGE};
use lumencast_core::{FadeShape, FadeSides, Surface};

use crate::app::App;
use crate::theme::*;
use crate::widgets;

/// The line that explains what still shows on the wall besides the content.
pub const GUIDES_NOTE: &str = "Guides on projector off (or the Show view) also hides the outline lines.";

/// The Look section's Soft edges controls for `s` (`mixed`: look values that differ between
/// the selected surfaces).
pub fn controls(ui: &mut egui::Ui, s: &mut Surface, mixed: &[&str]) {
    let e = &mut s.soft_edges;
    let label = if mixed.contains(&"Soft edges") { "Soft edges (mixed)" } else { "Soft edges" };
    widgets::switch_row(ui, &mut e.on, label)
        .on_hover_text("Fades this surface to black towards its outline, so no border shows on the wall");
    if !e.on {
        return;
    }
    let (lo, hi) = SOFT_WIDTH_RANGE;
    widgets::slider_row(ui, "Width", egui::Slider::new(&mut e.width, lo..=hi).suffix(" px"))
        .on_hover_text("How far in from the outline the fade reaches, in projector pixels (at 1080 lines)");
    widgets::labelled(ui, "Shape", |ui| {
        egui::ComboBox::from_id_salt(("soft-shape", s.id)).width(168.0).selected_text(e.shape.label()).show_ui(
            ui,
            |ui| {
                for shape in FadeShape::ALL {
                    ui.selectable_value(&mut e.shape, shape, shape.label());
                }
            },
        )
    })
    .response
    .on_hover_text("Smooth: an even S-curve. Long fade: stays dim for longer, so the fade looks wider and gentler.");
    widgets::labelled(ui, "Edges", |ui| {
        egui::ComboBox::from_id_salt(("soft-sides", s.id)).width(168.0).selected_text(e.sides.label()).show_ui(
            ui,
            |ui| {
                for sides in FadeSides::ALL {
                    ui.selectable_value(&mut e.sides, sides, sides.label());
                }
            },
        )
    })
    .response
    .on_hover_text("Which edges fade: all of them, only the top and bottom, or only the left and right");
}

/// Copies the soft edge values that changed between `before` and `after` onto `target`.
pub fn apply_change(before: &Surface, after: &Surface, target: &mut Surface) {
    let (b, a, t) = (&before.soft_edges, &after.soft_edges, &mut target.soft_edges);
    if a.on != b.on {
        t.on = a.on;
    }
    if a.width != b.width {
        t.width = a.width;
    }
    if a.shape != b.shape {
        t.shape = a.shape;
    }
    if a.sides != b.sides {
        t.sides = a.sides;
    }
}

/// How many of a projector's normal surfaces have soft edges on, of how many.
pub fn soft_count(p: &lumencast_core::Projector) -> (usize, usize) {
    let normal: Vec<&Surface> = p.surfaces.iter().filter(|s| !s.is_mask()).collect();
    (normal.iter().filter(|s| s.soft_edges.on).count(), normal.len())
}

impl App {
    /// The Edges block of projector `id`'s output popover.
    pub(crate) fn edges_block(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(p) = self.st.project.projector(id).cloned() else { return };
        widgets::overline(ui, "Edges");
        let (on, total) = soft_count(&p);
        let mut all = total > 0 && on == total;
        let tip = "Soft edges on every surface of this projector at once (one undo step)";
        if widgets::switch_row(ui, &mut all, "Soft edges on all surfaces").on_hover_text(tip).changed() {
            self.st.checkpoint();
            if let Some(p) = self.st.project.projector_mut(id) {
                p.surfaces.iter_mut().filter(|s| !s.is_mask()).for_each(|s| s.soft_edges.on = all);
            }
        }
        if on > 0 && on < total {
            let text = format!("{on} of {total} surfaces have soft edges.");
            ui.label(RichText::new(text).font(caption()).color(TEXT_2));
        }
        let mut fade = p.edge_fade;
        widgets::switch_row(ui, &mut fade.on, "Projector edge fade").on_hover_text(
            "Fades this projector's whole image to black towards its border, which hides the faint grey \
             frame of the image when content fills it",
        );
        if fade.on {
            let (lo, hi) = PROJECTOR_FADE_RANGE;
            widgets::slider_row(ui, "Fade width", egui::Slider::new(&mut fade.width, lo..=hi).suffix(" px"))
                .on_hover_text("How far in from the image border the fade reaches, in projector pixels");
        }
        if fade != p.edge_fade {
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            if let Some(p) = self.st.project.projector_mut(id) {
                p.edge_fade = fade;
            }
        }
        ui.label(RichText::new(GUIDES_NOTE).font(caption()).color(TEXT_3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::{Project, Role, SoftEdges};

    #[test]
    fn a_change_copies_only_the_soft_edge_value_that_changed() {
        let mut project = Project::default();
        let before = project.projectors[0].surfaces[0].clone();
        let mut after = before.clone();
        after.soft_edges.on = true;
        let mut other = before.clone();
        other.soft_edges.width = 200.0;
        apply_change(&before, &after, &mut other);
        assert!(other.soft_edges.on && other.soft_edges.width == 200.0, "the other width stays");
        let mask = project.projectors[0].surfaces[0].clone();
        project.projectors[0].surfaces.push(Surface { id: 99, role: Role::Mask, ..mask });
        project.projectors[0].surfaces[0].soft_edges = SoftEdges { on: true, ..SoftEdges::default() };
        assert_eq!(soft_count(&project.projectors[0]), (1, 1), "masks are not counted");
    }
}
