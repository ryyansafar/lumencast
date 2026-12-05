//! The one action registry: every command the editor can do, with its id, label, shortcut, the
//! group it is listed under, when its key works, whether it works in the locked Show view and
//! where it sits in the menu bar. The keyboard (`keys.rs`), the menu bar (`menubar.rs`, and the
//! native macOS menu in `native_menu.rs`), the right-click menus (`menu_items.rs`) and the `?`
//! shortcuts overlay (`shortcuts.rs`) all read [`REGISTRY`], so a key, a menu item and the
//! overlay can never disagree. [`App::run_action`](crate::app::App) carries every action out.
//!
//! Mouse gestures are listed here too (`how`), so the overlay documents them, but they have no
//! keys and are handled by the canvas and the 3D room.

use eframe::egui::Key;
use glam::Vec2;

use crate::edit::Order;
use crate::prefs::GuideSize;
use crate::state::Tool;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    New,
    Open,
    /// One of File > Open Recent (index into the recent list).
    OpenRecent(usize),
    /// One of File > Open Sample.
    OpenSample(usize),
    Save,
    SaveAs,
    Revert,
    Backups,
    ImportImage,
    ExportSnapshot,
    CloseWindow,
    Quit,
    About,
    Settings,
    Undo,
    Redo,
    Rename,
    Duplicate,
    Delete,
    Copy,
    /// Copy, then delete (Cmd/Ctrl+X).
    Cut,
    Paste,
    CopyLook,
    PasteLook,
    SelectAll,
    SelectNone,
    Invert,
    /// Esc: let go of the picked points, then of the selection.
    Escape,
    SelectSameSource,
    ToggleHidden,
    ToggleLocked,
    /// Make Mask / Make Normal Surface.
    ToggleMask,
    Order(Order),
    FitToRaster,
    ConvertToPolygon,
    ResetPoint(u32, usize),
    DeletePoint(u32, usize),
    InsertPointAfter(u32, usize),
    SelectAllPoints,
    /// A new rectangle centred here (0..1), or full size.
    NewRect(Option<Vec2>),
    Tool(Tool),
    /// Tab / Shift+Tab: the next or previous corner, then edge, of the selected surface.
    NextHandle,
    PrevHandle,
    /// The arrows: the picked points (or edge), or else the selection, by `dx`, `dy` projector
    /// pixels (`big`: Shift, ten times as far).
    Nudge {
        dx: i8,
        dy: i8,
        big: bool,
    },
    PenFinish,
    PenUndo,
    PenCancel,
    /// Map, Room or Show (0, 1, 2).
    View(usize),
    ToggleGuides,
    ToggleAdvanced,
    GuideSize(GuideSize),
    ToggleReduceMotion,
    ZoomToFit,
    Fullscreen,
    AddProjector,
    /// Identify the projector being edited.
    IdentifyCurrent,
    Identify(u32),
    BlackoutProjector(u32),
    ProjectorSettings(u32),
    /// Select every surface of this projector (Room view, right-click on a lens).
    SelectProjector(u32),
    RevertCalibration,
    Displays,
    Blackout,
    /// Unlock the show now (the menus and Hold to unlock).
    Unlock,
    /// ⌘L: unlocks on a second press within 2 s, or when held for 1 s (L alone locks a surface).
    UnlockKey,
    /// Esc on a projector's full-screen output: back to a preview window.
    LeaveOutput,
    Minimize,
    Zoom,
    /// Window > one of the output windows.
    FocusOutput(u32),
    Shortcuts,
    CloseOverlay,
    UserGuide,
    ReportProblem,
    /// File > Import Scan…: a GLB/glTF, OBJ or PLY scan of the venue for the Room view.
    ImportScan,
    /// Click the floor and the bottom of the main wall on the scan.
    AlignScan,
    /// The projector calibration wizard for the projector being edited.
    CalibrateProjector,
    /// The camera calibration wizard (the first camera, or the one last calibrated).
    CalibrateCamera,
    /// Draw a surface on a flat part of the scan in 3D.
    DrawOnScan,
    /// Click your feet in the camera picture: the projector marks where it thinks they are.
    CheckCalibration,
    /// Align the webcam's picture to the projector being edited (dots found automatically).
    AlignCameraToProjector,
    /// Space: capture the tap point now (calibration tap mode).
    CaptureTap,
    /// GO: the next cue.
    CueGo,
    /// Back: the cue before the current one.
    CueBack,
    /// Stop the follow timers until the next GO.
    CueRelease,
    /// Jump to the cue number typed in the Show view.
    CueJump,
    /// Record a new cue from every surface (`true`: only the selected surfaces).
    CueRecord(bool),
    /// Record into the picked cue from every surface (`true`: add only the selected surfaces).
    CueUpdate(bool),
    /// Show or hide the Cues panel.
    ToggleCuesPanel,
    /// Show or hide the Cameras panel (live camera pictures and what the people tracking sees).
    ToggleCamerasPanel,
}

