//! Right-click menus and the selection shortcuts. Every menu item, key and button that edits the
//! selection becomes an [`Action`]; [`App::run_action`] carries it out, so a menu item and its
//! shortcut can never behave differently. Menus open beside the pointer (never over the point
//! that was clicked when there is room), close on Esc or a click elsewhere, and are keyboard
//! navigable (arrows, Enter).
//!
//! Shortcuts (Cmd on macOS, Ctrl elsewhere; never while typing):
//!
//! | Key | Action |
//! |---|---|
//! | Cmd+A / Cmd+Shift+A, Esc | select all on this projector / select none |
//! | Cmd+Shift+I | invert the selection |
//! | Cmd+D, Delete / Backspace | duplicate / delete the selection |
//! | Cmd+C / Cmd+V | copy / paste surfaces (each paste 10 px further) |
//! | Cmd+Alt+C / Cmd+Alt+V | copy / paste just the look |
//! | H / L | hide or show / lock or unlock the selection |
//! | `]` `[` / Shift+`]` Shift+`[` | bring forward, send backward / to front, to back |

use eframe::egui::{self, Event, Key, Modifiers};
use glam::Vec2;

use crate::app::App;
use crate::edit::{Clipboard, Order};
pub use crate::menu_items::{items_for, show_items, surface_items};
use crate::state::Tool;
use crate::toasts::Toast;
use crate::topbar::LOCKED_REASON;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Rename,
    Duplicate,
    Delete,
    Copy,
    /// Copy, then delete (Cmd/Ctrl+X).
    Cut,
    Paste,
    CopyLook,
    PasteLook,
    ToggleHidden,
    ToggleLocked,
    /// Make mask / Make content.
    ToggleMask,
    Order(Order),
    SelectSameSource,
    SelectAll,
    SelectNone,
    Invert,
    FitToRaster,
    ConvertToPolygon,
    ResetPoint(u32, usize),
    DeletePoint(u32, usize),
    InsertPointAfter(u32, usize),
    SelectAllPoints,
    /// A new rectangle centred here (0..1), or full size.
    NewRect(Option<Vec2>),
    ToggleGuides,
    /// Select every surface of this projector (Room view, right-click on a lens).
    SelectProjector(u32),
    Identify(u32),
    BlackoutProjector(u32),
    ProjectorSettings(u32),
    Blackout,
    Unlock,
}

/// What a right-click landed on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuTarget {
    Surface(u32),
    Point(u32, usize),
    /// Empty raster at this 0..1 position.
    Empty(Vec2),
    /// Empty space in the 3D room.
    RoomEmpty,
    Projector(u32),
}

/// A shortcut: modifiers that must match exactly, and the key (or its shifted alternative).
#[derive(Clone, Copy)]
struct Shortcut {
    cmd: bool,
    shift: bool,
    alt: bool,
    key: Key,
    alt_key: Option<Key>,
}

const fn sc(cmd: bool, shift: bool, alt: bool, key: Key) -> Shortcut {
    Shortcut { cmd, shift, alt, key, alt_key: None }
}

/// The keys of every selection shortcut, in the order they are checked.
const SHORTCUTS: [(Action, Shortcut); 17] = [
    (Action::SelectAll, sc(true, false, false, Key::A)),
    (Action::SelectNone, sc(true, true, false, Key::A)),
    (Action::Invert, sc(true, true, false, Key::I)),
    (Action::Duplicate, sc(true, false, false, Key::D)),
    (Action::Delete, sc(false, false, false, Key::Delete)),
    (Action::Delete, sc(false, false, false, Key::Backspace)),
    (Action::Copy, sc(true, false, false, Key::C)),
    (Action::Cut, sc(true, false, false, Key::X)),
    (Action::Paste, sc(true, false, false, Key::V)),
    (Action::CopyLook, sc(true, false, true, Key::C)),
    (Action::PasteLook, sc(true, false, true, Key::V)),
    (Action::ToggleHidden, sc(false, false, false, Key::H)),
    (Action::ToggleLocked, sc(false, false, false, Key::L)),
    (Action::Order(Order::Forward), sc(false, false, false, Key::CloseBracket)),
    (Action::Order(Order::Backward), sc(false, false, false, Key::OpenBracket)),
    (
        Action::Order(Order::Front),
        Shortcut { alt_key: Some(Key::CloseCurlyBracket), ..sc(false, true, false, Key::CloseBracket) },
    ),
    (
        Action::Order(Order::Back),
        Shortcut { alt_key: Some(Key::OpenCurlyBracket), ..sc(false, true, false, Key::OpenBracket) },
    ),
];

