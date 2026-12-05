//! Editing the selection: select all / invert / same source, delete, duplicate, copy and paste
//! (surfaces or just their look), hide, lock, Make mask / Make normal surface and stacking order (shape operations are in
//! `edit_shape.rs`). Every change is exactly one undo step, however many surfaces it
//! touches, and sets the bottom bar's status text. Locked surfaces keep their shape: drags,
//! nudges and the shape operations skip them (look, order, hide and delete still apply).

use glam::Vec2;
use lumencast_core::{React, Role, Shape, Source, Surface};
use lumencast_render::guides::pixels_to_norm;
use serde::{Deserialize, Serialize};

use crate::state::EditorState;

/// How far a paste or a duplicate lands from the original, in projector pixels.
pub const PASTE_OFFSET_PX: f32 = 10.0;
/// Marks clipboard text written by Lumencast.
const CLIPBOARD_TAG: u32 = 1;

/// What a surface shows, without its shape: Copy look / Paste look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LookClip {
    pub source: Source,
    pub react: Option<React>,
    pub opacity: f32,
}

impl LookClip {
    fn of(s: &Surface) -> Self {
        Self { source: s.source.clone(), react: s.react.clone(), opacity: s.opacity }
    }

    fn apply(&self, s: &mut Surface) {
        s.source = self.source.clone();
        s.react = self.react.clone();
        s.opacity = self.opacity;
    }
}

/// The editor's clipboard. It is also put on the system clipboard as RON text, so surfaces can
/// be pasted into another Lumencast window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Clipboard {
    lumencast_clipboard: u32,
    pub surfaces: Vec<Surface>,
    pub look: Option<LookClip>,
    /// Pastes since the last copy: each lands another offset further.
    #[serde(skip)]
    pastes: u32,
}

impl Clipboard {
    /// The RON text for the system clipboard.
    pub fn to_text(&self) -> String {
        let tagged = Clipboard { lumencast_clipboard: CLIPBOARD_TAG, ..self.clone() };
        ron::ser::to_string_pretty(&tagged, ron::ser::PrettyConfig::new()).unwrap_or_default()
    }

    /// Reads text from the system clipboard; `None` unless Lumencast wrote it.
    pub fn from_text(text: &str) -> Option<Clipboard> {
        let clip: Clipboard = ron::from_str(text.trim()).ok()?;
        (clip.lumencast_clipboard == CLIPBOARD_TAG).then_some(clip)
    }

    /// Takes surfaces and look from text pasted from the system clipboard (another window),
    /// unless they are what this clipboard holds already.
    pub fn adopt(&mut self, other: Clipboard) {
        if other.surfaces != self.surfaces || other.look != self.look {
            *self = Clipboard { pastes: 0, ..other };
        }
    }
}

/// Stacking order changes (`]`, `[`, Shift+`]`, Shift+`[`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Forward,
    Backward,
    Front,
    Back,
}

pub(crate) fn plural(n: usize) -> String {
    if n == 1 {
        "1 surface".into()
    } else {
        format!("{n} surfaces")
    }
}

impl EditorState {
    /// Ids of the current projector's surfaces, bottom to top.
    pub fn surface_ids(&self) -> Vec<u32> {
        self.current().surfaces.iter().map(|s| s.id).collect()
    }

    /// The selected surfaces, bottom to top.
    pub fn selected_surfaces(&self) -> Vec<&Surface> {
        self.current().surfaces.iter().filter(|s| self.selection.contains(s.id)).collect()
    }

    /// Selected surfaces whose shape may change (not locked).
    pub(crate) fn movable(&self) -> Vec<u32> {
        self.selected_surfaces().iter().filter(|s| !s.locked).map(|s| s.id).collect()
    }

    /// Selects every surface of the projector being edited (Cmd/Ctrl+A).
    pub fn select_all(&mut self) {
        self.selection.set(self.surface_ids());
        self.status = format!("Selected {}", plural(self.selection.len()));
    }

    pub fn deselect_all(&mut self) {
        self.selection.clear();
    }

    /// Cmd/Ctrl+Shift+I.
    pub fn invert_selection(&mut self) {
        self.selection.invert(&self.surface_ids());
        self.status = format!("Selected {}", plural(self.selection.len()));
    }

