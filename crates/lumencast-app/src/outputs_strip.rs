//! The Outputs strip (design spec §4.4): one chip per projector with its display, resolution and
//! state in words, `+ Projector`, and the Health pill. Replaces the old Projectors section.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use lumencast_core::project::MAX_PROJECTORS;
use lumencast_core::{OutputTarget, Projector};

use crate::app::App;
use crate::health;
use crate::icons;
use crate::theme::*;
use crate::widgets;

const CHIP_MIN: f32 = 240.0;
const CHIP_MAX: f32 = 420.0;
/// Width kept for the Advanced fps text (` · 60 fps`) in both modes, so chips never move.
const FPS_SLOT: f32 = 72.0;
const CARET_W: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChipState {
    Preview,
    Live,
    RoomOnly,
    Missing,
    Slow(u32),
    Blackout,
    PreviewClosed,
}

impl ChipState {
    pub fn word(self) -> String {
        match self {
            ChipState::Preview => "Preview".into(),
            ChipState::Live => "Live".into(),
            ChipState::RoomOnly => "Room only".into(),
            ChipState::Missing => "Missing".into(),
            ChipState::Slow(fps) => format!("Slow · {fps} fps"),
            ChipState::Blackout => "Blackout".into(),
            ChipState::PreviewClosed => "Preview closed".into(),
        }
    }

    fn dot(self) -> Color32 {
        match self {
            ChipState::Live => LIVE,
            ChipState::Missing | ChipState::Slow(_) => WARN,
            ChipState::Blackout => DANGER,
            _ => TEXT_3,
        }
    }

    fn border(self) -> Option<Color32> {
        match self {
            ChipState::Missing | ChipState::Slow(_) => Some(WARN),
            ChipState::Blackout => Some(DANGER),
            _ => None,
        }
    }
}

/// A projector's state for its chip. Blackout wins, then a missing display, then slow output.
pub fn chip_state(p: &Projector, blacked: bool, connected: bool, closed: bool, slow: Option<u32>) -> ChipState {
    if blacked {
        return ChipState::Blackout;
    }
    match &p.target {
        OutputTarget::Display { .. } if !connected => ChipState::Missing,
        _ if slow.is_some() && p.target != OutputTarget::RoomOnly => ChipState::Slow(slow.unwrap_or_default()),
        OutputTarget::Display { .. } => ChipState::Live,
        OutputTarget::RoomOnly => ChipState::RoomOnly,
        OutputTarget::Virtual if closed => ChipState::PreviewClosed,
        OutputTarget::Virtual => ChipState::Preview,
    }
}

/// Where the image goes, in words: the display's name, `This screen` or `3D room`.
pub fn where_to(p: &Projector) -> String {
    match &p.target {
        OutputTarget::Display { name } => name.clone(),
        OutputTarget::Virtual => "This screen".into(),
        OutputTarget::RoomOnly => "3D room".into(),
    }
}

type Part = (String, egui::FontId, Color32);

/// The chip's text parts, and the Advanced fps part (drawn in the slot reserved for it).
/// `detail` 2 shows display and resolution, 1 drops the display, 0 drops both.
fn chip_text(p: &Projector, state: ChipState, detail: u8, fps: Option<f32>) -> (Vec<Part>, Option<Part>) {
    let sep = || (" · ".to_string(), body(), TEXT_3);
    let mut parts = vec![(format!("P{}", p.id), mono(), TEXT_3), ("  ".into(), body(), TEXT_3)];
    parts.push((p.name.clone(), button(), TEXT_1));
    if detail >= 2 {
        parts.push(sep());
        parts.push((where_to(p), body(), TEXT_2));
    }
    if detail >= 1 && state != ChipState::Missing {
        parts.push(sep());
        parts.push((format!("{}×{}", p.width, p.height), mono(), TEXT_2));
    }
    parts.push(sep());
    let color = match state {
        ChipState::Live => LIVE,
        ChipState::Missing | ChipState::Slow(_) => WARN,
        ChipState::Blackout => DANGER,
        _ => TEXT_2,
    };
    parts.push((state.word(), button(), color));
    let fps = fps
        .filter(|_| !matches!(state, ChipState::Slow(_) | ChipState::RoomOnly))
        .map(|fps| (format!(" · {fps:.0} fps"), mono(), TEXT_3));
    (parts, fps)
}

