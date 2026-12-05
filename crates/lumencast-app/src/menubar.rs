//! The menu bar, built from the action registry. On macOS it is the native menu bar
//! (`native_menu.rs`); on Windows and Linux it is drawn at the top left of the editor's top bar
//! (File Edit Surface View Output Window Help), with Ctrl shortcuts, Alt mnemonics (Alt+F opens
//! File), Exit instead of Quit and Settings under Edit. Items show their shortcut, are greyed
//! out when they do not apply (Paste with nothing copied, every editing item in the locked
//! Show view, which keeps only Blackout, Unlock, Quit, Help and window items) and carry a check
//! mark for switches (Guides, Advanced, Reduce Motion).
//!
//! While a text field has the keyboard, Cut, Copy, Paste, Select All, Undo and Redo from the
//! menu act on its text ([`route`]); the other editing items wait until typing is done.

use eframe::egui::{self, Event, Key, Modifiers};

use crate::actions::{allowed_in_show, entry, Action, Entry, MenuId, Sub, MAC, REGISTRY};
use crate::actions_run::SAMPLES;
use crate::app::App;
use crate::prefs::GuideSize;
use crate::state::View;
use crate::theme::*;

/// How the menu bar is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuStyle {
    /// The macOS menu bar at the top of the screen.
    Native,
    /// Menus at the top left of the top bar (Windows, Linux; tests can pick it anywhere).
    InWindow,
}

impl Default for MenuStyle {
    fn default() -> Self {
        if MAC {
            MenuStyle::Native
        } else {
            MenuStyle::InWindow
        }
    }
}

/// What the menus depend on, read once per frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuState {
    pub locked: bool,
    pub typing: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub saved_file: bool,
    pub dirty: bool,
    pub selected: bool,
    pub surfaces: bool,
    pub movable: bool,
    pub quads: bool,
    /// Every selected surface is a mask (Make Normal Surface instead of Make Mask).
    pub masks: bool,
    pub copied: bool,
    pub look_copied: bool,
    /// The system clipboard holds surfaces copied by another Lumencast window (macOS).
    pub pasteboard: bool,
    pub guides: bool,
    pub advanced: bool,
    pub reduce_motion: bool,
    pub guide_size: GuideSize,
    pub view: Option<usize>,
    pub can_add_projector: bool,
    /// The project has a venue scan.
    pub scan: bool,
    pub recent: Vec<String>,
    pub outputs: Vec<(u32, String)>,
    /// The Cues panel is open.
    pub cues_panel: bool,
    pub cameras_panel: bool,
    /// A cue is picked in the Cues panel (or has gone): Update has a cue to update.
    pub cue_picked: bool,
}

impl MenuState {
    pub fn of(app: &App, typing: bool) -> Self {
        let st = &app.st;
        let sel = st.selected_surfaces();
        Self {
            locked: st.locked(),
            typing,
            can_undo: st.can_undo(),
            can_redo: st.can_redo(),
            saved_file: st.path.is_some(),
            dirty: st.dirty,
            selected: !sel.is_empty(),
            surfaces: !st.current().surfaces.is_empty(),
            movable: !st.movable().is_empty(),
            quads: sel.iter().any(|s| !s.locked && matches!(s.shape, lumencast_core::Shape::Quad { .. })),
            masks: !sel.is_empty() && sel.iter().all(|s| s.is_mask()),
            copied: !st.clipboard.surfaces.is_empty(),
            look_copied: st.clipboard.look.is_some(),
            pasteboard: false,
            guides: st.guides,
            advanced: st.advanced,
            reduce_motion: app.prefs.reduce_motion,
            guide_size: app.prefs.guide_size,
            view: Some(match st.view {
                View::Map => 0,
                View::Room => 1,
                View::Show => 2,
            }),
            can_add_projector: st.project.projectors.len() < lumencast_core::project::MAX_PROJECTORS,
            scan: st.project.space.scan.is_some(),
            recent: app.prefs.recent_list().iter().map(|p| crate::project_io::file_name(p)).collect(),
            outputs: st.project.projectors.iter().map(|p| (p.id, format!("P{}  {}", p.id, p.name))).collect(),
            cues_panel: st.cues.panel_open,
            cameras_panel: app.ui.cameras.open,
            cue_picked: st.cues.selected.or(st.cues.player.current).is_some_and(|id| st.project.cues.get(id).is_some()),
        }
    }
}

/// Text editing actions: while typing, the menu sends these to the text field.
fn text_events(action: Action, paste: impl FnOnce() -> Option<String>) -> Option<Vec<Event>> {
    let key = |key: Key, modifiers: Modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    Some(match action {
        Action::Copy => vec![Event::Copy],
        Action::Cut => vec![Event::Cut],
        Action::Paste => vec![Event::Paste(paste()?)],
        Action::SelectAll => vec![key(Key::A, Modifiers::COMMAND)],
        Action::Undo => vec![key(Key::Z, Modifiers::COMMAND)],
        Action::Redo => vec![key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)],
        _ => return None,
    })
}

