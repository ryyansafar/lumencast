//! The hint row above the stage (design spec §4.6): one instruction line for the current state,
//! the first-light path (§6.2) and, in Advanced, a numeric readout on the right.

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Vec2};
use lumencast_core::{Project, Projector, ShapeProblem};

use crate::app::App;
use crate::icons;
use crate::state::{Tool, View};
use crate::theme::*;

pub const FIRST_LIGHT_DONE: &str = "First light done. The sample is yours: save it or start a new project.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Warn,
    Danger,
}

/// What the hint line depends on.
pub struct HintInput {
    pub view: View,
    pub tool: Tool,
    pub pen_points: usize,
    pub has_surfaces: bool,
    /// How many surfaces are selected.
    pub selected: usize,
    /// A selected surface's outline is folded or collapsed.
    pub shape: Option<ShapeProblem>,
    pub blackout: bool,
}

/// The hint line for a state, in the spec's wording.
pub fn hint(i: &HintInput) -> (&'static str, Tone) {
    if i.blackout {
        return ("Blackout is on. Press B to bring the light back.", Tone::Danger);
    }
    if i.view == View::Room {
        return (
            "Drag to orbit · scroll to zoom · drag a point along the wall · Shift-drag a projector to move it",
            Tone::Normal,
        );
    }
    match i.shape {
        Some(ShapeProblem::Folded) => {
            return ("This outline crosses itself, so part of it may not show. Move the highlighted point.", Tone::Warn)
        }
        Some(ShapeProblem::Collapsed) => {
            return ("This outline has almost no area, so it shows nothing. Drag its points apart.", Tone::Warn)
        }
        None => {}
    }
    let text = match i.tool {
        Tool::Rect => "Drag from one corner of your object to the opposite corner.",
        Tool::Pen | Tool::Mask if i.pen_points > 0 => {
            "Keep clicking · click the first point or press Enter to finish · Backspace removes a point · Esc cancels"
        }
        Tool::Mask => "Mask: drag a rectangle over an object in front of the wall, or click round it point by point.",
        Tool::Pen => "Click to place the first point.",
        Tool::Select if !i.has_surfaces => "No surfaces yet. Press Rectangle and drag around your wall or object.",
        Tool::Select if i.selected == 0 => "Click a surface to select it · drag on empty space to select several",
        Tool::Select if i.selected > 1 => {
            "Drag one to move them all · arrows nudge · Shift-click adds or removes · right-click for more"
        }
        Tool::Select => "Drag a coloured corner to fit · drag inside to move · Tab picks a point · arrows nudge",
    };
    (text, Tone::Normal)
}

/// Corner names for the readout and the points table: TL TR BR BL for quads, 1..n otherwise.
pub fn point_name(quad: bool, index: usize) -> String {
    if quad {
        ["TL", "TR", "BR", "BL"].get(index).map_or_else(|| format!("{}", index + 1), |s| s.to_string())
    } else {
        format!("{}", index + 1)
    }
}

/// The Advanced readout, e.g. `S2 · TL   x 112   y 74 px      ←→ 1 px · Shift 10 px`.
pub fn readout(p: &Projector, selected: Option<u32>, corner: usize) -> String {
    let Some(s) = selected.and_then(|id| p.surfaces.iter().find(|s| s.id == id)) else {
        return format!("P{} · {}×{}", p.id, p.width, p.height);
    };
    let quad = matches!(s.shape, lumencast_core::Shape::Quad { .. });
    let index = corner.min(s.shape.points().len().saturating_sub(1));
    let pt = s.shape.points()[index];
    let (x, y) = ((pt.x * p.width as f32).round(), (pt.y * p.height as f32).round());
    format!("S{} · {}   x {x}   y {y} px      ←→ 1 px · Shift 10 px", s.id, point_name(quad, index))
}

/// The three-step first-light path. Each step completes from real actions, in any order.
#[derive(Default)]
pub struct FirstLight {
    baseline: Option<Project>,
    corner: bool,
    source: bool,
    show: bool,
    /// When all three were done (the row then thanks the user for 8 s).
    finished_at: Option<f64>,
}

impl FirstLight {
    pub fn start(sample: &Project) -> Self {
        Self { baseline: Some(sample.clone()), ..Self::default() }
    }

    pub fn active(&self) -> bool {
        self.baseline.is_some()
    }

