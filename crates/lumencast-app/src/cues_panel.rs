//! The Cues panel, docked at the right of the stage in Map and Room (View ▸ Cues Panel, or the
//! cue chip in the bottom bar): Live / Blind, Record, Update, GO, the cue list (number, name,
//! fade, follow, the current cue and its fade progress) and the picked cue's settings. Clicking a
//! cue in Live fires it on the projectors; in Blind it is only picked. Every change is one undo
//! step; drag a row to reorder (it is renumbered to fit). It opens by itself for a project that
//! has cues.

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, UiBuilder, Vec2};
use lumencast_core::cue::{format_number, parse_number, FADE_MAX, FOLLOW_MAX};
use lumencast_core::Cue;

use crate::actions::Action;
use crate::app::{App, Regions};
use crate::icons;
use crate::menus;
use crate::theme::*;
use crate::widgets;

const MAX_ROWS: f32 = 7.0;
/// Width of the Cues panel.
pub const DOCK_W: f32 = 296.0;

/// Takes the Cues panel's room off the right of the hint row, the stage and the bar under the
/// strip, and returns it.
pub fn dock(r: &mut Regions) -> Rect {
    let right = r.stage.right();
    let rect = Rect::from_min_max(Pos2::new(right - DOCK_W, r.hint.top()), Pos2::new(right, r.stage.bottom()));
    for region in [&mut r.hint, &mut r.stage, &mut r.bar] {
        region.max.x -= DOCK_W;
    }
    rect
}
const BUTTON: Vec2 = Vec2::new(80.0, CONTROL_H_SMALL);

/// Text fields of the picked cue, committed when they lose the keyboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CueDraft {
    id: Option<u32>,
    number: String,
    name: String,
    notes: String,
    on_enter: String,
}

impl CueDraft {
    fn of(c: &Cue) -> Self {
        Self {
            id: Some(c.id),
            number: format_number(c.number),
            name: c.name.clone(),
            notes: c.notes.clone(),
            on_enter: c.on_enter.join("\n"),
        }
    }
}

const TIP: &str = "Cues are prepared looks. GO (Space in the Show view) fades to the next one. A cue never \
    moves a surface; surfaces a cue does not list keep their look.";