/// Where a menu command goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    /// To the text field that has the keyboard, as these input events.
    Text(Vec<Event>),
    /// To `App::run_action`.
    Run,
    /// Nowhere: an editing item while typing.
    Ignore,
}

/// Routes a menu command: while typing, text editing goes to the text field and the other
/// editing items (Edit and Surface menus) are ignored, like their keys.
pub fn route(action: Action, typing: bool, paste: impl FnOnce() -> Option<String>) -> Route {
    if !typing {
        return Route::Run;
    }
    if let Some(events) = text_events(action, paste) {
        return Route::Text(events);
    }
    let editing = crate::actions::entry_of(action)
        .and_then(|e| e.slot(MAC))
        .is_some_and(|(m, _)| matches!(m, MenuId::Edit | MenuId::Surface) && action != Action::Settings);
    if editing {
        Route::Ignore
    } else {
        Route::Run
    }
}

/// Whether a menu item can be chosen now.
pub fn enabled(action: Action, s: &MenuState) -> bool {
    if s.locked && !allowed_in_show(action) {
        return false;
    }
    let text = s.typing && text_events(action, || Some(String::new())).is_some();
    match action {
        Action::Undo => s.can_undo || text,
        Action::Redo => s.can_redo || text,
        Action::Cut | Action::Copy => s.selected || text,
        Action::Paste => s.copied || s.pasteboard || text,
        Action::SelectAll | Action::Invert => s.surfaces || text,
        Action::SelectNone | Action::Duplicate | Action::Delete | Action::CopyLook | Action::Rename => s.selected,
        Action::ToggleHidden
        | Action::ToggleLocked
        | Action::ToggleMask
        | Action::Order(_)
        | Action::SelectSameSource => s.selected,
        Action::PasteLook => s.selected && s.look_copied,
        Action::FitToRaster => s.movable,
        Action::ConvertToPolygon => s.quads,
        Action::Revert => s.saved_file && s.dirty,
        Action::Tool(_) => s.view == Some(0),
        Action::ZoomToFit => s.view == Some(1),
        Action::Unlock | Action::UnlockKey => s.locked,
        Action::AddProjector => s.can_add_projector,
        Action::AlignScan => s.scan,
        Action::CueUpdate(_) => s.cue_picked,
        _ => true,
    }
}

/// The check mark of a switch item, if it is one.
pub fn checked(action: Action, s: &MenuState) -> Option<bool> {
    Some(match action {
        Action::ToggleGuides => s.guides,
        Action::ToggleAdvanced => s.advanced,
        Action::ToggleReduceMotion => s.reduce_motion,
        Action::GuideSize(size) => s.guide_size == size,
        Action::View(i) => s.view == Some(i),
        Action::ToggleCuesPanel => s.cues_panel,
        Action::ToggleCamerasPanel => s.cameras_panel,
        _ => return None,
    })
}

/// True if a switch item shows its other label now (Make Normal Surface once every selected surface
/// is a mask).
pub fn flipped(action: Action, s: &MenuState) -> bool {
    action == Action::ToggleMask && s.masks
}

/// An item's label on this platform for `s`.
pub fn label(e: &Entry, s: &MenuState, mac: bool) -> &'static str {
    match (e.flip_label, e.action) {
        (Some(other), Some(a)) if flipped(a, s) => other,
        _ => e.label_for(mac),
    }
}

/// The entries of a menu on this platform, in sections.
pub fn sections(menu: MenuId, mac: bool) -> Vec<Vec<&'static Entry>> {
    let mut items: Vec<(u8, usize, &Entry)> = REGISTRY
        .iter()
        .enumerate()
        .filter_map(|(i, e)| e.slot(mac).filter(|(m, _)| *m == menu).map(|(_, sec)| (sec, i, e)))
        .collect();
    items.sort_by_key(|(sec, i, _)| (*sec, *i));
    let mut out: Vec<Vec<&Entry>> = Vec::new();
    let mut last = None;
    for (sec, _, e) in items {
        if last != Some(sec) {
            out.push(Vec::new());
            last = Some(sec);
        }
        if let Some(section) = out.last_mut() {
            section.push(e);
        }
    }
    out
}

/// The items of a submenu: (label, action).
pub fn sub_items(sub: Sub, s: &MenuState) -> Vec<(String, Action)> {
    match sub {
        Sub::Recent => s.recent.iter().enumerate().map(|(i, name)| (name.clone(), Action::OpenRecent(i))).collect(),
        Sub::Samples => SAMPLES.iter().enumerate().map(|(i, n)| (n.to_string(), Action::OpenSample(i))).collect(),
        Sub::GuideSize => GuideSize::ALL.iter().map(|g| (g.label().to_string(), Action::GuideSize(*g))).collect(),
        Sub::Outputs => s.outputs.iter().map(|(id, name)| (name.clone(), Action::FocusOutput(*id))).collect(),
        Sub::System => Vec::new(),
    }
}