impl App {
    /// The refresh rate of this projector's monitor when winit reports it from the output window.
    pub(crate) fn target_refresh(&self, p: &Projector) -> Option<f32> {
        matches!(&p.target, OutputTarget::Display { .. }).then(|| self.out.reported_refresh_rate(p.id)).flatten()
    }

    pub fn chip_state_of(&self, p: &Projector) -> ChipState {
        let connected = self.out.is_live(p);
        let slow = self.stats.slow_fps_for(self.target_refresh(p));
        chip_state(p, self.st.blacked_out(p), connected, self.out.is_closed(p.id), slow)
    }

    pub fn outputs_strip(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0, BG_1);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(STROKE_HAIRLINE, LINE));
        let pill_w = 150.0;
        let pill = Rect::from_min_size(
            Pos2::new(rect.right() - PANEL_PADDING - pill_w, rect.center().y - CONTROL_H / 2.0),
            Vec2::new(pill_w, CONTROL_H),
        );
        self.health_pill(ui, pill);

        let area = Rect::from_min_max(
            rect.min + Vec2::new(PANEL_PADDING, 0.0),
            Pos2::new(pill.left() - GAP_16, rect.bottom()),
        );
        let projectors = self.st.project.projectors.clone();
        let fps = self.st.advanced.then_some(self.stats.fps);
        let mut x = area.left();
        let mut clicked = None;
        let painter = ui.painter().with_clip_rect(area);
        for p in &projectors {
            let state = self.chip_state_of(p);
            // More than three projectors drop the display name, more than five the resolution,
            // and so does any chip whose text would not fit (the same in Simple and Advanced).
            let most = match projectors.len() {
                0..=3 => 2,
                4 | 5 => 1,
                _ => 0,
            };
            let layout = |detail| {
                let (parts, fps_part) = chip_text(p, state, detail, fps);
                let galleys: Vec<_> = parts.into_iter().map(|(t, f, c)| painter.layout_no_wrap(t, f, c)).collect();
                let content: f32 = galleys.iter().map(|g| g.size().x).sum();
                (galleys, fps_part, GAP_12 + 8.0 + GAP_8 + content + FPS_SLOT + CARET_W + GAP_8)
            };
            let (mut galleys, fps_part, need) =
                (0..=most).rev().map(layout).find(|l| l.2 <= CHIP_MAX).unwrap_or_else(|| layout(0));
            let w = need.clamp(CHIP_MIN, CHIP_MAX);
            galleys.extend(fps_part.map(|(t, f, c)| painter.layout_no_wrap(t, f, c)));
            let chip = Rect::from_min_size(Pos2::new(x, rect.center().y - CHIP_H / 2.0), Vec2::new(w, CHIP_H));
            x += w + GAP_8;
            if chip.left() > area.right() {
                continue;
            }
            let resp = ui.interact(chip.intersect(area), ui.scope_id().with(("chip", p.id)), Sense::click());
            let label = format!("P{} {} {}", p.id, p.name, state.word());
            resp.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, self.st.projector == p.id, &label)
            });
            let selected = self.st.projector == p.id;
            let fill = if selected || resp.hovered() { BG_3 } else { BG_2 };
            painter.rect_filled(chip, RADIUS_CHIP, fill);
            if state == ChipState::Blackout {
                widgets::hatch(
                    &painter.with_clip_rect(chip.shrink(1.0).intersect(area)),
                    chip,
                    DANGER.gamma_multiply(0.25),
                );
            }
            if selected {
                painter.rect_stroke(chip, RADIUS_CHIP, Stroke::new(STROKE_SELECTION, ACCENT), egui::StrokeKind::Inside);
            } else if let Some(c) = state.border() {
                painter.rect_stroke(chip, RADIUS_CHIP, Stroke::new(STROKE_HAIRLINE, c), egui::StrokeKind::Inside);
            } else if state == ChipState::PreviewClosed {
                widgets::dashed_rect(&painter, chip, LINE_STRONG);
            }
            let dot = Pos2::new(chip.left() + GAP_12 + 4.0, chip.center().y);
            if state == ChipState::RoomOnly {
                painter.circle_stroke(dot, 3.5, Stroke::new(1.0, TEXT_3));
            } else {
                painter.circle_filled(dot, 4.0, state.dot());
            }
            let mut tx = dot.x + 4.0 + GAP_8;
            for g in galleys {
                let w = g.size().x;
                painter.galley(Pos2::new(tx, chip.center().y - g.size().y / 2.0), g, TEXT_1);
                tx += w;
            }
            let caret =
                Rect::from_min_size(Pos2::new(chip.right() - CARET_W - GAP_4, chip.top()), Vec2::new(CARET_W, CHIP_H));
            painter.text(caret.center(), Align2::CENTER_CENTER, icons::CARET_DOWN, caption(), TEXT_2);
            self.ui.chip_rects.insert(p.id, chip);
            if resp.clicked() {
                let on_caret = resp.interact_pointer_pos().is_some_and(|pos| caret.contains(pos));
                clicked = Some((p.id, selected || on_caret));
            }
        }
        if let Some((id, open)) = clicked {
            if open {
                self.ui.chip_popover = if self.ui.chip_popover == Some(id) { None } else { Some(id) };
                self.ui.popover_opened_at = ui.input(|i| i.time);
            } else {
                self.st.select_projector(id);
                self.ui.chip_popover = None;
            }
        }
        if !self.st.locked() && projectors.len() < MAX_PROJECTORS && x < area.right() {
            let add = Rect::from_min_size(Pos2::new(x, rect.center().y - CONTROL_H / 2.0), Vec2::new(120.0, CONTROL_H));
            let resp = ui
                .put(add, |ui: &mut egui::Ui| widgets::ghost_button(ui, &format!("{} Projector", icons::PLUS), TEXT_2));
            if resp.on_hover_text("Add another projector").clicked() {
                self.add_projector();
            }
        }
    }

    fn health_pill(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let items = self.health_items();
        let warnings = items.iter().filter(|i| i.warning).count();
        let (text, color) = if warnings > 0 {
            (format!("{} {}", icons::WARNING, health::pill_text(warnings)), WARN)
        } else {
            (format!("{} {}", icons::CHECK_CIRCLE, health::pill_text(0)), TEXT_2)
        };
        let resp = ui.interact(rect, ui.scope_id().with("health"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Health"));
        if resp.hovered() {
            ui.painter().rect_filled(rect, RADIUS_CHIP, BG_3);
        }
        ui.painter().text(
            Pos2::new(rect.right() - GAP_8, rect.center().y),
            Align2::RIGHT_CENTER,
            text,
            button(),
            color,
        );
        if resp.clicked() {
            self.ui.health_open = !self.ui.health_open;
            self.ui.popover_opened_at = ui.input(|i| i.time);
        }
        self.ui.health_rect = Some(rect);
    }

    /// The current Health items.
    pub fn health_items(&self) -> Vec<health::Item> {
        let mut missing_cameras = Vec::new();
        for s in self.st.project.surfaces() {
            let Some(device) = s.camera().filter(|d| !crate::cameras::is_phone(*d)) else { continue };
            let name = device.unwrap_or("Default camera").to_string();
            if self.cameras.is_unavailable(device) && !missing_cameras.iter().any(|(n, _)| *n == name) {
                missing_cameras.push((name, s.id));
            }
        }
        let unsaved_minutes = self.files.dirty_since.map(|t| ((self.now - t) / 60.0) as u64);
        let mut items = health::items(&health::Input {
            project: &self.st.project,
            displays: &self.out.displays,
            fps: self.stats.fps,
            slow: self
                .st
                .project
                .projectors
                .iter()
                .filter(|p| self.stats.slow_fps_for(self.target_refresh(p)).is_some())
                .map(|p| p.id)
                .collect(),
            missing_cameras,
            unsaved_minutes,
            autosave_error: self.files.autosave_error.as_deref(),
            show: self.st.locked(),
            blackout: self.st.blackout,
            outputs: self.st.project.projectors.iter().filter_map(|p| self.output_note(p)).collect(),
            untitled: self.st.path.is_none(),
            dirty: self.st.dirty,
            people_masks: self.pmask.warnings().into_iter().chain(self.projection.warnings()).collect(),
            events_out: self
                .events_out
                .problem(&self.st.project.events)
                .into_iter()
                .chain(self.st.project.events.loopback_warning(self.remote.osc_input_port()))
                .collect(),
        });
        items.extend(self.phone_camera_health().into_iter().map(|text| health::Item {
            text,
            action: None,
            warning: true,
        }));
        items
    }

    /// Phone cameras the project uses that are not sending.
    fn phone_camera_health(&self) -> Vec<String> {
        let mut keys = crate::people::people_cameras(&self.st.project, &[]);
        keys.extend(self.st.project.surfaces().filter_map(|s| s.camera()).map(|d| d.map(str::to_string)));
        let mut out = Vec::new();
        for key in keys.iter().flatten() {
            let Some(name) = lumencast_camera::phone_name(key) else { continue };
            let text = match self.cameras.state(Some(key)) {
                crate::cameras::CameraState::Live => continue,
                crate::cameras::CameraState::Lost => format!("Phone camera \"{name}\" stopped sending."),
                _ if !self.remote.phone_camera.running() => {
                    format!(
                        "Phone camera \"{name}\" is not sending: the phone camera is off (Cameras ▸ Add phone camera)."
                    )
                }
                _ => format!("Phone camera \"{name}\" is not sending: open the phone camera page on the phone."),
            };
            if !out.contains(&text) {
                out.push(text);
            }
        }
        out
    }

    /// The Health note for an output that is not on a projector, if it is one.
    fn output_note(&self, p: &Projector) -> Option<health::OutputNote> {
        let issue = match self.chip_state_of(p) {
            ChipState::Preview => health::OutputIssue::PreviewOnly,
            ChipState::PreviewClosed => health::OutputIssue::PreviewClosed,
            ChipState::RoomOnly => health::OutputIssue::RoomOnly,
            _ => return None,
        };
        Some(health::OutputNote { label: format!("P{} {}", p.id, p.name), issue })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_states_follow_the_output() {
        let mut p = lumencast_core::Project::default().projectors[0].clone();
        assert_eq!(chip_state(&p, false, false, false, None), ChipState::Preview);
        assert_eq!(chip_state(&p, false, false, true, None), ChipState::PreviewClosed);
        assert_eq!(chip_state(&p, true, false, false, None), ChipState::Blackout);
        p.target = OutputTarget::Display { name: "EPSON PJ".into() };
        assert_eq!(chip_state(&p, false, false, false, None), ChipState::Missing);
        assert_eq!(chip_state(&p, false, true, false, None), ChipState::Live);
        assert_eq!(chip_state(&p, false, true, false, Some(41)), ChipState::Slow(41));
        assert_eq!(ChipState::Slow(41).word(), "Slow · 41 fps");
        p.target = OutputTarget::RoomOnly;
        assert_eq!(chip_state(&p, false, false, false, Some(41)), ChipState::RoomOnly);
        assert_eq!(where_to(&p), "3D room");
    }
}