impl App {
    /// The docked Cues panel.
    pub fn cues_dock(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0, BG_1);
        ui.painter().vline(rect.left() + 0.5, rect.y_range(), Stroke::new(STROKE_HAIRLINE, LINE));
        let inner = rect.shrink2(Vec2::new(PANEL_PADDING, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            egui::ScrollArea::vertical().id_salt("cues-dock").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(inner.width());
                self.cues_section(ui);
                ui.add_space(PANEL_PADDING);
            });
        });
    }

    pub fn cues_section(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            widgets::overline(ui, "Cues").on_hover_text(TIP);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::icon_button(ui, 24.0, icons::X, "Hide the Cues panel (View ▸ Cues Panel)").clicked() {
                    self.st.cues.panel_open = false;
                }
            });
        });
        let blind = self.st.cues.blind;
        ui.horizontal(|ui| {
            let picked =
                widgets::segmented(ui, &["Live", "Blind"], Some(usize::from(blind)), Vec2::new(56.0, CONTROL_H_SMALL));
            if let Some(i) = picked {
                self.st.cues.blind = i == 1;
            }
            let (text, color, fill) = if blind { ("BLIND", TEXT_2, BG_2) } else { ("LIVE", WARN, WARN_DIM) };
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), CONTROL_H_SMALL), Sense::hover());
            widgets::pill_label(ui.painter(), r.center(), text, caption(), color, fill);
            resp.on_hover_text(if blind {
                "Blind: clicking a cue picks it to edit its settings; the projectors do not change"
            } else {
                "Live: clicking a cue fires it on the projectors"
            });
        });
        let explain = if self.st.cues.blind {
            "A click only picks a cue; the projectors do not change."
        } else {
            "A click fires the cue on the projectors."
        };
        ui.label(RichText::new(explain).color(if self.st.cues.blind { TEXT_3 } else { WARN }).font(caption()));
        ui.add_space(GAP_4);
        ui.horizontal(|ui| {
            let shift = ui.input(|i| i.modifiers.shift);
            let record = ui.add_sized(BUTTON, egui::Button::new("Record"));
            if record
                .on_hover_text(menus::tip(
                    "A new cue from every surface's look (Shift: selected only)",
                    Action::CueRecord(false),
                ))
                .clicked()
            {
                self.run_action(ui.ctx(), Action::CueRecord(shift));
            }
            let has = self.st.cues.selected.is_some_and(|id| self.st.project.cues.get(id).is_some());
            let update = ui.add_enabled_ui(has, |ui| ui.add_sized(BUTTON, egui::Button::new("Update"))).inner;
            if update.on_hover_text("Record the looks into the picked cue (Shift: selected surfaces only)").clicked() {
                self.run_action(ui.ctx(), Action::CueUpdate(shift));
            }
            let go = ui.add_enabled_ui(!self.st.project.cues.is_empty(), |ui| {
                ui.add_sized(BUTTON, egui::Button::new(RichText::new("GO").color(ACCENT).strong()))
            });
            if go.inner.on_hover_text(menus::tip("The next cue, on the projectors", Action::CueGo)).clicked() {
                self.run_action(ui.ctx(), Action::CueGo);
            }
        });
        ui.add_space(GAP_8);
        if self.st.project.cues.is_empty() {
            ui.label(RichText::new("No cues yet. Set up the looks, then Record.").color(TEXT_2));
            return;
        }
        self.cue_list(ui);
        if let Some(id) = self.st.cues.selected.filter(|id| self.st.project.cues.get(*id).is_some()) {
            ui.add_space(GAP_8);
            self.cue_settings(ui, id);
        }
    }

    fn cue_list(&mut self, ui: &mut egui::Ui) {
        let cues = self.st.project.cues.cues.clone();
        let mut fire = None;
        let mut drop = None;
        egui::ScrollArea::vertical()
            .id_salt("cue-list")
            .max_height(LIST_ROW_H * MAX_ROWS)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let top = ui.cursor().top();
                for (i, c) in cues.iter().enumerate() {
                    let resp = self.cue_row(ui, c);
                    if resp.clicked() {
                        self.st.cues.selected = Some(c.id);
                        if !self.st.cues.blind {
                            fire = Some(c.id);
                        }
                    }
                    if resp.dragged() {
                        if let Some(p) = ui.ctx().pointer_interact_pos() {
                            let to = (((p.y - top) / LIST_ROW_H) + 0.5).floor().max(0.0) as usize;
                            let y = top + to.min(cues.len()) as f32 * LIST_ROW_H;
                            ui.painter().hline(resp.rect.x_range(), y, Stroke::new(2.0, ACCENT));
                        }
                    }
                    if resp.drag_stopped() {
                        if let Some(p) = ui.ctx().pointer_interact_pos() {
                            let to = (((p.y - top) / LIST_ROW_H) + 0.5).floor().max(0.0) as usize;
                            let to = if to > i { to - 1 } else { to };
                            if to != i {
                                drop = Some((c.id, to));
                            }
                        }
                    }
                    egui::Popup::context_menu(&resp).show(|ui| {
                        if ui.button("Fire now").clicked() {
                            fire = Some(c.id);
                        }
                        if ui.button("Update from every surface").clicked() {
                            self.st.update_cue(c.id, false);
                        }
                        if ui.button("Duplicate").clicked() {
                            self.st.duplicate_cue(c.id);
                        }
                        if ui.button(RichText::new("Delete").color(DANGER)).clicked() {
                            self.st.delete_cue(c.id);
                        }
                    });
                }
            });
        if let Some((id, to)) = drop {
            self.st.move_cue(id, to);
        }
        if let Some(id) = fire {
            let _ = self.st.cue_fire(id);
        }
    }

    fn cue_row(&mut self, ui: &mut egui::Ui, c: &Cue) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LIST_ROW_H), Sense::click_and_drag());
        let current = self.st.cues.player.current == Some(c.id);
        let picked = self.st.cues.selected == Some(c.id);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, picked, format!("Cue {}", format_number(c.number)))
        });
        let p = ui.painter();
        if picked {
            p.rect_filled(rect, RADIUS_CONTROL, BG_3);
        } else if resp.hovered() {
            p.rect_filled(rect, RADIUS_CONTROL, BG_2);
        }
        if current {
            let bar = Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height()));
            p.rect_filled(bar, 0, ACCENT);
            let tip = Pos2::new(rect.left() + 12.0, rect.center().y);
            let tri = vec![tip + Vec2::new(-4.0, -5.0), tip + Vec2::new(4.0, 0.0), tip + Vec2::new(-4.0, 5.0)];
            p.add(egui::Shape::convex_polygon(tri, ACCENT, Stroke::NONE));
        }
        let number_color = if current { ACCENT } else { TEXT_2 };
        p.text(
            Pos2::new(rect.left() + 22.0, rect.center().y),
            Align2::LEFT_CENTER,
            format_number(c.number),
            mono(),
            number_color,
        );
        let mut right = format!("{:.1}s", c.fade.as_secs_f32());
        if let Some(f) = c.follow {
            right = format!("{right} → {:.0}s", f.as_secs_f32());
        }
        if c.blackout {
            right = format!("black · {right}");
        }
        let right_galley = p.layout_no_wrap(right, caption(), TEXT_3);
        let right_x = rect.right() - GAP_8 - right_galley.size().x;
        p.galley(Pos2::new(right_x, rect.center().y - right_galley.size().y / 2.0), right_galley, TEXT_3);
        let clip =
            Rect::from_min_max(Pos2::new(rect.left() + 64.0, rect.top()), Pos2::new(right_x - GAP_8, rect.bottom()));
        let name = if c.name.trim().is_empty() { "(no name)".to_string() } else { c.name.clone() };
        let color = if c.name.trim().is_empty() { TEXT_3 } else { TEXT_1 };
        p.with_clip_rect(clip).text(Pos2::new(clip.left(), rect.center().y), Align2::LEFT_CENTER, name, body(), color);
        if let Some(progress) = self.st.cues.player.fade_progress(self.st.cues.now).filter(|_| current) {
            let line =
                Rect::from_min_size(rect.left_bottom() - Vec2::new(0.0, 3.0), Vec2::new(rect.width() * progress, 3.0));
            p.rect_filled(line, 0, ACCENT);
        }
        resp.on_hover_text(if self.st.cues.blind {
            "Click: pick · drag: reorder"
        } else {
            "Click: fire on the projectors (LIVE) · drag: reorder · right-click: more"
        })
    }

    /// The picked cue: number, name, fade, follow, fade to black, notes, on-enter commands.
    fn cue_settings(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(cue) = self.st.project.cues.get(id).cloned() else { return };
        let draft_id = egui::Id::unique("cue-draft");
        let mut draft: CueDraft = ui.data(|d| d.get_temp(draft_id)).unwrap_or_default();
        let editing = ui.memory(|m| m.focused().is_some());
        if draft.id != Some(id) || (!editing && draft != CueDraft::of(&cue)) {
            draft = CueDraft::of(&cue);
        }
        widgets::hairline(ui, GAP_8);
        ui.label(
            RichText::new(format!("{} · {} surfaces", cue.label(), cue.looks.len())).color(TEXT_2).font(caption()),
        );
        let mut commit = false;
        ui.horizontal(|ui| {
            let n = ui.add(
                egui::TextEdit::singleline(&mut draft.number).desired_width(56.0).font(egui::TextStyle::Monospace),
            );
            commit |= n.lost_focus();
            let name =
                ui.add(egui::TextEdit::singleline(&mut draft.name).hint_text("Name").desired_width(f32::INFINITY));
            commit |= name.lost_focus();
        });
        let pointer = ui.input(|i| i.pointer.any_down());
        let mut fade = cue.fade.as_secs_f32();
        let slider = egui::Slider::new(&mut fade, 0.0..=FADE_MAX).suffix(" s").max_decimals(1);
        if widgets::slider_row(ui, "Fade", slider).changed() {
            self.st.edit_cue_gesture(id, pointer, |c| c.fade = std::time::Duration::from_secs_f32(fade));
        }
        let mut follows = cue.follow.is_some();
        let mut follow = cue.follow.map_or(5.0, |f| f.as_secs_f32());
        ui.horizontal(|ui| {
            if ui.checkbox(&mut follows, "Go on by itself after").changed() {
                self.st.edit_cue(id, |c| c.follow = follows.then(|| std::time::Duration::from_secs_f32(follow)));
            }
        });
        if follows {
            let slider =
                egui::Slider::new(&mut follow, 0.0..=FOLLOW_MAX).logarithmic(true).suffix(" s").max_decimals(1);
            if widgets::slider_row(ui, "Follow", slider).changed() {
                self.st.edit_cue_gesture(id, pointer, |c| c.follow = Some(std::time::Duration::from_secs_f32(follow)));
            }
        }
        let mut black = cue.blackout;
        if ui.checkbox(&mut black, "Fade the projectors to black").changed() {
            self.st.edit_cue(id, |c| c.blackout = black);
        }
        ui.label(RichText::new("Notes (shown in the Show view)").color(TEXT_3).font(caption()));
        commit |= ui
            .add(egui::TextEdit::multiline(&mut draft.notes).desired_rows(2).desired_width(f32::INFINITY))
            .lost_focus();
        ui.label(RichText::new("On enter: commands, one per line (e.g. blackout off)").color(TEXT_3).font(caption()));
        let on_enter = egui::TextEdit::multiline(&mut draft.on_enter)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .font(egui::TextStyle::Monospace);
        commit |= ui.add(on_enter).lost_focus();
        ui.horizontal(|ui| {
            if ui.add_sized(BUTTON, egui::Button::new("Duplicate")).clicked() {
                self.st.duplicate_cue(id);
            }
            if ui.add_sized(BUTTON, egui::Button::new(RichText::new("Delete").color(DANGER))).clicked() {
                self.st.delete_cue(id);
            }
        });
        if commit {
            self.commit_draft(&cue, &draft);
            draft = self.st.project.cues.get(id).map(CueDraft::of).unwrap_or_default();
        }
        ui.data_mut(|d| d.insert_temp(draft_id, draft));
    }

    fn commit_draft(&mut self, cue: &Cue, d: &CueDraft) {
        let lines: Vec<String> =
            d.on_enter.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
        let (name, notes) = (d.name.trim().to_string(), d.notes.clone());
        if name != cue.name || notes != cue.notes || lines != cue.on_enter {
            self.st.edit_cue(cue.id, |c| {
                c.name = name;
                c.notes = notes;
                c.on_enter = lines;
            });
        }
        match parse_number(&d.number) {
            Ok(n) if (n - cue.number).abs() > f32::EPSILON => {
                if self.st.renumber_cue(cue.id, n) {
                    self.st.status = format!("Renumbered to cue {}", format_number(n));
                }
            }
            Ok(_) => {}
            Err(e) => self.st.status = format!("Can't renumber: {e}"),
        }
    }
}