fn modifiers_of(s: &Shortcut) -> Modifiers {
    let mut m = Modifiers::NONE;
    if s.cmd {
        m |= Modifiers::COMMAND;
    }
    if s.shift {
        m |= Modifiers::SHIFT;
    }
    if s.alt {
        m |= Modifiers::ALT;
    }
    m
}

impl Shortcut {
    fn matches(&self, key: Key, modifiers: Modifiers) -> bool {
        let pattern = modifiers_of(self);
        // A shifted bracket may arrive as `{` with or without Shift reported.
        let curly = self.alt_key == Some(key) && modifiers.matches_logically(Modifiers::NONE) && !modifiers.command;
        (self.key == key && modifiers.matches_exact(pattern)) || curly
    }

    fn label(&self) -> String {
        // Spelled out: none of the bundled fonts has ⌫.
        let key = match self.key {
            Key::Delete | Key::Backspace => "Delete".to_string(),
            k => k.symbol_or_name().to_string(),
        };
        if cfg!(target_os = "macos") {
            let mut out = String::new();
            for (on, sym) in [(self.alt, "⌥"), (self.shift, "⇧"), (self.cmd, "⌘")] {
                if on {
                    out.push_str(sym);
                }
            }
            out + &key
        } else {
            let mut out = String::new();
            for (on, name) in [(self.cmd, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
                if on {
                    out.push_str(name);
                }
            }
            out + &key
        }
    }
}

/// The shortcut text shown beside an action in menus and tooltips (empty if it has none).
pub fn shortcut(action: Action) -> String {
    SHORTCUTS.iter().find(|(a, _)| *a == action).map(|(_, s)| s.label()).unwrap_or_default()
}

/// `label (shortcut)` for tooltips.
pub fn tip(label: &str, action: Action) -> String {
    match shortcut(action) {
        s if s.is_empty() => label.to_string(),
        s => format!("{label} ({s})"),
    }
}

/// Takes the selection shortcuts out of this frame's input. Copy and paste also arrive as
/// clipboard events (that is how the OS delivers Cmd/Ctrl+C and V); pasted text written by
/// another Lumencast window replaces the clipboard first.
pub fn pressed(input: &mut egui::InputState, clipboard: &mut Clipboard) -> Vec<Action> {
    let mut out = Vec::new();
    input.events.retain(|e| {
        let action = match e {
            Event::Copy => Some(Action::Copy),
            Event::Cut => Some(Action::Cut),
            Event::Paste(text) => {
                if let Some(clip) = Clipboard::from_text(text) {
                    clipboard.adopt(clip);
                }
                Some(Action::Paste)
            }
            Event::Key { key, pressed: true, modifiers, .. } => {
                SHORTCUTS.iter().find(|(_, s)| s.matches(*key, *modifiers)).map(|(a, _)| *a)
            }
            _ => None,
        };
        out.extend(action);
        action.is_none()
    });
    out
}

impl App {
    /// Carries out one action from a menu, a key or a button.
    pub fn run_action(&mut self, ctx: &egui::Context, action: Action) {
        let st = &mut self.st;
        if st.locked() && !matches!(action, Action::Blackout | Action::Unlock) {
            st.status = LOCKED_REASON.into();
            return;
        }
        match action {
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
            Action::ToggleHidden => st.toggle_hidden(),
            Action::ToggleLocked => st.toggle_locked(),
            Action::ToggleMask => st.toggle_mask(),
            Action::Order(o) => st.reorder(o),
            Action::SelectSameSource => st.select_same_source(),
            Action::SelectAll => st.select_all(),
            Action::SelectNone => st.deselect_all(),
            Action::Invert => st.invert_selection(),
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
            Action::ToggleGuides => self.toggle_guides(),
            Action::SelectProjector(id) => {
                st.select_projector(id);
                st.select_all();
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
            Action::Blackout => self.toggle_blackout(),
            Action::Unlock => self.unlock(),
        }
    }

    /// Deletes the selection with an Undo toast.
    pub fn delete_selected(&mut self) {
        if let Some(text) = self.st.delete_selected() {
            self.ui.toasts.push(Toast::undo(&text, self.st.undo_depth()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::EditorState;

    fn press(key: Key, modifiers: Modifiers) -> Vec<Action> {
        let mut input = egui::InputState::default();
        input.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
        pressed(&mut input, &mut Clipboard::default())
    }

    #[test]
    fn shortcuts_match_their_modifiers_exactly() {
        let cmd = Modifiers::COMMAND;
        assert_eq!(press(Key::A, cmd), [Action::SelectAll]);
        assert_eq!(press(Key::A, cmd | Modifiers::SHIFT), [Action::SelectNone], "not Select all");
        assert_eq!(press(Key::I, cmd | Modifiers::SHIFT), [Action::Invert]);
        assert_eq!(press(Key::C, cmd | Modifiers::ALT), [Action::CopyLook], "not Copy");
        assert_eq!(press(Key::C, cmd), [Action::Copy]);
        assert_eq!(press(Key::V, cmd | Modifiers::ALT), [Action::PasteLook]);
        assert_eq!(press(Key::H, Modifiers::NONE), [Action::ToggleHidden]);
        assert!(press(Key::H, cmd).is_empty());
        assert_eq!(press(Key::L, Modifiers::NONE), [Action::ToggleLocked]);
        assert!(press(Key::L, cmd).is_empty(), "Cmd+L is Unlock, handled elsewhere");
        assert_eq!(press(Key::CloseBracket, Modifiers::NONE), [Action::Order(Order::Forward)]);
        assert_eq!(press(Key::CloseBracket, Modifiers::SHIFT), [Action::Order(Order::Front)]);
        assert_eq!(press(Key::CloseCurlyBracket, Modifiers::SHIFT), [Action::Order(Order::Front)]);
        assert_eq!(press(Key::OpenCurlyBracket, Modifiers::SHIFT), [Action::Order(Order::Back)]);
        assert_eq!(press(Key::OpenBracket, Modifiers::NONE), [Action::Order(Order::Backward)]);
        assert_eq!(press(Key::Backspace, Modifiers::NONE), [Action::Delete]);
        assert!(press(Key::I, cmd).is_empty(), "Cmd+I alone does nothing");
    }

    #[test]
    fn pasted_lumencast_text_fills_the_clipboard() {
        let mut st = EditorState::new(lumencast_core::sample::boxes_and_wall(), None);
        st.selection.set([1, 2]);
        st.copy_selected();
        let text = st.clipboard.to_text();
        let mut input = egui::InputState::default();
        input.events.push(Event::Paste(text));
        let mut clip = Clipboard::default();
        assert_eq!(pressed(&mut input, &mut clip), [Action::Paste]);
        assert_eq!(clip.surfaces.len(), 2);
        assert!(input.events.is_empty(), "the event is taken");
    }

    #[test]
    fn menus_and_tooltips_show_the_shortcut() {
        let mac = cfg!(target_os = "macos");
        assert_eq!(shortcut(Action::Invert), if mac { "⇧⌘I" } else { "Ctrl+Shift+I" });
        assert_eq!(shortcut(Action::CopyLook), if mac { "⌥⌘C" } else { "Ctrl+Alt+C" });
        assert_eq!(shortcut(Action::Order(Order::Front)), if mac { "⇧]" } else { "Shift+]" });
        assert_eq!(shortcut(Action::ToggleLocked), "L");
        assert_eq!(tip("Duplicate", Action::Duplicate), if mac { "Duplicate (⌘D)" } else { "Duplicate (Ctrl+D)" });
        assert_eq!(tip("Rename", Action::Rename), "Rename");
    }
}