/// The overlay's groups, in the order it lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Global,
    Map,
    Selection,
    Points,
    Drawing,
    Show,
    Cues,
    Outputs,
    Room,
    Space,
}

impl Group {
    pub const ALL: [Group; 10] = [
        Group::Global,
        Group::Map,
        Group::Selection,
        Group::Points,
        Group::Drawing,
        Group::Show,
        Group::Cues,
        Group::Outputs,
        Group::Room,
        Group::Space,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::Global => "Global",
            Group::Map => "Map view",
            Group::Selection => "Selection",
            Group::Points => "Points & guides",
            Group::Drawing => "Pen / Rectangle / Mask",
            Group::Show => "Show view",
            Group::Cues => "Cues",
            Group::Outputs => "Output windows",
            Group::Room => "Room view",
            Group::Space => "Scan & calibration",
        }
    }
}

/// When a key works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Always, even while typing or with a menu open (⌘B, ⌘L).
    Always,
    /// Not while typing in a text field or with a menu open.
    Global,
    /// Like `Global`, but not in the locked Show view.
    Edit,
    /// Like `Global`, but only in the locked Show view (GO, Back).
    Show,
    /// The selection keys: Map with the Adjust tool (not while drawing), the Room view, and
    /// Show (where they only say the show is locked).
    Select,
    /// Map, Adjust tool, a surface's points being edited (Tab).
    Points,
    /// Map, Adjust tool, the canvas has the mouse or nothing has the keyboard (the arrows).
    Nudge,
    /// Map with the Draw shape or Mask tool.
    Pen,
    /// While the shortcuts overlay is open, even while typing in its search box.
    Overlay,
    /// Handled by each projector's output window.
    OutputWindow,
    /// Mouse gestures: listed, handled by the canvas or the room.
    Mouse,
}

/// Which platforms an entry or a key is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plat {
    All,
    Mac,
    Other,
}

impl Plat {
    pub fn here(self, mac: bool) -> bool {
        match self {
            Plat::All => true,
            Plat::Mac => mac,
            Plat::Other => !mac,
        }
    }
}

/// True on macOS (⌘ menus, the native menu bar).
pub const MAC: bool = cfg!(target_os = "macos");

/// A key with its modifiers (`cmd` is ⌘ on macOS and Ctrl elsewhere; `ctrl` is ⌃ on macOS).
/// `logical` also matches when the OS reports the shifted character itself (`}` for Shift+`]`,
/// `?` for Shift+`/`), with or without Shift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shortcut {
    pub key: Key,
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub logical: Option<Key>,
    pub on: Plat,
}

impl Shortcut {
    const fn new(key: Key) -> Self {
        Self { key, cmd: false, shift: false, alt: false, ctrl: false, logical: None, on: Plat::All }
    }
    const fn shift(self) -> Self {
        Self { shift: true, ..self }
    }
    const fn alt(self) -> Self {
        Self { alt: true, ..self }
    }
    const fn ctrl(self) -> Self {
        Self { ctrl: true, ..self }
    }
    const fn or(self, logical: Key) -> Self {
        Self { logical: Some(logical), ..self }
    }
    const fn mac(self) -> Self {
        Self { on: Plat::Mac, ..self }
    }
    const fn other(self) -> Self {
        Self { on: Plat::Other, ..self }
    }
}

const fn k(key: Key) -> Shortcut {
    Shortcut::new(key)
}

const fn cmd(key: Key) -> Shortcut {
    Shortcut { cmd: true, ..Shortcut::new(key) }
}

/// A menu of the menu bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuId {
    /// The macOS application menu (Lumencast).
    App,
    File,
    Edit,
    Surface,
    View,
    Output,
    Window,
    Help,
}

impl MenuId {
    pub const BAR: [MenuId; 7] =
        [MenuId::File, MenuId::Edit, MenuId::Surface, MenuId::View, MenuId::Output, MenuId::Window, MenuId::Help];

    pub fn title(self) -> &'static str {
        match self {
            MenuId::App => "Lumencast",
            MenuId::File => "File",
            MenuId::Edit => "Edit",
            MenuId::Surface => "Surface",
            MenuId::View => "View",
            MenuId::Output => "Output",
            MenuId::Window => "Window",
            MenuId::Help => "Help",
        }
    }

    /// The Alt mnemonic of the in-window menu bar (Windows, Linux): Alt+F opens File.
    pub fn mnemonic(self) -> Option<Key> {
        Some(match self {
            MenuId::File => Key::F,
            MenuId::Edit => Key::E,
            MenuId::Surface => Key::S,
            MenuId::View => Key::V,
            MenuId::Output => Key::O,
            MenuId::Window => Key::W,
            MenuId::Help => Key::H,
            MenuId::App => return None,
        })
    }
}

