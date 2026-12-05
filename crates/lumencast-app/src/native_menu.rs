//! The native macOS menu bar (muda), built from the action registry: Lumencast, File, Edit,
//! Surface, View, Output, Window and Help, with the system's own Hide / Hide Others / Show All,
//! Minimize, Zoom and Bring All to Front, the Window menu listing every open window and the Help
//! menu's search field. Only shortcuts with ⌘ (or ⌃) become menu key equivalents: a single-key
//! equivalent would fire while typing in a text field, so those keys stay with the editor's own
//! keyboard handling, and their menu items show the key in the title instead.
//!
//! Menu events are read each frame (`poll`); items are enabled, ticked and retitled from
//! [`MenuState`] whenever it changes.

use muda::accelerator::{Accelerator, Code, Modifiers as MudaMods};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use crate::actions::{Action, Entry, MenuId, Shortcut, Sub};
use crate::menubar::{action_of_id, checked, enabled, label, sections, sub_items, MenuState};

/// The menu bar and the items it updates.
pub struct NativeMenu {
    menu: Menu,
    items: Vec<(&'static Entry, Action, MenuItem)>,
    checks: Vec<(Action, CheckMenuItem)>,
    subs: Vec<(Sub, Submenu)>,
    state: Option<MenuState>,
}

/// The muda key code of an egui key, for the keys the registry uses with ⌘.
fn code(key: eframe::egui::Key) -> Option<Code> {
    use eframe::egui::Key as K;
    let letters = [
        (K::A, Code::KeyA),
        (K::B, Code::KeyB),
        (K::C, Code::KeyC),
        (K::D, Code::KeyD),
        (K::F, Code::KeyF),
        (K::I, Code::KeyI),
        (K::L, Code::KeyL),
        (K::M, Code::KeyM),
        (K::N, Code::KeyN),
        (K::O, Code::KeyO),
        (K::Q, Code::KeyQ),
        (K::S, Code::KeyS),
        (K::V, Code::KeyV),
        (K::W, Code::KeyW),
        (K::X, Code::KeyX),
        (K::Z, Code::KeyZ),
        (K::Num0, Code::Digit0),
        (K::Comma, Code::Comma),
        (K::Slash, Code::Slash),
    ];
    letters.iter().find(|(k, _)| *k == key).map(|(_, c)| *c)
}

/// The key equivalent of a shortcut, if it is safe as one (it has ⌘ or ⌃).
pub fn accelerator(s: &Shortcut) -> Option<Accelerator> {
    if !(s.cmd || s.ctrl) {
        return None;
    }
    let mut m = MudaMods::empty();
    for (on, flag) in
        [(s.cmd, MudaMods::META), (s.ctrl, MudaMods::CONTROL), (s.shift, MudaMods::SHIFT), (s.alt, MudaMods::ALT)]
    {
        if on {
            m |= flag;
        }
    }
    Some(Accelerator::new(m, code(s.key)?))
}

/// The item title: single-key shortcuts are shown in it (`Hide / Show (H)`), since they
/// cannot be key equivalents.
fn title(e: &Entry, s: &MenuState) -> String {
    let label = label(e, s, true).to_string();
    match e.keys_for(true).next() {
        Some(s) if accelerator(s).is_none() && e.keys_for(true).all(|k| accelerator(k).is_none()) => {
            format!("{label} ({})", s.label(true))
        }
        _ => label,
    }
}

impl NativeMenu {
    /// Builds the menu bar and puts it on the application. Call on the main thread, once the
    /// app has started (eframe's app creator).
    pub fn install(state: &MenuState) -> muda::Result<Self> {
        let mut me = Self { menu: Menu::new(), items: Vec::new(), checks: Vec::new(), subs: Vec::new(), state: None };
        for id in [
            MenuId::App,
            MenuId::File,
            MenuId::Edit,
            MenuId::Surface,
            MenuId::View,
            MenuId::Output,
            MenuId::Window,
            MenuId::Help,
        ] {
            let sub = Submenu::new(id.title(), true);
            me.fill(&sub, id, state)?;
            if id == MenuId::Window {
                sub.append(&PredefinedMenuItem::separator())?;
                sub.append(&PredefinedMenuItem::bring_all_to_front(None))?;
                sub.set_as_windows_menu_for_nsapp();
            }
            if id == MenuId::Help {
                sub.set_as_help_menu_for_nsapp();
            }
            me.menu.append(&sub)?;
        }
        me.menu.init_for_nsapp();
        me.update(state);
        Ok(me)
    }

