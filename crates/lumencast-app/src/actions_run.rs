//! [`App::run_action`]: carries out one action from a key, the menu bar, a right-click menu or a
//! button. The locked Show view refuses every action the registry does not mark for it.

use eframe::egui::{self, ViewportCommand};
use lumencast_core::sample;

use crate::actions::{allowed_in_show, Action};
use crate::app::App;
use crate::guide_fx::{Kind, Target};
use crate::state::{Handle, Tool, View};
use crate::topbar::LOCKED_REASON;

/// File > Open Sample.
pub const SAMPLES: [&str; 2] = ["Boxes and wall", "One wall"];

impl App {
    /// Carries out one action from a menu, a key or a button.
    pub fn run_action(&mut self, ctx: &egui::Context, action: Action) {
        if self.st.locked() && !allowed_in_show(action) {
            if action != Action::Escape {
                self.st.status = LOCKED_REASON.into();
            }
            return;
        }
        if self.file_action(ctx, action) || self.window_action(ctx, action) || self.space_action(action) {
            return;
        }
        let st = &mut self.st;
        match action {
            Action::Undo => st.undo(),
            Action::Redo => st.redo(),
            Action::Rename => {
                if let Some(s) = st.primary().and_then(|id| st.project.surface(id)) {
                    self.ui.renaming = Some((s.id, s.name.clone()));
                }
            }
            Action::Duplicate => st.duplicate_selected(),
            Action::Delete => self.delete_selected(),
            Action::Copy => {
                if st.copy_selected() {
                    ctx.copy_text(st.clipboard.to_text());
                }
            }
            Action::Cut => {
                if st.copy_selected() {
                    ctx.copy_text(st.clipboard.to_text());
                    self.delete_selected();
                }
            }
            Action::Paste => {
                st.paste();
            }
            Action::CopyLook => {
                if st.copy_look() {
                    ctx.copy_text(st.clipboard.to_text());
                }
            }
            Action::PasteLook => {
                st.paste_look();
            }
            Action::SelectAll => st.select_all(),
            Action::SelectNone => st.deselect_all(),
            Action::Invert => st.invert_selection(),
            Action::Escape => {
                // Esc lets go of the picked points first, then of the surfaces.
                if st.selection.points().is_empty() {
                    st.deselect_all();
                } else {
                    st.selection.clear_points();
                }
            }
            Action::SelectSameSource => st.select_same_source(),
            Action::ToggleHidden => st.toggle_hidden(),
            Action::ToggleLocked => st.toggle_locked(),
            Action::ToggleMask => st.toggle_mask(),
            Action::Order(o) => st.reorder(o),
            Action::FitToRaster => st.fit_to_raster(),
            Action::ConvertToPolygon => st.convert_to_polygon(),
            Action::ResetPoint(id, i) => st.reset_point(id, i),
            Action::DeletePoint(id, i) => st.delete_point(id, i),
            Action::InsertPointAfter(id, i) => st.insert_point_after(id, i),
            Action::SelectAllPoints => st.select_all_points(),
            Action::NewRect(at) => {
                st.new_rect(at);
                st.tool = Tool::Select;
            }
            Action::Tool(t) => {
                if st.view == View::Map {
                    st.tool = t;
                }
            }
            Action::NextHandle | Action::PrevHandle => {
                // Tab never moves the keyboard focus here, so it never lands on a button by surprise.
                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                if let Some(Handle::Point(i)) = st.cycle_handle(action == Action::NextHandle) {
                    self.canvas.set_corner(i);
                }
            }
            Action::Nudge { dx, dy, big } => self.nudge(dx, dy, big),
            Action::PenFinish => self.canvas.finish_pen(st),
            Action::PenUndo => {
                self.canvas.pen.pop();
            }
            Action::PenCancel => {
                self.canvas.pen.clear();
                st.status = "Drawing cancelled".into();
            }
            Action::View(i) => self.switch_view(i, self.now),
            Action::ToggleGuides => self.toggle_guides(),
            Action::ToggleAdvanced => {
                st.advanced = !st.advanced;
                self.prefs.advanced = st.advanced;
                self.prefs.save(&self.data_dir);
            }
            Action::GuideSize(size) => {
                self.prefs.guide_size = size;
                self.prefs.save(&self.data_dir);
                st.status = format!("Guide size: {}", size.label());
            }
            Action::ToggleReduceMotion => {
                self.prefs.reduce_motion = !self.prefs.reduce_motion;
                self.fx.reduce_motion = self.prefs.reduce_motion;
                self.prefs.save(&self.data_dir);
            }
            Action::ZoomToFit => {
                if st.view == View::Room {
                    self.engine.playground.camera = Default::default();
                } else {
                    st.status = "The Map view always fits the whole projector image".into();
                }
            }
            Action::AddProjector => self.add_projector(),
            Action::IdentifyCurrent => {
                let id = st.projector;
                self.run_action(ctx, Action::Identify(id));
            }
            Action::Identify(id) => {
                self.ui.identify.insert(id, self.now + crate::testcard::IDENTIFY_SECONDS);
            }
            Action::BlackoutProjector(id) => {
                if let Some(p) = st.project.projector_mut(id) {
                    p.blackout = !p.blackout;
                }
            }
            Action::ProjectorSettings(id) => {
                st.select_projector(id);
                self.ui.chip_popover = Some(id);
                self.ui.popover_opened_at = self.now;
            }
            Action::SelectProjector(id) => {
                st.select_projector(id);
                st.select_all();
            }
            Action::RevertCalibration | Action::Displays => {
                self.ui.chip_popover = Some(st.projector);
                self.ui.popover_opened_at = self.now;
                self.ui.revert_open = action == Action::RevertCalibration;
            }
            Action::Blackout => self.toggle_blackout(),
            Action::Unlock => self.unlock(),
            Action::UnlockKey => self.unlock_key_press(),
            Action::Shortcuts => self.ui.shortcuts_open = !self.ui.shortcuts_open,
            Action::CloseOverlay => self.ui.shortcuts_open = false,
            Action::UserGuide => self.open_user_guide(),
            Action::ReportProblem => self.report_problem(),
            Action::About => self.ui.about_open = true,
            Action::Settings => self.ui.settings_open = true,
            Action::CueGo => {
                let _ = st.cue_go();
            }
            Action::CueBack => {
                let _ = st.cue_back();
            }
            Action::CueRelease => {
                st.cue_release();
            }
            Action::CueJump => {
                let _ = st.cue_jump_typed();
            }
            Action::CueRecord(selected) => {
                st.record_cue(selected);
            }
            Action::ToggleCamerasPanel => {
                self.ui.cameras.open = !self.ui.cameras.open;
            }
            Action::ToggleCuesPanel => {
                st.cues.panel_open = !st.cues.panel_open;
                st.cues.panel_shown = true;
            }
            Action::CueUpdate(selected) => match st.cues.selected.or(st.cues.player.current) {
                Some(id) => st.update_cue(id, selected),
                None => st.status = "Pick a cue in the Cues list first".into(),
            },
            // Handled above, or by the output windows themselves.
            _ => {}
        }
    }

