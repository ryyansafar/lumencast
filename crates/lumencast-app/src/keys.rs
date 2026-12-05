//! Keyboard shortcuts, dispatched from the action registry (`actions.rs`): each key press is
//! matched against [`REGISTRY`] under the scopes that are active now (typing, a menu open, the
//! view, the tool, the shortcuts overlay) and becomes an [`Action`] for `App::run_action`.
//! Blackout (⌘B) and Unlock (⌘L) work everywhere, even while typing; nothing else fires while a
//! text field has the keyboard or a menu is open (the menu gets the arrows, Enter and Esc);
//! while the shortcuts overlay is open only it and ⌘B / ⌘L get keys. The locked Show view
//! refuses every action that is not marked for it.

use eframe::egui::{self, Event, Key, Modifiers};

use crate::actions::{entry_of, Action, Scope, Shortcut, MAC, REGISTRY};
use crate::app::App;
use crate::edit::Clipboard;
use crate::state::{Tool, View};

/// What decides which keys work this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct When {
    pub typing: bool,
    pub menu_open: bool,
    pub overlay: bool,
    pub view: View,
    pub tool: Tool,
    /// The pen has points.
    pub drawing: bool,
    /// A surface's points are being edited (Tab picks them).
    pub points: bool,
    /// The canvas has the mouse, or no widget has the keyboard (the arrows nudge).
    pub arrows_free: bool,
}

impl Default for When {
    fn default() -> Self {
        Self {
            typing: false,
            menu_open: false,
            overlay: false,
            view: View::Map,
            tool: Tool::Select,
            drawing: false,
            points: false,
            arrows_free: true,
        }
    }
}

impl Scope {
    /// True if keys of this scope work in `w`.
    pub fn active(self, w: &When) -> bool {
        if w.overlay {
            return matches!(self, Scope::Always | Scope::Overlay);
        }
        let global = !w.typing && !w.menu_open;
        let adjust = w.view == View::Map && w.tool == Tool::Select;
        match self {
            Scope::Always => true,
            Scope::Global => global,
            Scope::Edit => global && w.view != View::Show,
            Scope::Show => global && w.view == View::Show,
            Scope::Select => global && !w.drawing && (adjust || w.view == View::Room || w.view == View::Show),
            Scope::Points => global && adjust && w.points,
            Scope::Nudge => global && adjust && w.arrows_free,
            Scope::Pen => global && w.view == View::Map && matches!(w.tool, Tool::Pen | Tool::Mask),
            Scope::Overlay | Scope::OutputWindow | Scope::Mouse => false,
        }
    }
}

impl Shortcut {
    pub fn modifiers(&self) -> Modifiers {
        let mut m = Modifiers::NONE;
        for (on, flag) in [(self.cmd, Modifiers::COMMAND), (self.shift, Modifiers::SHIFT), (self.alt, Modifiers::ALT)] {
            if on {
                m |= flag;
            }
        }
        if self.ctrl {
            m |= Modifiers::CTRL;
        }
        m
    }

    /// True if a press of `key` with `modifiers` is this shortcut.
    pub fn matches(&self, key: Key, modifiers: Modifiers) -> bool {
        if !self.on.here(MAC) {
            return false;
        }
        // The OS may report the shifted character itself (`}`, `?`), with or without Shift.
        let logical = self.logical == Some(key)
            && modifiers.command == self.cmd
            && modifiers.alt == self.alt
            && (!MAC || modifiers.ctrl == self.ctrl);
        (self.key == key && modifiers.matches_exact(self.modifiers())) || logical
    }