/// A place in the menu bar: the menu and the section in it (sections are separated by a line).
pub type Slot = (MenuId, u8);

/// Submenus filled when the menu opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    Recent,
    Samples,
    GuideSize,
    Outputs,
    /// macOS only: Hide, Hide Others, Show All, Bring All to Front (the OS's own items).
    System,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub id: &'static str,
    pub label: &'static str,
    pub group: Group,
    pub scope: Scope,
    pub keys: &'static [Shortcut],
    pub action: Option<Action>,
    /// Where it is in the menu bar on every platform (`mac_menu` overrides it on macOS).
    pub menu: Option<Slot>,
    pub mac_menu: Option<Slot>,
    /// The label on Windows and Linux, if different ("Exit").
    pub other_label: Option<&'static str>,
    /// The label when the switch would undo itself ("Make Normal Surface" once every selected
    /// surface is a mask; see `menubar::flipped`).
    pub flip_label: Option<&'static str>,
    /// Works in the locked Show view.
    pub in_show: bool,
    /// For mouse gestures: how to do it, shown instead of the keys.
    pub how: Option<&'static str>,
    pub sub: Option<Sub>,
    pub on: Plat,
}

impl Entry {
    const fn new(id: &'static str, label: &'static str, group: Group, scope: Scope, keys: &'static [Shortcut]) -> Self {
        Self {
            id,
            label,
            group,
            scope,
            keys,
            action: None,
            menu: None,
            mac_menu: None,
            other_label: None,
            flip_label: None,
            in_show: false,
            how: None,
            sub: None,
            on: Plat::All,
        }
    }
    const fn does(self, action: Action) -> Self {
        Self { action: Some(action), ..self }
    }
    const fn menu(self, m: MenuId, section: u8) -> Self {
        Self { menu: Some((m, section)), ..self }
    }
    const fn mac_menu(self, m: MenuId, section: u8) -> Self {
        Self { mac_menu: Some((m, section)), ..self }
    }
    const fn other_label(self, label: &'static str) -> Self {
        Self { other_label: Some(label), ..self }
    }
    const fn flip(self, label: &'static str) -> Self {
        Self { flip_label: Some(label), ..self }
    }
    const fn show(self) -> Self {
        Self { in_show: true, ..self }
    }
    const fn sub(self, sub: Sub) -> Self {
        Self { sub: Some(sub), ..self }
    }
    const fn mac(self) -> Self {
        Self { on: Plat::Mac, ..self }
    }

    /// The label on this platform.
    pub fn label_for(&self, mac: bool) -> &'static str {
        self.other_label.filter(|_| !mac).unwrap_or(self.label)
    }

    /// Where it is in the menu bar on this platform.
    pub fn slot(&self, mac: bool) -> Option<Slot> {
        if !self.on.here(mac) {
            return None;
        }
        if mac {
            self.mac_menu.or(self.menu)
        } else {
            self.menu.filter(|m| m.0 != MenuId::App)
        }
    }

    /// The keys that work on this platform.
    pub fn keys_for(&self, mac: bool) -> impl Iterator<Item = &Shortcut> + '_ {
        self.keys.iter().filter(move |s| s.on.here(mac))
    }
}

/// A mouse gesture, listed in the overlay.
const fn mouse(id: &'static str, group: Group, how: &'static str, label: &'static str) -> Entry {
    Entry { how: Some(how), ..Entry::new(id, label, group, Scope::Mouse, &[]) }
}

use Group as G;
use MenuId as M;
use Scope as S;

const fn nudge(id: &'static str, label: &'static str, keys: &'static [Shortcut], dx: i8, dy: i8, big: bool) -> Entry {
    Entry::new(id, label, G::Points, S::Nudge, keys).does(Action::Nudge { dx, dy, big })
}

const NUDGE_1: &str = "Nudge the picked point, edge or selection 1 px";
const NUDGE_10: &str = "Nudge by 10 px";

