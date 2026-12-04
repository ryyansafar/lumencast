//! Keyboard shortcuts. Blackout (`B` when not typing, Cmd/Ctrl+B always) and unlock
//! (Cmd/Ctrl+L) work in every view; everything that edits is refused while the show is locked.
//! `G` switches the projector guides; in Map, Tab / Shift+Tab pick a point of the selected
//! surface for the arrow keys. The selection shortcuts (select all, invert, copy, paste, hide,
//! lock, order, …) are listed in `menus.rs`; none of them fires while a text field has the
//! keyboard or a menu is open (the menu gets the arrows, Enter and Esc).

use eframe::egui::{self, Key, Modifiers};

use crate::app::App;
use crate::menus;
use crate::state::{Tool, View};
use crate::topbar::LOCKED_REASON;

#[derive(Default)]
struct Pressed {
    undo: bool,
    redo: bool,
    save: bool,
    open: bool,
    escape: bool,
    view: Option<usize>,
    tool: Option<Tool>,
}

impl App {
    pub fn keys(&mut self, ctx: &egui::Context, now: f64) {
        let typing = ctx.egui_wants_keyboard_input();
        let (blackout, unlock) = ctx.input_mut(|i| {
            let cmd_b = i.consume_key(Modifiers::COMMAND, Key::B);
            let b = !typing && i.consume_key(Modifiers::NONE, Key::B);
            (cmd_b || b, i.consume_key(Modifiers::COMMAND, Key::L))
        });
        if blackout {
            self.toggle_blackout();
        }
        if unlock {
            self.unlock();
        }
        if typing {
            return;
        }
        // A menu that was open last frame keeps the keyboard (and Esc closes it, nothing else).
        let menu_open = egui::Popup::is_any_open(ctx);
        if menu_open {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::G)) {
            self.toggle_guides();
        }
        self.point_keys(ctx);
        let k = ctx.input(|i| {
            let cmd = i.modifiers.command;
            let plain = i.modifiers.is_none();
            let view = [Key::Num1, Key::Num2, Key::Num3].iter().position(|key| plain && i.key_pressed(*key));
            let tool = [(Key::V, Tool::Select), (Key::R, Tool::Rect), (Key::P, Tool::Pen), (Key::M, Tool::Mask)]
                .iter()
                .find(|(key, _)| plain && i.key_pressed(*key))
                .map(|(_, t)| *t);
            Pressed {
                undo: cmd && !i.modifiers.shift && i.key_pressed(Key::Z),
                redo: cmd && i.modifiers.shift && i.key_pressed(Key::Z),
                save: cmd && i.key_pressed(Key::S),
                open: cmd && i.key_pressed(Key::O),
                escape: plain && i.key_pressed(Key::Escape),
                view,
                tool,
            }
        });
        // While drawing, Backspace and the others belong to the pen; they are left alone.
        let selecting = !self.canvas.is_drawing()
            && (self.st.view == View::Room || (self.st.view == View::Map && self.st.tool == Tool::Select));
        let actions = if selecting || self.st.locked() {
            ctx.input_mut(|i| menus::pressed(i, &mut self.st.clipboard))
        } else {
            Vec::new()
        };
        if k.save {
            self.save();
        }
        if let Some(v) = k.view {
            self.switch_view(v, now);
        }
        if self.st.locked() {
            if k.undo || k.redo || k.open || k.tool.is_some() || !actions.is_empty() {
                self.st.status = LOCKED_REASON.into();
            }
            return;
        }
        if k.undo {
            self.st.undo();
        }
        if k.redo {
            self.st.redo();
        }
        if k.open {
            self.open_dialog();
        }
        if let Some(t) = k.tool.filter(|_| self.st.view == View::Map) {
            self.st.tool = t;
        }
        if !selecting {
            return;
        }
        if k.escape {
            // Esc lets go of the picked points first, then of the surfaces.
            if self.st.selection.points().is_empty() {
                self.st.deselect_all();
            } else {
                self.st.selection.clear_points();
            }
        }
        for action in actions {
            self.run_action(ctx, action);
        }
    }

    /// Tab / Shift+Tab pick the next / previous point of the selected surface (the arrows then
    /// nudge it). Tab no longer moves the keyboard focus here, so it never lands on a button by
    /// surprise.
    fn point_keys(&mut self, ctx: &egui::Context) {
        let editing = self.st.view == View::Map && self.st.tool == Tool::Select && !self.st.locked();
        if !editing || self.st.edit_surface().is_none() {
            return;
        }
        let (next, prev) = ctx.input_mut(|i| {
            // Shift+Tab first: the plain pattern also matches Shift.
            let prev = i.consume_key(Modifiers::SHIFT, Key::Tab);
            (i.consume_key(Modifiers::NONE, Key::Tab), prev)
        });
        if next || prev {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            if let Some(index) = self.st.cycle_point(next) {
                self.canvas.set_corner(index);
            }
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
