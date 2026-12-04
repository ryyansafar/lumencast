//! Editor state: the open project, selection, active tool, undo history and file path.

use std::borrow::Cow;
use std::path::PathBuf;

use lumencast_core::{Project, Projector};

const MAX_UNDO: usize = 200;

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
    pub selected: Option<u32>,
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
    /// The point picked with Tab (surface id, point index); arrows then nudge just that point.
    /// Only counts while that surface is selected.
    pub point: Option<(u32, usize)>,
    in_gesture: bool,
    undo: Vec<Project>,
    redo: Vec<Project>,
}

impl EditorState {
    pub fn new(project: Project, path: Option<PathBuf>) -> Self {
        let projector = project.projectors[0].id;
        let selected = project.projectors[0].surfaces.first().map(|s| s.id);
        Self {
            project,
            projector,
            selected,
            tool: Tool::Select,
            view: View::Map,
            advanced: false,
            path,
            dirty: false,
            status: "Ready".into(),
            blackout: false,
            guides: true,
            point: None,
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

    /// The point index picked with Tab on the selected surface, if any.
    pub fn selected_point(&self) -> Option<usize> {
        let (id, index) = self.point?;
        let s = self.project.surface(id).filter(|_| self.selected == Some(id))?;
        (index < s.shape.points().len()).then_some(index)
    }

    /// Tab / Shift+Tab: picks the next (or previous) point of the selected surface. Returns the
    /// new index.
    pub fn cycle_point(&mut self, forward: bool) -> Option<usize> {
        let id = self.selected?;
        let n = self.project.surface(id)?.shape.points().len();
        if n == 0 {
            return None;
        }
        let next = match (self.selected_point(), forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        self.point = Some((id, next));
        Some(next)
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
        self.undo.push(self.project.clone());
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

    /// Undo and redo never change blackout: that is live show state, not an edit.
    pub fn undo(&mut self) {
        if let Some(mut prev) = self.undo.pop() {
            prev.keep_blackout_from(&self.project);
            self.redo.push(std::mem::replace(&mut self.project, prev));
            self.fix_selection();
            self.dirty = true;
        }
    }

    pub fn redo(&mut self) {
        if let Some(mut next) = self.redo.pop() {
            next.keep_blackout_from(&self.project);
            self.undo.push(std::mem::replace(&mut self.project, next));
            self.fix_selection();
            self.dirty = true;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn fix_selection(&mut self) {
        if self.project.projector(self.projector).is_none() {
            self.projector = self.project.projectors[0].id;
        }
        if self.selected.is_some_and(|id| self.project.owner_of(id) != Some(self.projector)) {
            self.selected = self.current().surfaces.last().map(|s| s.id);
        }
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
            self.selected = None;
            self.fix_selection();
        }
    }

    /// Selects a surface (and switches to its projector).
    pub fn select_surface(&mut self, id: Option<u32>) {
        if let Some(owner) = id.and_then(|s| self.project.owner_of(s)) {
            self.projector = owner;
        }
        self.selected = id;
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected {
            self.checkpoint();
            self.project.remove_surface(id);
            self.selected = None;
            self.fix_selection();
            self.status = format!("Deleted surface S{id}");
        }
    }

    /// Opens another project. Advanced, guides and the global blackout (live state) carry over,
    /// and so does the view unless it was the locked show.
    pub fn replace_project(&mut self, project: Project, path: Option<PathBuf>) {
        let view = if self.view == View::Show { View::Map } else { self.view };
        let (advanced, blackout, guides) = (self.advanced, self.blackout, self.guides);
        *self = Self { advanced, blackout, guides, view, ..Self::new(project, path) };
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