    /// Selects every surface that shows the same thing as the primary one.
    pub fn select_same_source(&mut self) {
        let Some(src) = self.primary().and_then(|id| self.project.surface(id)).map(|s| s.source.clone()) else {
            return;
        };
        let same = |s: &Source| {
            s.kind == src.kind && (s.kind != lumencast_core::SourceKind::Pattern || s.pattern == src.pattern)
        };
        let ids: Vec<u32> = self.current().surfaces.iter().filter(|s| same(&s.source)).map(|s| s.id).collect();
        let primary = self.selection.primary();
        self.selection.set(ids.into_iter().filter(|id| Some(*id) != primary).chain(primary));
        self.status = format!("Selected {} showing {}", plural(self.selection.len()), src.describe());
    }

    /// Deletes the selected surfaces as one undo step. Returns the toast text.
    pub fn delete_selected(&mut self) -> Option<String> {
        let ids: Vec<u32> = self.selected_surfaces().iter().map(|s| s.id).collect();
        let text = match ids.as_slice() {
            [] => return None,
            [id] => format!("{} deleted", self.project.surface(*id)?.name),
            many => format!("{} deleted", plural(many.len())),
        };
        self.checkpoint();
        for id in &ids {
            self.project.remove_surface(*id);
        }
        self.selection.clear();
        self.status = text.clone();
        Some(text)
    }

    /// Adds a copy of `src` with `shape` to the projector being edited. Returns the new id.
    fn add_copy(&mut self, src: &Surface, shape: Shape, name: &str) -> Option<u32> {
        let pid = self.projector;
        let id = match &shape {
            Shape::Quad { corners } => self.project.add_quad(pid, name, *corners),
            Shape::Polygon { points } => self.project.add_polygon(pid, name, points.clone()),
        }
        .ok()?;
        let s = self.project.surface_mut(id)?;
        *s = Surface { id, name: s.name.clone(), shape, ..src.clone() };
        Some(id)
    }

    /// `PASTE_OFFSET_PX` projector pixels right and down, `times` over.
    fn offset(&self, times: u32) -> Vec2 {
        let p = self.current();
        let px = PASTE_OFFSET_PX * times as f32;
        pixels_to_norm(px, px, [p.width, p.height])
    }

    /// Adds copies of `sources` (as one undo step) and selects them.
    fn add_copies(&mut self, sources: &[Surface], delta: Vec2, suffix: &str) -> usize {
        if sources.is_empty() {
            return 0;
        }
        self.checkpoint();
        let added: Vec<u32> = sources
            .iter()
            .filter_map(|s| self.add_copy(s, s.shape.translated(delta), &format!("{}{suffix}", s.name)))
            .collect();
        self.selection.set(added.iter().copied());
        added.len()
    }

    /// Cmd/Ctrl+D: copies of every selected surface, 10 px to the right and down.
    pub fn duplicate_selected(&mut self) {
        let sources: Vec<Surface> = self.selected_surfaces().into_iter().cloned().collect();
        let n = self.add_copies(&sources, self.offset(1), " copy");
        if n > 0 {
            self.status = format!("Duplicated {}", plural(n));
        }
    }

    /// Cmd/Ctrl+C: the selected surfaces (shape and look) and the primary's look.
    pub fn copy_selected(&mut self) -> bool {
        let surfaces: Vec<Surface> = self.selected_surfaces().into_iter().cloned().collect();
        if surfaces.is_empty() {
            return false;
        }
        let look = self.primary().and_then(|id| self.project.surface(id)).map(LookClip::of);
        self.status = format!("Copied {}", plural(surfaces.len()));
        self.clipboard = Clipboard { surfaces, look, ..Clipboard::default() };
        true
    }

    /// Cmd/Ctrl+V: the copied surfaces onto the projector being edited, each paste another
    /// 10 px to the right and down. Returns how many were added.
    pub fn paste(&mut self) -> usize {
        let sources = self.clipboard.surfaces.clone();
        let delta = self.offset(self.clipboard.pastes + 1);
        let n = self.add_copies(&sources, delta, "");
        if n > 0 {
            self.clipboard.pastes += 1;
            self.status = format!("Pasted {}", plural(n));
        }
        n
    }

    /// Cmd/Ctrl+Alt+C: what the primary surface shows.
    pub fn copy_look(&mut self) -> bool {
        let Some(s) = self.primary().and_then(|id| self.project.surface(id)) else { return false };
        self.status = format!("Copied the look of {}", s.name);
        self.clipboard.look = Some(LookClip::of(s));
        true
    }