    /// File actions. Returns true if `action` was one.
    fn file_action(&mut self, ctx: &egui::Context, action: Action) -> bool {
        match action {
            Action::New => self.new_project(),
            Action::Open => self.open_dialog(),
            Action::OpenRecent(i) => {
                if let Some(path) = self.prefs.recent_list().get(i).cloned() {
                    self.open_path(path);
                }
            }
            Action::OpenSample(i) => match i {
                0 => self.open_sample(sample::boxes_and_wall(), None, false),
                _ => self.open_sample(sample::one_wall(), None, false),
            },
            Action::Save => self.save(),
            Action::SaveAs => self.save_as(),
            Action::Revert => self.reload_from_disk(),
            Action::Backups => self.ui.backups_open = true,
            Action::ImportImage => self.import_image(),
            Action::ExportSnapshot => self.export_snapshot(),
            // Closing the editor window quits; during the show it asks first (`on_close_request`).
            Action::CloseWindow | Action::Quit => {
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, ViewportCommand::Close)
            }
            _ => return false,
        }
        true
    }

    /// Window actions. Returns true if `action` was one.
    fn window_action(&mut self, ctx: &egui::Context, action: Action) -> bool {
        let root = egui::ViewportId::ROOT;
        let (fullscreen, maximized) = ctx.input(|i| (i.viewport().fullscreen, i.viewport().maximized));
        match action {
            Action::Fullscreen => {
                ctx.send_viewport_cmd_to(root, ViewportCommand::Fullscreen(!fullscreen.unwrap_or(false)))
            }
            Action::Minimize => ctx.send_viewport_cmd_to(root, ViewportCommand::Minimized(true)),
            Action::Zoom => ctx.send_viewport_cmd_to(root, ViewportCommand::Maximized(!maximized.unwrap_or(false))),
            Action::FocusOutput(id) => {
                if let Some(p) = self.st.project.projector(id) {
                    self.out.reopen(id);
                    ctx.send_viewport_cmd_to(self.out.viewport_of(p), ViewportCommand::Focus);
                }
            }
            _ => return false,
        }
        true
    }

    /// The arrows: moves the picked points (or edge), or else the selected surfaces, and flashes
    /// what moved on the projector.
    fn nudge(&mut self, dx: i8, dy: i8, big: bool) {
        let px = if big { 10.0 } else { 1.0 };
        let edge = self.st.edit_surface().zip(self.st.picked_edge());
        let points: Vec<(u32, usize)> = match self.st.edit_surface() {
            Some(id) => self.st.selected_points().into_iter().map(|i| (id, i)).collect(),
            None => Vec::new(),
        };
        let surfaces = self.st.movable();
        if points.is_empty() && surfaces.is_empty() {
            return;
        }
        if let Some(i) = self.st.nudge(f32::from(dx) * px, f32::from(dy) * px) {
            self.canvas.set_corner(i);
        }
        let now = self.now;
        match (edge, points.is_empty()) {
            (Some((id, e)), _) => self.fx.start(Target::Edge(id, e), Kind::Nudge, now),
            (None, false) => {
                points.into_iter().for_each(|(id, i)| self.fx.start(Target::Point(id, i), Kind::Nudge, now))
            }
            (None, true) => surfaces.into_iter().for_each(|id| self.fx.start(Target::Surface(id), Kind::Nudge, now)),
        }
    }

    /// Output > Add Projector, and the strip's `+ Projector`.
    pub fn add_projector(&mut self) {
        if self.st.project.projectors.len() >= lumencast_core::project::MAX_PROJECTORS {
            self.st.status = "That is as many projectors as Lumencast drives".into();
            return;
        }
        self.st.checkpoint();
        let id = self.st.project.add_projector();
        self.st.select_projector(id);
        self.st.status = format!("Added P{id}. Open its chip to choose where its image goes.");
    }
}
