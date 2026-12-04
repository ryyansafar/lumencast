//! Editor state: the open project, selection, active tool, undo history and file path.

use std::borrow::Cow;
use std::path::PathBuf;

use lumencast_core::{Project, Projector};

use crate::edit::Clipboard;
use crate::selection::Selection;

const MAX_UNDO: usize = 200;

/// One undo step: the project and the selection it was made with, so undo brings both back
/// (undoing a delete selects the surfaces again).
struct Step {
    project: Project,
    selection: Selection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Click to select, drag points to adjust, drag inside a surface to move it.
    Select,
    /// Drag out a rectangle to create a four-corner surface.
    Rect,
    /// Click points to draw any shape; click the first point, double-click or Enter to finish.
    Pen,
    /// Like Rectangle (drag) or Draw shape (click points), but the new surface is a mask.
    Mask,
}

/// A handle of the surface being edited: a point, or an edge (from point `i` to the next).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Point(usize),
    Edge(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Flat view of the projector image, where surfaces are drawn and adjusted.
    Map,
    /// The virtual projector inside a 3D room, for practising without hardware.
    Room,
    /// The locked show screen: nothing changes until it is unlocked (blackout excepted).
    Show,
}

pub struct EditorState {
    pub project: Project,
    /// Projector being edited (its image is shown on the canvas).
    pub projector: u32,
    /// Selected surfaces (all on the projector being edited) and points. Runtime only.
    pub selection: Selection,
    /// Surfaces and a look copied with Cmd/Ctrl+C and Cmd/Ctrl+Alt+C. Runtime only; kept when
    /// another project is opened, so surfaces can be pasted into it.
    pub clipboard: Clipboard,
    pub tool: Tool,
    pub view: View,
    pub advanced: bool,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// The last event, shown at the left of the bottom bar.
    pub status: String,
    /// Global blackout: every output black, whatever each projector's own switch says. Live
    /// show state only: never saved and never changed by undo.
    pub blackout: bool,
    /// Draw the surface being edited onto the projector outputs (Map and Room only). Editor
    /// state only: never saved, on for every new editor.
    pub guides: bool,
    in_gesture: bool,
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl EditorState {
    pub fn new(project: Project, path: Option<PathBuf>) -> Self {
        let projector = project.projectors[0].id;
        let mut selection = Selection::default();
        selection.set(project.projectors[0].surfaces.first().map(|s| s.id));
        Self {
            project,
            projector,
            selection,
            clipboard: Clipboard::default(),
            tool: Tool::Select,
            view: View::Map,
            advanced: false,
            path,
            dirty: false,
            status: "Ready".into(),
            blackout: false,
            guides: true,
            in_gesture: false,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// True in the Show view: no edits until it is unlocked.
    pub fn locked(&self) -> bool {
        self.view == View::Show
    }

    /// Whether `projector`'s output is black right now (global or its own blackout).
    pub fn blacked_out(&self, projector: &Projector) -> bool {
        self.blackout || projector.blackout
    }

    /// The surface picked last (the one the Look section previews), if it still exists.
    pub fn primary(&self) -> Option<u32> {
        self.selection.primary().filter(|id| self.project.surface(*id).is_some())
    }

    /// The surface whose points are being edited: the only selected one, unless it is locked.
    pub fn edit_surface(&self) -> Option<u32> {
        let id = self.selection.single()?;
        self.project.surface(id).filter(|s| !s.locked).map(|s| s.id)
    }

    /// The selected points of the edit surface (clicked, Shift-clicked or picked with Tab).
    pub fn selected_points(&self) -> Vec<usize> {
        let Some(n) = self.edit_surface().and_then(|id| self.project.surface(id)).map(|s| s.shape.points().len())
        else {
            return Vec::new();
        };
        self.selection.points().iter().copied().filter(|i| *i < n).collect()
    }

    /// The active point of the edit surface (picked last), if any.
    pub fn selected_point(&self) -> Option<usize> {
        self.selected_points().last().copied()
    }

    /// The picked edge of the edit surface (from point `i` to the next one), if any.
    pub fn picked_edge(&self) -> Option<usize> {
        let n = self.edit_surface().and_then(|id| self.project.surface(id)).map(|s| s.shape.points().len())?;
        self.selection.edge().filter(|e| *e < n)
    }

    /// Tab / Shift+Tab: picks the next (or previous) handle of the selected surface: its corners,
    /// then its edges. Returns the handle picked.
    pub fn cycle_handle(&mut self, forward: bool) -> Option<Handle> {
        let id = self.edit_surface()?;
        let n = self.project.surface(id)?.shape.points().len();
        if n == 0 {
            return None;
        }
        let current = match (self.picked_edge(), self.selected_point()) {
            (Some(e), _) => Some(n + e),
            (None, p) => p,
        };
        let next = match (current, forward) {
            (Some(i), true) => (i + 1) % (2 * n),
            (Some(i), false) => (i + 2 * n - 1) % (2 * n),
            (None, true) => 0,
            (None, false) => 2 * n - 1,
        };
        Some(if next < n {
            self.selection.select_point(next);
            Handle::Point(next)
        } else {
            self.selection.select_edge(next - n, n);
            Handle::Edge(next - n)
        })
    }

    /// The project as the outputs should show it: with the global blackout applied.
    pub fn output_project(&self) -> Cow<'_, Project> {
        if !self.blackout {
            return Cow::Borrowed(&self.project);
        }
        let mut p = self.project.clone();
        p.projectors.iter_mut().for_each(|p| p.blackout = true);
        Cow::Owned(p)
    }

    /// True if the bottom bar's status text reports a failure (shown in red).
    pub fn status_is_error(&self) -> bool {
        ["Could not", "Can't", "error"].iter().any(|p| self.status.starts_with(p))
    }

    /// Number of undo steps, so an Undo action in a toast can check nothing came after it.
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// Call before any change so it can be undone.
    pub fn checkpoint(&mut self) {
        self.undo.push(Step { project: self.project.clone(), selection: self.selection.clone() });
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    /// Like `checkpoint`, but a continuous drag (slider, colour picker) makes only one undo step.
    pub fn checkpoint_gesture(&mut self, using_pointer: bool) {
        if !using_pointer {
            self.checkpoint();
        } else if !self.in_gesture {
            self.checkpoint();
            self.in_gesture = true;
        }
    }

    /// Call once per frame.
    pub fn end_frame(&mut self, using_pointer: bool) {
        if !using_pointer {
            self.in_gesture = false;
        }
    }

    /// Undo and redo never change blackout: that is live show state, not an edit. They bring
    /// back the selection the step was made with.
    pub fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            let current = self.swap_step(prev);
            self.redo.push(current);
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            let current = self.swap_step(next);
            self.undo.push(current);
        }
    }

    fn swap_step(&mut self, mut step: Step) -> Step {
        step.project.keep_blackout_from(&self.project);
        let project = std::mem::replace(&mut self.project, step.project);
        let selection = std::mem::replace(&mut self.selection, step.selection);
        self.fix_selection();
        self.dirty = true;
        Step { project, selection }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Keeps the projector and the selection pointing at things that exist: the editor follows
    /// the primary surface to its projector, and surfaces elsewhere or gone are let go of.
    pub fn fix_selection(&mut self) {
        if self.project.projector(self.projector).is_none() {
            self.projector = self.project.projectors[0].id;
        }
        if let Some(owner) = self.selection.primary().and_then(|id| self.project.owner_of(id)) {
            self.projector = owner;
        }
        let here: Vec<u32> = self.current().surfaces.iter().map(|s| s.id).collect();
        self.selection.retain(|id| here.contains(&id));
    }

    /// The projector being edited.
    pub fn current(&self) -> &Projector {
        self.project.projector(self.projector).unwrap_or(&self.project.projectors[0])
    }

    pub fn current_mut(&mut self) -> &mut Projector {
        let id = self.projector;
        let idx = self.project.projectors.iter().position(|p| p.id == id).unwrap_or(0);
        &mut self.project.projectors[idx]
    }

    pub fn select_projector(&mut self, id: u32) {
        if self.project.projector(id).is_some() && id != self.projector {
            self.projector = id;
            self.selection.clear();
            self.fix_selection();
        }
    }

    /// Selects just this surface (and switches to its projector), or nothing.
    pub fn select_surface(&mut self, id: Option<u32>) {
        match id.filter(|s| self.project.surface(*s).is_some()) {
            Some(id) => {
                if let Some(owner) = self.project.owner_of(id) {
                    self.projector = owner;
                }
                self.selection.select_only(id);
            }
            None => self.selection.clear(),
        }
    }

    /// Opens another project. Advanced, guides, the clipboard and the global blackout (live
    /// state) carry over, and so does the view unless it was the locked show.
    pub fn replace_project(&mut self, project: Project, path: Option<PathBuf>) {
        let view = if self.view == View::Show { View::Map } else { self.view };
        let (advanced, blackout, guides) = (self.advanced, self.blackout, self.guides);
        let clipboard = std::mem::take(&mut self.clipboard);
        *self = Self { advanced, blackout, guides, view, clipboard, ..Self::new(project, path) };
    }

    /// Writes the project to `path`. Returns the error text on failure.
    pub fn save(&mut self, path: PathBuf) -> Result<(), String> {
        match self.project.save(&path) {
            Ok(()) => {
                self.path = Some(path);
                self.dirty = false;
                Ok(())
            }
            Err(e) => {
                self.status = format!("Could not save: {e}");
                Err(e.to_string())
            }
        }
    }

    /// The project's file name without the folder, or `Untitled`.
    pub fn file_name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |s| s.to_string_lossy().to_string())
    }

    pub fn title(&self) -> String {
        format!("Lumencast — {}{}", self.file_name(), if self.dirty { " •" } else { "" })
    }
}
