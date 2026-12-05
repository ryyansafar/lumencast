//! The items of every right-click menu, each with its shortcut on the right. They only read the
//! editor state and return the [`Action`] that was chosen; `App::run_action` carries it out.

use eframe::egui::{self, Button, RichText};
use glam::Vec2;
use lumencast_core::Shape;

use crate::edit::Order;
use crate::menus::{shortcut, Action, MenuTarget};
use crate::state::EditorState;
use crate::theme::*;

/// Adds a menu item with its shortcut on the right. Returns true when it was chosen.
fn item(ui: &mut egui::Ui, enabled: bool, label: impl Into<RichText>, action: Action) -> bool {
    let button = Button::new(label.into()).shortcut_text(shortcut(action));
    ui.add_enabled(enabled, button).clicked()
}

/// Closes the menu once an item was chosen (a keyboard Enter is not a click, so egui would
/// keep it open).
fn close_if(ui: &mut egui::Ui, chosen: Option<Action>) -> Option<Action> {
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

/// Makes the menu compact and at least wide enough for the shortcuts.
fn menu_style(ui: &mut egui::Ui) {
    ui.set_min_width(232.0);
    ui.spacing_mut().interact_size.y = 24.0;
    ui.spacing_mut().button_padding = egui::vec2(GAP_8, GAP_4);
    ui.spacing_mut().item_spacing.y = 2.0;
}

/// The surface menu: on the canvas, in the list, in the Room view and in the list's `…` menu.
pub fn surface_items(ui: &mut egui::Ui, st: &EditorState) -> Option<Action> {
    menu_style(ui);
    let sel = st.selected_surfaces();
    let any = !sel.is_empty();
    let n = sel.len();
    let unlocked = sel.iter().any(|s| !s.locked);
    let quads = sel.iter().any(|s| !s.locked && matches!(s.shape, Shape::Quad { .. }));
    let hide = sel.iter().any(|s| s.enabled);
    let lock = sel.iter().any(|s| !s.locked);
    let make_mask = sel.is_empty() || sel.iter().any(|s| !s.is_mask());
    let mut chosen = None;
    if n > 1 {
        ui.label(RichText::new(format!("{n} surfaces")).color(TEXT_3).font(caption()));
    }
    // The everyday actions stay at the top; the rest are grouped in submenus.
    let top: [(bool, &str, Action); 8] = [
        (any, "Rename", Action::Rename),
        (any, "Duplicate", Action::Duplicate),
        (any, "Delete", Action::Delete),
        (any, "Copy", Action::Copy),
        (!st.clipboard.surfaces.is_empty(), "Paste", Action::Paste),
        (any, if hide { "Hide" } else { "Show" }, Action::ToggleHidden),
        (any, if lock { "Lock" } else { "Unlock" }, Action::ToggleLocked),
        (any, if make_mask { "Make mask" } else { "Make normal surface" }, Action::ToggleMask),
    ];
    for (i, (on, label, a)) in top.into_iter().enumerate() {
        if i == 3 || i == 5 {
            ui.separator();
        }
        let text = if a == Action::Delete { RichText::new(label).color(DANGER) } else { RichText::new(label) };
        if item(ui, on, text, a) {
            chosen = Some(a);
        }
    }
    ui.separator();
    let edit = [
        (any, "Copy look", Action::CopyLook),
        (any && st.clipboard.look.is_some(), "Paste look", Action::PasteLook),
        (any, "Select same source", Action::SelectSameSource),
        (true, "Select all", Action::SelectAll),
        (true, "Invert selection", Action::Invert),
    ];
    let arrange = [
        (any, "Bring forward", Action::Order(Order::Forward)),
        (any, "Send backward", Action::Order(Order::Backward)),
        (any, "Bring to front", Action::Order(Order::Front)),
        (any, "Send to back", Action::Order(Order::Back)),
    ];
    let shape = [
        (unlocked, "Fill the output (reset shape)", Action::FitToRaster),
        (quads, "Convert to polygon", Action::ConvertToPolygon),
    ];
    for (title, items) in [("Edit", &edit[..]), ("Arrange", &arrange[..]), ("Shape", &shape[..])] {
        chosen = chosen.or_else(|| submenu(ui, title, items));
    }
    close_if(ui, chosen)
}

/// A submenu (`Arrange ▸`) of plain items. Returns the chosen action.
fn submenu(ui: &mut egui::Ui, title: &str, items: &[(bool, &str, Action)]) -> Option<Action> {
    ui.menu_button(title, |ui| {
        menu_style(ui);
        let mut chosen = None;
        for (on, label, a) in items {
            if item(ui, *on, *label, *a) {
                chosen = Some(*a);
            }
        }
        close_if(ui, chosen)
    })
    .inner
    .flatten()
}

/// The menu of a point (handle) of the surface being edited.
pub fn point_items(ui: &mut egui::Ui, st: &EditorState, id: u32, index: usize) -> Option<Action> {
    menu_style(ui);
    let polygon = st.project.surface(id).and_then(|s| match &s.shape {
        Shape::Polygon { points } => Some(points.len()),
        Shape::Quad { .. } => None,
    });
    let name = st
        .project
        .surface(id)
        .map_or(String::new(), |s| crate::hint::point_name(matches!(s.shape, Shape::Quad { .. }), index));
    ui.label(RichText::new(format!("S{id} · point {name}")).color(TEXT_3).font(caption()));
    let mut chosen = None;
    let mut pick = |ui: &mut egui::Ui, on: bool, label: &str, a: Action| {
        if item(ui, on, label, a) {
            chosen = Some(a);
        }
    };
    pick(ui, true, "Reset this point", Action::ResetPoint(id, index));
    pick(ui, polygon.is_some_and(|n| n > 3), "Delete point", Action::DeletePoint(id, index));
    pick(ui, polygon.is_some(), "Insert point after", Action::InsertPointAfter(id, index));
    pick(ui, true, "Select all points", Action::SelectAllPoints);
    close_if(ui, chosen)
}

/// The menu of empty raster (or empty room).
pub fn empty_items(ui: &mut egui::Ui, st: &EditorState, at: Option<Vec2>) -> Option<Action> {
    menu_style(ui);
    let mut chosen = None;
    let mut pick = |ui: &mut egui::Ui, on: bool, label: &str, a: Action| {
        if item(ui, on, label, a) {
            chosen = Some(a);
        }
    };
    pick(ui, !st.clipboard.surfaces.is_empty(), "Paste", Action::Paste);
    pick(ui, true, "Select all", Action::SelectAll);
    pick(ui, true, "Invert selection", Action::Invert);
    ui.separator();
    if at.is_some() {
        pick(ui, true, "New rectangle here", Action::NewRect(at));
    }
    pick(ui, true, "New full-size rectangle", Action::NewRect(None));
    ui.separator();
    let guides = if st.guides { "Guides on projector: on" } else { "Guides on projector: off" };
    let button = Button::new(guides).shortcut_text("G").selected(st.guides);
    if ui.add(button).clicked() {
        chosen = Some(Action::ToggleGuides);
    }
    close_if(ui, chosen)
}

/// Right-click on a projector's lens in the Room view.
pub fn projector_items(ui: &mut egui::Ui, st: &EditorState, id: u32) -> Option<Action> {
    menu_style(ui);
    let p = st.project.projector(id)?;
    ui.label(RichText::new(format!("P{id} · {}", p.name)).color(TEXT_3).font(caption()));
    let mut chosen = None;
    let mut pick = |ui: &mut egui::Ui, on: bool, label: &str, a: Action| {
        if ui.add_enabled(on, Button::new(label)).clicked() {
            chosen = Some(a);
        }
    };
    pick(ui, !p.surfaces.is_empty(), "Select its surfaces", Action::SelectProjector(id));
    pick(ui, true, "Identify", Action::Identify(id));
    let black = if p.blackout { "Bring this projector back" } else { "Black out this projector" };
    pick(ui, true, black, Action::BlackoutProjector(id));
    pick(ui, true, "Projector settings…", Action::ProjectorSettings(id));
    close_if(ui, chosen)
}

/// The only menu of the locked Show view: Blackout and Unlock.
pub fn show_items(ui: &mut egui::Ui, st: &EditorState) -> Option<Action> {
    menu_style(ui);
    let mut chosen = None;
    let black = if st.blackout { "Bring the light back" } else { "Blackout" };
    if ui.add(Button::new(RichText::new(black).color(DANGER)).shortcut_text("B")).clicked() {
        chosen = Some(Action::Blackout);
    }
    let unlock = format!("{}L twice", crate::topbar::cmd());
    if ui.add(Button::new("Unlock").shortcut_text(unlock)).clicked() {
        chosen = Some(Action::Unlock);
    }
    close_if(ui, chosen)
}

/// The menu for `target`, as the canvas and the Room view show it.
pub fn items_for(ui: &mut egui::Ui, st: &EditorState, target: MenuTarget) -> Option<Action> {
    match target {
        MenuTarget::Surface(_) => surface_items(ui, st),
        MenuTarget::Point(id, index) => point_items(ui, st, id, index),
        MenuTarget::Empty(at) => empty_items(ui, st, Some(at)),
        MenuTarget::RoomEmpty => empty_items(ui, st, None),
        MenuTarget::Projector(id) => projector_items(ui, st, id),
    }
}