    fn fill(&mut self, menu: &Submenu, id: MenuId, state: &MenuState) -> muda::Result<()> {
        for (i, section) in sections(id, true).iter().enumerate() {
            if i > 0 {
                menu.append(&PredefinedMenuItem::separator())?;
            }
            for e in section {
                if let Some(sub) = e.sub {
                    self.add_sub(menu, e, sub, state)?;
                    continue;
                }
                let Some(action) = e.action else { continue };
                let accel = e.keys_for(true).find_map(accelerator);
                if checked(action, state).is_some() {
                    let item = CheckMenuItem::with_id(e.id, title(e, state), true, false, accel);
                    menu.append(&item)?;
                    self.checks.push((action, item));
                } else {
                    let item = MenuItem::with_id(e.id, title(e, state), true, accel);
                    menu.append(&item)?;
                    self.items.push((*e, action, item));
                }
            }
        }
        Ok(())
    }

    fn add_sub(&mut self, menu: &Submenu, e: &Entry, sub: Sub, state: &MenuState) -> muda::Result<()> {
        match sub {
            Sub::System => {
                menu.append(&PredefinedMenuItem::hide(Some("Hide Lumencast")))?;
                menu.append(&PredefinedMenuItem::hide_others(None))?;
                menu.append(&PredefinedMenuItem::show_all(None))?;
            }
            // macOS lists the open windows in the Window menu itself.
            Sub::Outputs => {}
            _ => {
                let s = Submenu::with_id(e.id, e.label_for(true), true);
                Self::fill_sub(&s, sub, state)?;
                menu.append(&s)?;
                self.subs.push((sub, s));
            }
        }
        Ok(())
    }

    fn fill_sub(s: &Submenu, sub: Sub, state: &MenuState) -> muda::Result<()> {
        for item in s.items() {
            if let Some(m) = item.as_menuitem() {
                s.remove(m)?;
            } else if let Some(c) = item.as_check_menuitem() {
                s.remove(c)?;
            }
        }
        let kind = match sub {
            Sub::Recent => "recent",
            Sub::Samples => "sample",
            Sub::GuideSize => "size",
            Sub::Outputs => "output",
            Sub::System => return Ok(()),
        };
        for (i, (label, action)) in sub_items(sub, state).into_iter().enumerate() {
            let id = format!("{kind}:{i}");
            match checked(action, state) {
                Some(on) => s.append(&CheckMenuItem::with_id(id, label, enabled(action, state), on, None))?,
                None => s.append(&MenuItem::with_id(id, label, enabled(action, state), None))?,
            }
        }
        s.set_enabled(!s.items().is_empty());
        Ok(())
    }

    /// Enables, ticks and refills the items for `state` (only when it changed).
    pub fn update(&mut self, state: &MenuState) {
        if self.state.as_ref() == Some(state) {
            return;
        }
        for (e, action, item) in &self.items {
            item.set_enabled(enabled(*action, state));
            if e.flip_label.is_some() {
                item.set_text(title(e, state));
            }
        }
        for (action, item) in &self.checks {
            item.set_enabled(enabled(*action, state));
            item.set_checked(checked(*action, state).unwrap_or(false));
        }
        for (sub, s) in &self.subs {
            if let Err(e) = Self::fill_sub(s, *sub, state) {
                log::warn!("could not update the menu: {e}");
            }
            s.set_enabled(!state.locked && !s.items().is_empty());
        }
        self.state = Some(state.clone());
    }