    /// Notes what the user has done since the sample opened.
    pub fn observe(&mut self, project: &Project, in_show: bool) {
        let Some(base) = &self.baseline else { return };
        for s in project.surfaces() {
            if let Some(b) = base.surface(s.id) {
                self.corner |= s.shape != b.shape;
                self.source |= s.source.kind != b.source.kind || s.source.pattern != b.source.pattern;
            }
        }
        self.show |= in_show;
    }

    pub fn dismiss(&mut self) {
        self.show = true;
    }

    /// The step to show (1..=3), or `None` when all are done.
    pub fn step(&self) -> Option<u8> {
        [self.corner, self.source, self.show].iter().position(|done| !done).map(|i| i as u8 + 1)
    }

    pub fn steps_done(&self) -> [bool; 3] {
        [self.corner, self.source, self.show]
    }

    /// Call every frame. Returns true once when the path ends for good (store that per machine).
    pub fn tick(&mut self, now: f64) -> bool {
        if self.baseline.is_none() || self.step().is_some() {
            return false;
        }
        let at = *self.finished_at.get_or_insert(now);
        if now - at >= TOAST_SECONDS {
            self.baseline = None;
            return true;
        }
        false
    }

    /// The text for the hint row while the path is active.
    pub fn text(&self) -> Option<String> {
        self.baseline.as_ref()?;
        Some(match self.step() {
            Some(1) => "1 of 3 · Drag each coloured corner onto the matching corner of your wall.".into(),
            Some(2) => "2 of 3 · Choose what this surface shows: open Source in the panel on the left.".into(),
            Some(_) => "3 of 3 · Ready for an audience? Press Show to lock everything.".into(),
            None => FIRST_LIGHT_DONE.into(),
        })
    }
}

impl App {
    /// The hint row (32 px) at `rect`.
    pub fn hint_row(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0, BG_0);
        let current = self.st.current();
        let selected = self.st.selected_surfaces();
        let input = HintInput {
            view: self.st.view,
            tool: self.st.tool,
            pen_points: self.canvas.pen_points(),
            has_surfaces: !current.surfaces.is_empty(),
            selected: selected.len(),
            // Folded is the more useful hint when one surface is folded and another collapsed.
            shape: selected.iter().filter_map(|s| s.shape.problem()).min_by_key(|p| *p != ShapeProblem::Folded),
            blackout: self.st.blacked_out(current),
        };
        let (base, tone) = hint(&input);
        let guided = (tone == Tone::Normal && self.st.view == View::Map).then(|| self.first_light.text()).flatten();
        let text = guided.unwrap_or_else(|| base.to_string());
        let color = match tone {
            Tone::Normal => TEXT_2,
            Tone::Warn => WARN,
            Tone::Danger => DANGER,
        };
        let left = Pos2::new(rect.left() + PANEL_PADDING, rect.center().y);
        let right_slot = 420.0;
        let clip = Rect::from_min_max(rect.min, Pos2::new(rect.right() - right_slot, rect.bottom()));
        ui.painter().with_clip_rect(clip).text(left, Align2::LEFT_CENTER, text, body(), color);