/// A menu title with its mnemonic letter underlined while Alt is held.
fn title(menu: MenuId, underline: bool) -> egui::WidgetText {
    let text = menu.title();
    let mut job = egui::text::LayoutJob::default();
    let format = |u: bool| egui::TextFormat {
        font_id: button(),
        color: TEXT_1,
        underline: if u { egui::Stroke::new(1.0, TEXT_1) } else { egui::Stroke::NONE },
        ..Default::default()
    };
    let (first, rest) = text.split_at(1);
    job.append(first, 0.0, format(underline));
    job.append(rest, 0.0, format(false));
    job.into()
}

fn item(ui: &mut egui::Ui, e: &Entry, s: &MenuState) -> Option<Action> {
    let action = e.action?;
    let mark = match checked(action, s) {
        Some(true) => format!("{} ", crate::icons::CHECK),
        Some(false) => "    ".into(),
        None => String::new(),
    };
    let label = format!("{mark}{}", label(e, s, false));
    let button = egui::Button::new(label).shortcut_text(crate::keys::shortcut_text(action));
    ui.add_enabled(enabled(action, s), button).clicked().then_some(action)
}

fn submenu(ui: &mut egui::Ui, e: &Entry, sub: Sub, s: &MenuState) -> Option<Action> {
    let items = sub_items(sub, s);
    let mut chosen = None;
    ui.add_enabled_ui(!items.is_empty() && (!s.locked || e.in_show), |ui| {
        ui.menu_button(e.label_for(false), |ui| {
            for (label, action) in items {
                let mark = match checked(action, s) {
                    Some(true) => format!("{} ", crate::icons::CHECK),
                    Some(false) => "    ".into(),
                    None => String::new(),
                };
                if ui.add_enabled(enabled(action, s), egui::Button::new(format!("{mark}{label}"))).clicked() {
                    chosen = Some(action);
                }
            }
        });
    });
    chosen
}

impl App {
    /// The in-window menu bar (Windows, Linux) in `rect` at the top left of the top bar.
    pub fn in_window_menu_bar(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let state = MenuState::of(self, ui.ctx().egui_wants_keyboard_input());
        let typing = state.typing;
        let alt = ui.input(|i| i.modifiers.alt && !i.modifiers.command);
        let mut chosen = None;
        let mut opened = None;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // egui's menu style shrinks the padding to 2 px; keep the GAP_8 `bar_width` reserves.
                let style = |s: &mut egui::Style| {
                    egui::containers::menu::menu_style(s);
                    s.spacing.button_padding = egui::vec2(GAP_8, GAP_4);
                };
                egui::MenuBar::new().style(style).ui(ui, |ui| {
                    for menu in MenuId::BAR {
                        let button = egui::Button::new(title(menu, alt)).frame_when_inactive(false);
                        let (resp, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
                            ui.set_min_width(240.0);
                            for (i, section) in sections(menu, false).iter().enumerate() {
                                if i > 0 {
                                    ui.separator();
                                }
                                for e in section {
                                    let picked = match e.sub {
                                        Some(sub) => submenu(ui, e, sub, &state),
                                        None => item(ui, e, &state),
                                    };
                                    chosen = chosen.or(picked);
                                }
                            }
                        });
                        // Alt+F opens File, and so on (not while typing).
                        let pressed = menu
                            .mnemonic()
                            .is_some_and(|k| !typing && ui.input_mut(|i| i.consume_key(Modifiers::ALT, k)));
                        if pressed {
                            opened = Some(egui::Popup::menu(&resp).get_id());
                        }
                    }
                });
            },
        );
        if let Some(id) = opened {
            egui::Popup::open_id(ui.ctx(), id);
        }
        if let Some(action) = chosen {
            self.run_action(ui.ctx(), action);
        }
    }

    /// A command from the native menu bar: to the text being typed, or to `run_action`.
    pub fn menu_command(&mut self, ctx: &egui::Context, action: Action, paste: Option<String>) {
        match route(action, ctx.egui_wants_keyboard_input(), || paste) {
            Route::Text(events) => ctx.input_mut(|i| i.events.extend(events)),
            Route::Run => self.run_action(ctx, action),
            Route::Ignore => {}
        }
    }
}

/// The width the in-window menu bar takes (its titles at the menu font plus padding).
pub fn bar_width(ctx: &egui::Context) -> f32 {
    MenuId::BAR
        .iter()
        .map(|m| ctx.fonts_mut(|f| f.layout_no_wrap(m.title().into(), button(), TEXT_1).size().x) + 2.0 * GAP_8)
        .sum()
}

/// The registry entry of an action id (for the native menu's events).
pub fn action_of_id(id: &str, s: &MenuState) -> Option<Action> {
    if let Some(e) = entry(id) {
        return e.action;
    }
    let (kind, rest) = id.split_once(':')?;
    let sub = match kind {
        "recent" => Sub::Recent,
        "sample" => Sub::Samples,
        "size" => Sub::GuideSize,
        "output" => Sub::Outputs,
        _ => return None,
    };
    let i: usize = rest.parse().ok()?;
    sub_items(sub, s).get(i).map(|(_, a)| *a)
}

#[cfg(test)]
#[path = "menubar_tests.rs"]
mod tests;