    /// The actions chosen in the menu bar since the last frame.
    pub fn poll(&self) -> Vec<Action> {
        let state = self.state.clone().unwrap_or_default();
        std::iter::from_fn(|| MenuEvent::receiver().try_recv().ok())
            .filter_map(|ev| action_of_id(ev.id().as_ref(), &state))
            .collect()
    }
}

/// The text on the system pasteboard, for Edit > Paste while typing in a text field (the menu's
/// ⌘V takes the key from the text field, so the text is handed over by hand).
pub fn pasteboard_text() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    let board = NSPasteboard::generalPasteboard();
    // SAFETY: a constant AppKit string.
    let kind = unsafe { NSPasteboardTypeString };
    board.stringForType(kind).map(|s| s.to_string())
}

/// The pasteboard's change count, to re-read it only when something new was copied.
pub fn pasteboard_changes() -> isize {
    objc2_app_kit::NSPasteboard::generalPasteboard().changeCount()
}

impl crate::app::App {
    /// Puts the native menu bar on the app (macOS, on the main thread, at start-up). If it cannot
    /// be built the menus go into the top bar instead, so every command stays reachable.
    pub fn install_native_menu(&mut self) {
        match NativeMenu::install(&MenuState::of(self, false)) {
            Ok(menu) => self.native = Some(menu),
            Err(e) => {
                log::error!("could not build the menu bar: {e}");
                debug_assert!(false, "the native menu failed to build: {e}");
                self.menu_style = crate::menubar::MenuStyle::InWindow;
            }
        }
    }

    /// Reads the native menu's events into the menu queue and brings its items up to date.
    pub(crate) fn native_menu_frame(&mut self, ctx: &eframe::egui::Context) {
        let Some(menu) = &self.native else { return };
        let typing = ctx.egui_wants_keyboard_input();
        for action in menu.poll() {
            let text = (action == Action::Paste).then(pasteboard_text).flatten();
            // Surfaces copied in another Lumencast window arrive on the pasteboard.
            if let Some(clip) = text.as_deref().filter(|_| !typing).and_then(crate::edit::Clipboard::from_text) {
                self.st.clipboard.adopt(clip);
            }
            self.menu_queue.push((action, text.filter(|_| typing)));
        }
        let changes = pasteboard_changes();
        if changes != self.pasteboard.0 {
            let ours = pasteboard_text().is_some_and(|t| crate::edit::Clipboard::from_text(&t).is_some());
            self.pasteboard = (changes, ours);
        }
        let mut state = MenuState::of(self, typing);
        state.pasteboard = self.pasteboard.1;
        if let Some(menu) = &mut self.native {
            menu.update(&state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::REGISTRY;

    /// The native menu can only be built on the main thread of a running app, which tests are
    /// not; this checks everything it is built from (and `install` reports failures, see
    /// `App::install_native_menu`).
    #[test]
    fn every_command_shortcut_becomes_a_key_equivalent() {
        for e in REGISTRY.iter().filter(|e| e.slot(true).is_some()) {
            for s in e.keys_for(true).filter(|s| s.cmd || s.ctrl) {
                assert!(accelerator(s).is_some(), "{}: {} has no key equivalent", e.id, s.label(true));
            }
        }
        let hide = crate::actions::entry("surface.hide").unwrap();
        let s = MenuState::default();
        assert_eq!(title(hide, &s), "Hide / Show (H)", "a single key is shown in the title");
        assert_eq!(title(crate::actions::entry("edit.copy").unwrap(), &s), "Copy");
        assert_eq!(title(crate::actions::entry("tool.mask").unwrap(), &s), "New Mask (M)");
        let mask = crate::actions::entry("surface.mask").unwrap();
        assert_eq!(title(mask, &s), "Make Mask");
        assert_eq!(title(mask, &MenuState { masks: true, ..s }), "Make Normal Surface");
    }
}