        let mut x = rect.right() - PANEL_PADDING;
        if self.first_light.active() && self.first_light.step().is_some() && self.st.view == View::Map {
            for done in self.first_light.steps_done().iter().rev() {
                let c = Pos2::new(x - 3.0, rect.center().y);
                if *done {
                    ui.painter().circle_filled(c, 3.0, TEXT_2);
                } else {
                    ui.painter().circle_stroke(c, 2.5, egui::Stroke::new(1.0, TEXT_3));
                }
                x -= 12.0;
            }
            if self.first_light.step() == Some(3) {
                let r = Rect::from_center_size(Pos2::new(x - 8.0, rect.center().y), Vec2::splat(24.0));
                let resp = ui.interact(r, ui.scope_id().with("first-light-dismiss"), Sense::click());
                let c = if resp.hovered() { TEXT_1 } else { TEXT_3 };
                ui.painter().text(r.center(), Align2::CENTER_CENTER, icons::X, caption(), c);
                if resp.on_hover_text("Skip this step").clicked() {
                    self.first_light.dismiss();
                }
                x -= 28.0;
            }
            x -= GAP_8;
        }
        if self.st.advanced && self.st.view == View::Map {
            let text = match self.st.selection.len() {
                n if n > 1 => format!("{n} surfaces · P{}", self.st.projector),
                _ => readout(self.st.current(), self.st.primary(), self.canvas.last_corner()),
            };
            ui.painter().text(Pos2::new(x, rect.center().y), Align2::RIGHT_CENTER, text, mono(), TEXT_2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::sample;

    fn input() -> HintInput {
        HintInput {
            view: View::Map,
            tool: Tool::Select,
            pen_points: 0,
            has_surfaces: true,
            selected: 1,
            shape: None,
            blackout: false,
        }
    }

    #[test]
    fn hints_follow_the_state() {
        assert_eq!(
            hint(&input()).0,
            "Drag a coloured corner to fit · drag inside to move · Tab picks a point · arrows nudge"
        );
        assert!(hint(&HintInput { selected: 0, ..input() }).0.starts_with("Click a surface to select it"));
        assert!(hint(&HintInput { selected: 3, ..input() }).0.starts_with("Drag one to move them all"));
        assert!(hint(&HintInput { has_surfaces: false, ..input() }).0.starts_with("No surfaces yet."));
        assert_eq!(hint(&HintInput { tool: Tool::Pen, ..input() }).0, "Click to place the first point.");
        assert!(hint(&HintInput { tool: Tool::Pen, pen_points: 2, ..input() }).0.starts_with("Keep clicking"));
        let folded = hint(&HintInput { shape: Some(ShapeProblem::Folded), ..input() });
        assert_eq!(
            folded,
            ("This outline crosses itself, so part of it may not show. Move the highlighted point.", Tone::Warn)
        );
        let collapsed = hint(&HintInput { shape: Some(ShapeProblem::Collapsed), ..input() });
        assert_eq!(
            collapsed,
            ("This outline has almost no area, so it shows nothing. Drag its points apart.", Tone::Warn)
        );
        assert!(hint(&HintInput { view: View::Room, ..input() }).0.starts_with("Drag to orbit"));
        let (text, tone) = hint(&HintInput { blackout: true, view: View::Room, ..input() });
        assert_eq!((text, tone), ("Blackout is on. Press B to bring the light back.", Tone::Danger));
    }

    #[test]
    fn bow_ties_and_folded_outlines_are_found() {
        use lumencast_core::surface::crosses_itself;
        let v = glam::Vec2::new;
        assert!(!crosses_itself(&[v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)]));
        assert!(crosses_itself(&[v(0.0, 0.0), v(1.0, 0.0), v(0.0, 1.0), v(1.0, 1.0)]));
        assert!(!crosses_itself(&[v(0.0, 0.0), v(1.0, 0.0), v(0.5, 1.0)]));
    }

    #[test]
    fn readout_shows_projector_pixels() {
        let p = sample::boxes_and_wall();
        let pr = &p.projectors[0];
        assert_eq!(readout(pr, None, 0), "P1 · 1920×1080");
        assert_eq!(readout(pr, Some(1), 0), "S1 · TL   x 115   y 86 px      ←→ 1 px · Shift 10 px");
        assert!(readout(pr, Some(1), 2).starts_with("S1 · BR   x 1152   y 972 px"));
    }

    #[test]
    fn first_light_advances_from_real_actions_in_any_order() {
        let sample = sample::boxes_and_wall();
        let mut fl = FirstLight::start(&sample);
        let mut p = sample.clone();
        fl.observe(&p, false);
        assert_eq!(fl.step(), Some(1));
        assert!(fl.text().unwrap().starts_with("1 of 3 · Drag each coloured corner"));
        p.surface_mut(1).unwrap().source.pattern = lumencast_core::Pattern::Plasma;
        fl.observe(&p, false);
        assert_eq!(fl.step(), Some(1), "step 2 done first, step 1 still open");
        p.surface_mut(1).unwrap().shape.points_mut()[0].x += 0.01;
        fl.observe(&p, false);
        assert_eq!(fl.step(), Some(3));
        fl.observe(&p, true);
        assert_eq!(fl.step(), None);
        assert_eq!(fl.text().as_deref(), Some(FIRST_LIGHT_DONE));
        assert!(!fl.tick(100.0));
        assert!(!fl.tick(107.0));
        assert!(fl.tick(108.0), "ends 8 s after the last step");
        assert!(!fl.active() && fl.text().is_none(), "and never comes back");
        let mut skip = FirstLight::start(&sample);
        skip.dismiss();
        skip.observe(&sample, false);
        assert_eq!(skip.step(), Some(1));
    }
}