/// Every action, in the overlay's order (menus sort by their section, then by this order).
pub static REGISTRY: &[Entry] = &[
    // Global: files, undo, views, help.
    Entry::new("file.new", "New", G::Global, S::Global, &[cmd(Key::N)]).does(Action::New).menu(M::File, 0),
    Entry::new("file.open", "Open…", G::Global, S::Global, &[cmd(Key::O)]).does(Action::Open).menu(M::File, 0),
    Entry::new("file.recent", "Open Recent", G::Global, S::Global, &[]).sub(Sub::Recent).menu(M::File, 0),
    Entry::new("file.sample", "Open Sample", G::Global, S::Global, &[]).sub(Sub::Samples).menu(M::File, 0),
    Entry::new("file.save", "Save", G::Global, S::Global, &[cmd(Key::S)]).does(Action::Save).menu(M::File, 1).show(),
    Entry::new("file.save_as", "Save As…", G::Global, S::Global, &[cmd(Key::S).shift()])
        .does(Action::SaveAs)
        .menu(M::File, 1),
    Entry::new("file.revert", "Revert to Saved", G::Global, S::Global, &[]).does(Action::Revert).menu(M::File, 1),
    Entry::new("file.backups", "Backups…", G::Global, S::Global, &[]).does(Action::Backups).menu(M::File, 1),
    Entry::new("file.import", "Import Image or Video…", G::Global, S::Global, &[])
        .does(Action::ImportImage)
        .menu(M::File, 2),
    Entry::new("file.import_scan", "Import Scan…", G::Global, S::Global, &[]).does(Action::ImportScan).menu(M::File, 2),
    Entry::new("file.export", "Export Snapshot…", G::Global, S::Global, &[])
        .does(Action::ExportSnapshot)
        .menu(M::File, 2),
    Entry::new("file.close", "Close Window", G::Global, S::Global, &[cmd(Key::W)])
        .does(Action::CloseWindow)
        .menu(M::File, 3)
        .show(),
    Entry::new("app.quit", "Quit Lumencast", G::Global, S::Global, &[cmd(Key::Q)])
        .does(Action::Quit)
        .menu(M::File, 4)
        .mac_menu(M::App, 3)
        .other_label("Exit")
        .show(),
    Entry::new("app.about", "About Lumencast", G::Global, S::Global, &[])
        .does(Action::About)
        .menu(M::Help, 2)
        .mac_menu(M::App, 0)
        .show(),
    Entry::new("app.settings", "Settings…", G::Global, S::Global, &[cmd(Key::Comma)])
        .does(Action::Settings)
        .menu(M::Edit, 9)
        .mac_menu(M::App, 1),
    Entry::new("app.system", "Hide", G::Global, S::Global, &[]).sub(Sub::System).mac_menu(M::App, 2).mac(),
    Entry::new("edit.undo", "Undo", G::Global, S::Global, &[cmd(Key::Z)]).does(Action::Undo).menu(M::Edit, 0),
    Entry::new("edit.redo", "Redo", G::Global, S::Global, &[cmd(Key::Z).shift()]).does(Action::Redo).menu(M::Edit, 0),
    // Not in the locked Show view, where the digits type a cue number.
    Entry::new("view.map", "Map", G::Global, S::Edit, &[k(Key::Num1)]).does(Action::View(0)).menu(M::View, 0),
    Entry::new("view.room", "Room", G::Global, S::Edit, &[k(Key::Num2)]).does(Action::View(1)).menu(M::View, 0),
    Entry::new("view.show", "Show (locks the show)", G::Global, S::Edit, &[k(Key::Num3)])
        .does(Action::View(2))
        .menu(M::View, 0),
    Entry::new("view.advanced", "Advanced", G::Global, S::Global, &[]).does(Action::ToggleAdvanced).menu(M::View, 1),
    Entry::new("view.cues", "Cues Panel", G::Global, S::Global, &[]).does(Action::ToggleCuesPanel).menu(M::View, 1),
    Entry::new("view.cameras", "Cameras Panel", G::Global, S::Global, &[])
        .does(Action::ToggleCamerasPanel)
        .menu(M::View, 1)
        .show(),
    Entry::new("view.zoom_fit", "Zoom to Fit", G::Global, S::Global, &[cmd(Key::Num0)])
        .does(Action::ZoomToFit)
        .menu(M::View, 2),
    Entry::new(
        "view.fullscreen",
        "Enter Full Screen",
        G::Global,
        S::Global,
        &[cmd(Key::F).ctrl().mac(), k(Key::F11).other()],
    )
    .does(Action::Fullscreen)
    .menu(M::View, 2)
    .show(),
    Entry::new("output.add", "Add Projector", G::Global, S::Global, &[]).does(Action::AddProjector).menu(M::Output, 0),
    Entry::new("output.identify", "Identify", G::Global, S::Global, &[])
        .does(Action::IdentifyCurrent)
        .menu(M::Output, 0),
    Entry::new("output.revert", "Revert Calibration…", G::Global, S::Global, &[])
        .does(Action::RevertCalibration)
        .menu(M::Output, 2),
    Entry::new("output.displays", "Displays…", G::Global, S::Global, &[]).does(Action::Displays).menu(M::Output, 2),
    Entry::new("window.minimize", "Minimize", G::Global, S::Global, &[cmd(Key::M)])
        .does(Action::Minimize)
        .menu(M::Window, 0)
        .show(),
    Entry::new("window.zoom", "Zoom", G::Global, S::Global, &[]).does(Action::Zoom).menu(M::Window, 0).show(),
    Entry::new("window.outputs", "Output windows", G::Global, S::Global, &[])
        .sub(Sub::Outputs)
        .menu(M::Window, 1)
        .show(),
    // The bare `?` never opens the overlay in the locked Show view by accident (the menu does).
    Entry::new(
        "help.shortcuts_key",
        "Keyboard Shortcuts",
        G::Global,
        S::Edit,
        &[k(Key::Slash).shift().or(Key::Questionmark)],
    )
    .does(Action::Shortcuts),
    Entry::new(
        "help.shortcuts",
        "Keyboard Shortcuts",
        G::Global,
        S::Global,
        &[cmd(Key::Slash).shift().or(Key::Questionmark).mac()],
    )
    .does(Action::Shortcuts)
    .menu(M::Help, 0)
    .show(),
    Entry::new("help.guide", "User Guide", G::Global, S::Global, &[]).does(Action::UserGuide).menu(M::Help, 0).show(),
    Entry::new("help.report", "Report a Problem", G::Global, S::Global, &[])
        .does(Action::ReportProblem)
        .menu(M::Help, 1)
        .show(),
    Entry::new("help.close", "Close the shortcuts overlay", G::Global, S::Overlay, &[k(Key::Escape)])
        .does(Action::CloseOverlay)
        .show(),
    // Map view: tools and the mouse.
    Entry::new("tool.select", "Adjust tool", G::Map, S::Global, &[k(Key::V)])
        .does(Action::Tool(Tool::Select))
        .menu(M::Surface, 0),
    Entry::new("tool.rect", "New Rectangle", G::Map, S::Global, &[k(Key::R)])
        .does(Action::Tool(Tool::Rect))
        .menu(M::Surface, 0),
    Entry::new("tool.pen", "Draw Shape", G::Map, S::Global, &[k(Key::P)])
        .does(Action::Tool(Tool::Pen))
        .menu(M::Surface, 0),
    Entry::new("tool.mask", "New Mask", G::Map, S::Global, &[k(Key::M)])
        .does(Action::Tool(Tool::Mask))
        .menu(M::Surface, 0),
    mouse("mouse.select", G::Map, "Click a surface", "Select it (click empty canvas: select nothing)"),
    mouse("mouse.edit", G::Map, "Double-click a surface", "Edit its points"),
    mouse("mouse.move", G::Map, "Drag inside a surface", "Move the selected surfaces"),
    mouse("mouse.point", G::Map, "Drag a coloured corner", "Move that point (Shift-click picks several)"),
    mouse("mouse.edge", G::Map, "Drag an edge's middle handle", "Move that side (Shift: straight out)"),
    mouse(
        "mouse.scale",
        G::Map,
        "Drag a corner of the dashed box",
        "Scale (Shift: keep the aspect, Alt: from the centre)",
    ),
    mouse("mouse.side", G::Map, "Drag a side of the dashed box", "Scale one way"),
    mouse("mouse.rotate", G::Map, "Drag the round handle above the box", "Rotate (Shift: 15° steps)"),
    mouse("mouse.menu", G::Map, "Right-click", "Menu for what is under the mouse"),
    mouse("mouse.drop", G::Map, "Drop a PNG or JPG", "Show it on the surface under the mouse"),
    // Selection.
    Entry::new("edit.cut", "Cut", G::Selection, S::Select, &[cmd(Key::X)]).does(Action::Cut).menu(M::Edit, 1),
    Entry::new("edit.copy", "Copy", G::Selection, S::Select, &[cmd(Key::C)]).does(Action::Copy).menu(M::Edit, 1),
    Entry::new("edit.paste", "Paste", G::Selection, S::Select, &[cmd(Key::V)]).does(Action::Paste).menu(M::Edit, 1),
    Entry::new("edit.duplicate", "Duplicate", G::Selection, S::Select, &[cmd(Key::D)])
        .does(Action::Duplicate)
        .menu(M::Edit, 1),
    Entry::new("edit.delete", "Delete", G::Selection, S::Select, &[k(Key::Delete), k(Key::Backspace)])
        .does(Action::Delete)
        .menu(M::Edit, 1),
    Entry::new("edit.select_all", "Select All", G::Selection, S::Select, &[cmd(Key::A)])
        .does(Action::SelectAll)
        .menu(M::Edit, 2),
    Entry::new("edit.deselect", "Deselect", G::Selection, S::Select, &[cmd(Key::A).shift()])
        .does(Action::SelectNone)
        .menu(M::Edit, 2),
    Entry::new("edit.invert", "Invert Selection", G::Selection, S::Select, &[cmd(Key::I).shift()])
        .does(Action::Invert)
        .menu(M::Edit, 2),
    Entry::new("edit.same_source", "Select Same Source", G::Selection, S::Select, &[])
        .does(Action::SelectSameSource)
        .menu(M::Edit, 2),
    Entry::new(
        "edit.escape",
        "Let go of the picked points, then the selection",
        G::Selection,
        S::Select,
        &[k(Key::Escape)],
    )
    .does(Action::Escape),
    Entry::new("edit.copy_look", "Copy Look", G::Selection, S::Select, &[cmd(Key::C).alt()])
        .does(Action::CopyLook)
        .menu(M::Edit, 3),
    Entry::new("edit.paste_look", "Paste Look", G::Selection, S::Select, &[cmd(Key::V).alt()])
        .does(Action::PasteLook)
        .menu(M::Edit, 3),
    Entry::new("surface.rename", "Rename", G::Selection, S::Select, &[]).does(Action::Rename).menu(M::Surface, 1),
    Entry::new("surface.hide", "Hide / Show", G::Selection, S::Select, &[k(Key::H)])
        .does(Action::ToggleHidden)
        .menu(M::Surface, 1),
    Entry::new("surface.lock", "Lock / Unlock", G::Selection, S::Select, &[k(Key::L)])
        .does(Action::ToggleLocked)
        .menu(M::Surface, 1),
    Entry::new("surface.mask", "Make Mask", G::Selection, S::Select, &[])
        .does(Action::ToggleMask)
        .flip("Make Normal Surface")
        .menu(M::Surface, 1),
    Entry::new("surface.forward", "Bring Forward", G::Selection, S::Select, &[k(Key::CloseBracket)])
        .does(Action::Order(Order::Forward))
        .menu(M::Surface, 2),
    Entry::new("surface.backward", "Send Backward", G::Selection, S::Select, &[k(Key::OpenBracket)])
        .does(Action::Order(Order::Backward))
        .menu(M::Surface, 2),
    Entry::new(
        "surface.front",
        "Bring to Front",
        G::Selection,
        S::Select,
        &[k(Key::CloseBracket).shift().or(Key::CloseCurlyBracket)],
    )
    .does(Action::Order(Order::Front))
    .menu(M::Surface, 2),
    Entry::new(
        "surface.back",
        "Send to Back",
        G::Selection,
        S::Select,
        &[k(Key::OpenBracket).shift().or(Key::OpenCurlyBracket)],
    )
    .does(Action::Order(Order::Back))
    .menu(M::Surface, 2),
    Entry::new("surface.fit", "Fill the Output", G::Selection, S::Select, &[])
        .does(Action::FitToRaster)
        .menu(M::Surface, 3),
    Entry::new("surface.polygon", "Convert to Polygon", G::Selection, S::Select, &[])
        .does(Action::ConvertToPolygon)
        .menu(M::Surface, 3),
    mouse("mouse.add", G::Selection, "Shift-click, Cmd/Ctrl-click", "Add a surface to the selection, or remove it"),
    mouse(
        "mouse.marquee",
        G::Selection,
        "Drag on empty canvas",
        "Select what the box touches (Alt: only inside, Shift: add)",
    ),
    mouse(
        "mouse.list",
        G::Selection,
        "Click, Cmd/Ctrl-click, Shift-click in the list",
        "Select, add or remove, select a range",
    ),
    mouse("mouse.rename", G::Selection, "Double-click a name in the list", "Rename (Enter keeps it, Esc cancels)"),
    mouse("mouse.eye", G::Selection, "Click the eye in the list", "Hide or show the surface"),
    // Points and guides.
    Entry::new("points.next", "Pick the next corner, then edge", G::Points, S::Points, &[k(Key::Tab)])
        .does(Action::NextHandle),
    Entry::new("points.prev", "Pick the previous corner or edge", G::Points, S::Points, &[k(Key::Tab).shift()])
        .does(Action::PrevHandle),
    nudge("points.left", NUDGE_1, &[k(Key::ArrowLeft)], -1, 0, false),
    nudge("points.right", NUDGE_1, &[k(Key::ArrowRight)], 1, 0, false),
    nudge("points.up", NUDGE_1, &[k(Key::ArrowUp)], 0, -1, false),
    nudge("points.down", NUDGE_1, &[k(Key::ArrowDown)], 0, 1, false),
    nudge("points.left10", NUDGE_10, &[k(Key::ArrowLeft).shift()], -1, 0, true),
    nudge("points.right10", NUDGE_10, &[k(Key::ArrowRight).shift()], 1, 0, true),
    nudge("points.up10", NUDGE_10, &[k(Key::ArrowUp).shift()], 0, -1, true),
    nudge("points.down10", NUDGE_10, &[k(Key::ArrowDown).shift()], 0, 1, true),
    Entry::new("view.guides", "Guides on Projector", G::Points, S::Global, &[k(Key::G)])
        .does(Action::ToggleGuides)
        .menu(M::View, 1),
    Entry::new("view.guide_size", "Guide Size", G::Points, S::Global, &[]).sub(Sub::GuideSize).menu(M::View, 1),
    Entry::new("view.reduce_motion", "Reduce Motion", G::Points, S::Global, &[])
        .does(Action::ToggleReduceMotion)
        .menu(M::View, 1),
    mouse("mouse.crosshair", G::Points, "Mouse over the canvas", "The projector's crosshair follows it"),
    // Drawing.
    Entry::new("pen.finish", "Finish the shape", G::Drawing, S::Pen, &[k(Key::Enter)]).does(Action::PenFinish),
    Entry::new("pen.undo", "Remove the last point", G::Drawing, S::Pen, &[k(Key::Backspace)]).does(Action::PenUndo),
    Entry::new("pen.cancel", "Cancel the shape", G::Drawing, S::Pen, &[k(Key::Escape)]).does(Action::PenCancel),
    mouse(
        "mouse.pen",
        G::Drawing,
        "Click with Draw shape",
        "Add a point (click the first point or double-click to finish)",
    ),
    mouse("mouse.rect", G::Drawing, "Drag with Rectangle", "Draw a four-corner surface"),
    mouse("mouse.mask", G::Drawing, "Drag or click with Mask", "Draw a mask: black over everything on its projector"),
    // Show view.
    Entry::new("output.blackout", "Blackout on / off", G::Show, S::Global, &[k(Key::B)]).does(Action::Blackout).show(),
    Entry::new("output.blackout_always", "Blackout on / off", G::Show, S::Always, &[cmd(Key::B)])
        .does(Action::Blackout)
        .menu(M::Output, 1)
        .show(),
    Entry::new("view.unlock", "Unlock the Show", G::Show, S::Global, &[]).does(Action::Unlock).menu(M::View, 0).show(),
    Entry::new("view.unlock_key", "Unlock the show (press twice, or hold 1 s)", G::Show, S::Always, &[cmd(Key::L)])
        .does(Action::UnlockKey)
        .show(),
    mouse("mouse.unlock", G::Show, "Press and hold \"Hold to unlock\"", "Unlock and go back to the Map view (0.8 s)"),
    // Cues: GO and Back work in the locked Show view (that is what it is for); editing cues
    // does not. Backspace never fires a cue.
    Entry::new("cue.go", "GO: the next cue", G::Cues, S::Show, &[k(Key::Space)])
        .does(Action::CueGo)
        .menu(M::Output, 3)
        .show(),
    Entry::new("cue.back", "Back: the cue before", G::Cues, S::Show, &[k(Key::Space).shift()])
        .does(Action::CueBack)
        .menu(M::Output, 3)
        .show(),
    Entry::new("cue.release", "Release Follow Timers", G::Cues, S::Show, &[])
        .does(Action::CueRelease)
        .menu(M::Output, 3)
        .show(),
    Entry::new("cue.jump", "Jump to the typed cue", G::Cues, S::Show, &[]).does(Action::CueJump).show(),
    mouse(
        "cue.type",
        G::Cues,
        "Type a cue number, then Enter (Show view)",
        "Jump to that cue (Backspace removes a digit, Esc cancels)",
    ),
    Entry::new("cue.record", "Record Cue", G::Cues, S::Edit, &[]).does(Action::CueRecord(false)).menu(M::Output, 4),
    Entry::new("cue.record_selected", "Record Cue from Selected Surfaces", G::Cues, S::Edit, &[])
        .does(Action::CueRecord(true))
        .menu(M::Output, 4),
    Entry::new("cue.update", "Update Cue", G::Cues, S::Edit, &[]).does(Action::CueUpdate(false)).menu(M::Output, 4),
    mouse(
        "cue.click",
        G::Cues,
        "Click a cue in the Cues list",
        "Fire it on the outputs (LIVE; with Blind it is only picked)",
    ),
    mouse("cue.drag", G::Cues, "Drag a cue in the Cues list", "Reorder it (it is renumbered to fit)"),
    mouse("cue.shift", G::Cues, "Shift-click Record or Update", "Use only the selected surfaces"),
    // Output windows (their own keys, while one has the keyboard).
    Entry::new("outwin.blackout", "Blackout on / off", G::Outputs, S::OutputWindow, &[k(Key::B), cmd(Key::B)])
        .does(Action::Blackout)
        .show(),
    Entry::new(
        "outwin.unlock",
        "Unlock the show (press twice, or hold 1 s)",
        G::Outputs,
        S::OutputWindow,
        &[cmd(Key::L)],
    )
    .does(Action::UnlockKey)
    .show(),
    Entry::new(
        "outwin.leave",
        "Leave the projector's full-screen output",
        G::Outputs,
        S::OutputWindow,
        &[k(Key::Escape)],
    )
    .does(Action::LeaveOutput),
    // Room view.
    mouse("room.orbit", G::Room, "Drag on empty space", "Orbit"),
    mouse("room.zoom", G::Room, "Scroll", "Zoom"),
    mouse("room.select", G::Room, "Click a lit surface", "Select it"),
    mouse("room.lens", G::Room, "Click a lens", "Select that projector"),
    mouse("room.move", G::Room, "Shift-drag a lens", "Move the projector across the room"),
    mouse("room.point", G::Room, "Drag a point of the selected surface", "Move it across the walls"),
    // Scan and calibration.
    Entry::new("space.align", "Align Scan…", G::Space, S::Global, &[]).does(Action::AlignScan).menu(M::Output, 3),
    Entry::new("space.projector", "Calibrate Projector…", G::Space, S::Global, &[])
        .does(Action::CalibrateProjector)
        .menu(M::Output, 3),
    Entry::new("space.camera", "Calibrate Camera…", G::Space, S::Global, &[])
        .does(Action::CalibrateCamera)
        .menu(M::Output, 3),
    Entry::new("space.check", "Check Calibration", G::Space, S::Global, &[])
        .does(Action::CheckCalibration)
        .menu(M::Output, 3),
    Entry::new("space.align_camera", "Align Webcam to Projector…", G::Space, S::Global, &[])
        .does(Action::AlignCameraToProjector)
        .menu(M::Output, 3),
    Entry::new("space.draw", "Draw Surface on Scan…", G::Space, S::Global, &[])
        .does(Action::DrawOnScan)
        .menu(M::Surface, 4),
    Entry::new("space.capture", "Capture the tap point now (tap mode)", G::Space, S::Edit, &[k(Key::Space)])
        .does(Action::CaptureTap),
    mouse("space.pick", G::Space, "Click the scan or the room", "Put the point a calibration step asks for there"),
    mouse("space.find", G::Space, "Drag, scroll", "Orbit and zoom to find the spot, also while picking"),
    mouse("space.camera_pick", G::Space, "Click the camera picture", "Mark a feature, a floor mark or your feet"),
];