    /// The shortcut as menus show it: `⇧⌘Z` on macOS, `Ctrl+Shift+Z` elsewhere.
    pub fn label(&self, mac: bool) -> String {
        let key = match self.key {
            // Spelled out: none of the bundled fonts has ⌫.
            Key::Delete => "Delete".to_string(),
            Key::Backspace => if mac { "Delete" } else { "Backspace" }.to_string(),
            Key::Slash if self.shift => {
                return if self.cmd { format!("{}?", if mac { "⌘" } else { "Ctrl+" }) } else { "?".into() }
            }
            Key::ArrowLeft => "←".into(),
            Key::ArrowRight => "→".into(),
            Key::ArrowUp => "↑".into(),
            Key::ArrowDown => "↓".into(),
            Key::Escape => "Esc".into(),
            k => k.symbol_or_name().to_string(),
        };
        let mut out = String::new();
        if mac {
            for (on, sym) in [(self.ctrl, "⌃"), (self.alt, "⌥"), (self.shift, "⇧"), (self.cmd, "⌘")] {
                if on {
                    out.push_str(sym);
                }
            }
        } else {
            for (on, name) in [(self.cmd || self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
                if on {
                    out.push_str(name);
                }
            }
        }
        out + &key
    }
}

/// The action of a key press in `w`, if any.
pub fn action_for(key: Key, modifiers: Modifiers, w: &When) -> Option<Action> {
    REGISTRY
        .iter()
        .filter(|e| e.on.here(MAC) && e.scope.active(w))
        .find(|e| e.keys_for(MAC).any(|s| s.matches(key, modifiers)))
        .and_then(|e| e.action)
}

/// Takes this frame's shortcuts out of the input. Copy, cut and paste also arrive as clipboard
/// events (that is how the OS delivers Cmd/Ctrl+C, X and V); pasted text written by another
/// Lumencast window replaces the clipboard first.
pub fn pressed(input: &mut egui::InputState, w: &When, clipboard: &mut Clipboard) -> Vec<Action> {
    let selecting = Scope::Select.active(w);
    let mut out = Vec::new();
    input.events.retain(|e| {
        let action = match e {
            Event::Copy if selecting => Some(Action::Copy),
            Event::Cut if selecting => Some(Action::Cut),
            Event::Paste(text) if selecting => {
                if let Some(clip) = Clipboard::from_text(text) {
                    clipboard.adopt(clip);
                }
                Some(Action::Paste)
            }
            Event::Key { key, pressed: true, modifiers, repeat, .. } => {
                // Holding ⌘L counts as a hold, not as many presses (`App::unlock_key_hold`).
                action_for(*key, *modifiers, w).filter(|a| !(*repeat && *a == Action::UnlockKey))
            }
            _ => None,
        };
        out.extend(action);
        action.is_none()
    });
    out
}

/// The Show view's cue number entry: digits and a point type a cue number (it is shown on
/// screen), Enter jumps to it, Backspace removes a digit and Esc cancels. Enter, Backspace and Esc
/// are only taken while a number is shown, so Backspace can never fire a cue. Returns true when
/// Enter asked for the jump.
pub fn cue_entry(input: &mut egui::InputState, cues: &mut crate::cues::CueState) -> bool {
    let mut jump = false;
    let mut typed = false;
    input.events.retain(|e| {
        let Event::Key { key, pressed: true, modifiers, .. } = e else { return true };
        if !modifiers.is_none() {
            return true;
        }
        match key {
            _ if digit(*key).is_some() => cues.type_char(digit(*key).unwrap_or('0')),
            Key::Period => cues.type_char('.'),
            Key::Enter if !cues.typed.is_empty() => jump = true,
            Key::Backspace if !cues.typed.is_empty() => {
                cues.typed.pop();
            }
            Key::Escape if !cues.typed.is_empty() => cues.typed.clear(),
            _ => return true,
        }
        typed = true;
        false
    });
    if typed {
        // The same digits also arrive as text; nothing in the Show view takes text.
        input.events.retain(|e| !matches!(e, Event::Text(t) if t.chars().all(|c| c.is_ascii_digit() || c == '.')));
    }
    jump
}

fn digit(key: Key) -> Option<char> {
    const DIGITS: [Key; 10] =
        [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
    DIGITS.iter().position(|k| *k == key).and_then(|i| char::from_digit(i as u32, 10))
}

/// The keys of a projector's output window (Blackout, Unlock, Esc to leave the projector).
pub fn output_window_keys(input: &mut egui::InputState) -> Vec<Action> {
    let mut out = Vec::new();
    input.events.retain(|e| {
        let Event::Key { key, pressed: true, modifiers, repeat, .. } = e else { return true };
        let hit = REGISTRY
            .iter()
            .filter(|e| e.scope == Scope::OutputWindow)
            .find(|e| e.keys_for(MAC).any(|s| s.matches(*key, *modifiers)))
            .and_then(|e| e.action)
            .filter(|a| !(*repeat && *a == Action::UnlockKey));
        out.extend(hit);
        hit.is_none()
    });
    out
}

/// The shortcut text shown beside an action in menus and tooltips (empty if it has none): the
/// first key of its menu entry, else of any entry that does it.
pub fn shortcut_text(action: Action) -> String {
    let first = entry_of(action).into_iter().chain(REGISTRY.iter().filter(|e| e.action == Some(action)));
    first.flat_map(|e| e.keys_for(MAC)).next().map(|s| s.label(MAC)).unwrap_or_default()
}

impl App {
    /// What decides which keys work this frame.
    pub(crate) fn when(&self, ctx: &egui::Context) -> When {
        let nothing_focused = ctx.memory(|m| m.focused().is_none());
        When {
            typing: ctx.egui_wants_keyboard_input(),
            // A menu that was open last frame keeps the keyboard (and Esc closes it, nothing else).
            menu_open: egui::Popup::is_any_open(ctx) || self.show.quit_confirm,
            overlay: self.ui.shortcuts_open,
            view: self.st.view,
            tool: self.st.tool,
            drawing: self.canvas.is_drawing(),
            points: self.st.edit_surface().is_some(),
            arrows_free: self.canvas.hot || nothing_focused,
        }
    }

    pub fn keys(&mut self, ctx: &egui::Context) {
        let w = self.when(ctx);
        if Scope::Show.active(&w) && ctx.input_mut(|i| cue_entry(i, &mut self.st.cues)) {
            self.run_action(ctx, Action::CueJump);
        }
        let actions = ctx.input_mut(|i| pressed(i, &w, &mut self.st.clipboard));
        for action in actions {
            self.run_action(ctx, action);
        }
        let (down, dt) = ctx.input(|i| (i.key_down(Key::L) && i.modifiers.command, i.stable_dt.min(0.1)));
        let down = down || std::mem::take(&mut self.show.window_key_down);
        if self.unlock_key_hold(down, dt) {
            ctx.request_repaint();
        }
    }

    /// The "Guides on projector" switch (G, `guides on|off`).
    pub fn toggle_guides(&mut self) {
        self.st.guides = !self.st.guides;
        self.st.status = guides_status(self.st.guides).into();
    }
}

/// The status line after the guides were switched.
pub fn guides_status(on: bool) -> &'static str {
    if on {
        "Guides on projector: on (the projectors show the shape you edit)"
    } else {
        "Guides on projector: off"
    }
}
