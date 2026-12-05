//! Right-click menus. Every menu item, key and button becomes an [`Action`] from the action
//! registry (`actions.rs`); [`App::run_action`] carries it out, so a menu item and its shortcut
//! can never behave differently. Menus open beside the pointer (never over the point that was
//! clicked when there is room), close on Esc or a click elsewhere, and are keyboard navigable
//! (arrows, Enter). The shortcuts themselves are listed in the registry (and in the `?` overlay).

use glam::Vec2;

pub use crate::actions::Action;
use crate::app::App;
pub use crate::menu_items::{items_for, show_items, surface_items};
use crate::toasts::Toast;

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

/// The shortcut text shown beside an action in menus and tooltips (empty if it has none).
pub fn shortcut(action: Action) -> String {
    crate::keys::shortcut_text(action)
}

/// `label (shortcut)` for tooltips.
pub fn tip(label: &str, action: Action) -> String {
    match shortcut(action) {
        s if s.is_empty() => label.to_string(),
        s => format!("{label} ({s})"),
    }
}

impl App {
    /// Deletes the selection with an Undo toast.
    pub fn delete_selected(&mut self) {
        if let Some(text) = self.st.delete_selected() {
            self.ui.toasts.push(Toast::undo(&text, self.st.undo_depth()));
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{self, Event, Key, Modifiers};

    use super::*;
    use crate::edit::{Clipboard, Order};
    use crate::keys::{pressed, When};
    use crate::state::EditorState;

    fn press(key: Key, modifiers: Modifiers) -> Vec<Action> {
        let mut input = egui::InputState::default();
        input.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
        pressed(&mut input, &When::default(), &mut Clipboard::default())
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
        assert_eq!(press(Key::L, cmd), [Action::UnlockKey], "Cmd+L asks twice before unlocking");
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
        assert_eq!(pressed(&mut input, &When::default(), &mut clip), [Action::Paste]);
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
        assert_eq!(shortcut(Action::Blackout), if mac { "⌘B" } else { "Ctrl+B" }, "the menu's Blackout");
        assert_eq!(shortcut(Action::Shortcuts), if mac { "⌘?" } else { "?" }, "the native menu's ⌘?");
        assert_eq!(tip("Duplicate", Action::Duplicate), if mac { "Duplicate (⌘D)" } else { "Duplicate (Ctrl+D)" });
        assert_eq!(tip("Rename", Action::Rename), "Rename");
    }
}