    /// Cmd/Ctrl+Alt+V: the copied look onto every selected surface. Returns how many changed.
    pub fn paste_look(&mut self) -> usize {
        let Some(look) = self.clipboard.look.clone() else { return 0 };
        let ids: Vec<u32> = self.selected_surfaces().iter().map(|s| s.id).collect();
        let changed = |st: &EditorState, id: u32| {
            st.project.surface(id).is_some_and(|s| {
                let mut t = s.clone();
                look.apply(&mut t);
                t != *s
            })
        };
        let ids: Vec<u32> = ids.into_iter().filter(|id| changed(self, *id)).collect();
        if ids.is_empty() {
            return 0;
        }
        self.checkpoint();
        for id in &ids {
            if let Some(s) = self.project.surface_mut(*id) {
                look.apply(s);
            }
        }
        self.status = format!("Pasted the look onto {}", plural(ids.len()));
        ids.len()
    }

    /// Applies `f` to every selected surface as one undo step (none if nothing would change).
    pub(crate) fn change_selected(&mut self, ids: &[u32], f: impl Fn(&mut Surface)) -> bool {
        let differs = ids.iter().filter_map(|id| self.project.surface(*id)).any(|s| {
            let mut t = s.clone();
            f(&mut t);
            t != *s
        });
        if !differs {
            return false;
        }
        self.checkpoint();
        for id in ids {
            if let Some(s) = self.project.surface_mut(*id) {
                f(s);
            }
        }
        true
    }

    /// H: hides the selected surfaces, or shows them all if every one is hidden already.
    pub fn toggle_hidden(&mut self) {
        let ids: Vec<u32> = self.selected_surfaces().iter().map(|s| s.id).collect();
        let hide = self.selected_surfaces().iter().any(|s| s.enabled);
        if self.change_selected(&ids, |s| s.enabled = !hide) {
            self.status = format!("{} {}", if hide { "Hid" } else { "Showing" }, plural(ids.len()));
        }
    }

    /// L: locks the selected surfaces, or unlocks them all if every one is locked already.
    pub fn toggle_locked(&mut self) {
        let ids: Vec<u32> = self.selected_surfaces().iter().map(|s| s.id).collect();
        let lock = self.selected_surfaces().iter().any(|s| !s.locked);
        if self.change_selected(&ids, |s| s.locked = lock) {
            self.status = format!("{} {}", if lock { "Locked" } else { "Unlocked" }, plural(ids.len()));
        }
    }

    /// Make mask / Make normal surface: turns the selected surfaces into masks, or back into content
    /// if every one is a mask already. Locked surfaces change too (their shape stays).
    pub fn toggle_mask(&mut self) {
        let ids: Vec<u32> = self.selected_surfaces().iter().map(|s| s.id).collect();
        let role = if self.selected_surfaces().iter().any(|s| !s.is_mask()) { Role::Mask } else { Role::Content };
        if self.change_selected(&ids, |s| s.role = role) {
            self.status = match (role, ids.as_slice()) {
                (Role::Mask, [id]) => format!("S{id} is a mask: it stays black over everything on its projector."),
                (Role::Content, [id]) => format!("S{id} shows its source again."),
                (Role::Mask, _) => {
                    format!("{} are masks: black over everything on their projector.", plural(ids.len()))
                }
                (Role::Content, _) => format!("{} show their source again.", plural(ids.len())),
            };
        }
    }

    /// Changes the stacking order of the selected surfaces, keeping their order among
    /// themselves. One undo step; nothing happens if the order would not change.
    pub fn reorder(&mut self, order: Order) {
        let sel: Vec<bool> = self.current().surfaces.iter().map(|s| self.selection.contains(s.id)).collect();
        let mut idx: Vec<usize> = (0..sel.len()).collect();
        let picked = |i: &usize| sel[*i];
        match order {
            Order::Front => idx.sort_by_key(picked),
            Order::Back => idx.sort_by_key(|i| !picked(i)),
            Order::Forward => {
                for i in (0..idx.len().saturating_sub(1)).rev() {
                    if sel[idx[i]] && !sel[idx[i + 1]] {
                        idx.swap(i, i + 1);
                    }
                }
            }
            Order::Backward => {
                for i in 1..idx.len() {
                    if sel[idx[i]] && !sel[idx[i - 1]] {
                        idx.swap(i, i - 1);
                    }
                }
            }
        }
        if idx.iter().enumerate().all(|(a, b)| a == *b) {
            return;
        }
        self.checkpoint();
        let p = self.current_mut();
        let old = std::mem::take(&mut p.surfaces);
        p.surfaces = idx.into_iter().map(|i| old[i].clone()).collect();
        self.status = match order {
            Order::Forward => "Brought forward",
            Order::Backward => "Sent backward",
            Order::Front => "Brought to front",
            Order::Back => "Sent to back",
        }
        .into();
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