/// The entry of `id`.
pub fn entry(id: &str) -> Option<&'static Entry> {
    REGISTRY.iter().find(|e| e.id == id)
}

/// The first entry that does `action` (and has a key, if any has).
pub fn entry_of(action: Action) -> Option<&'static Entry> {
    let all = || REGISTRY.iter().filter(move |e| e.action == Some(action));
    all().find(|e| e.menu.is_some() || e.mac_menu.is_some()).or_else(|| all().next())
}

/// Whether `action` works in the locked Show view.
pub fn allowed_in_show(action: Action) -> bool {
    REGISTRY.iter().any(|e| e.action == Some(action) && e.in_show)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The registry's own checks (unique keys, every key handled, menus) are in `menubar_tests.rs`
    // and `shortcuts.rs`.
    #[test]
    fn lookups_and_the_show_lock() {
        assert_eq!(entry("edit.copy").and_then(|e| e.action), Some(Action::Copy));
        assert_eq!(entry_of(Action::Blackout).map(|e| e.id), Some("output.blackout_always"), "the menu's entry first");
        assert!(allowed_in_show(Action::Blackout) && allowed_in_show(Action::Unlock) && allowed_in_show(Action::Quit));
        assert!(allowed_in_show(Action::UnlockKey));
        assert!(!allowed_in_show(Action::Duplicate) && !allowed_in_show(Action::ResetPoint(1, 0)));
        for a in [Action::CueGo, Action::CueBack, Action::CueRelease, Action::CueJump] {
            assert!(allowed_in_show(a), "{a:?} works in Show");
        }
        for a in [Action::CueRecord(false), Action::CueRecord(true), Action::CueUpdate(false)] {
            assert!(!allowed_in_show(a), "{a:?} edits, so not in Show");
        }
        let quit = entry("app.quit").unwrap();
        assert_eq!((quit.label_for(true), quit.label_for(false)), ("Quit Lumencast", "Exit"));
        assert_eq!(quit.slot(true), Some((MenuId::App, 3)));
        assert_eq!(quit.slot(false), Some((MenuId::File, 4)));
    }
}
