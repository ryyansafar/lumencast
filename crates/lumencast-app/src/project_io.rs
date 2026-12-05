//! New, Open, Save, Save as, samples, autosave, backups, recovery and revert calibration, as
//! the editor uses them. The file logic itself lives in `autosave.rs` (tested without a UI).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lumencast_core::{sample, OutputTarget, Project};

use crate::app::App;
use crate::autosave::{self, AutosaveClock, Recovery};
use crate::hint::FirstLight;
use crate::state::View;
use crate::toasts::Toast;

/// How often the project file is checked for changes made outside the editor.
const EXTERNAL_CHECK_SECONDS: f64 = 2.0;

/// The editor's file bookkeeping.
#[derive(Default)]
pub struct Files {
    pub clock: AutosaveClock,
    /// What the last autosave (or load/save) wrote, so unchanged projects are not rewritten.
    pub written: Option<Project>,
    pub autosave_error: Option<String>,
    /// When the project first had unsaved changes, refreshed by every successful autosave.
    pub dirty_since: Option<f64>,
    /// The file's modification time when we last read or wrote it.
    pub known_mtime: Option<SystemTime>,
    pub checked_at: f64,
    /// The file changed on disk while open: Reload / Keep mine.
    pub external_change: bool,
    /// An autosave newer than the project, offered on launch.
    pub recovery: Option<Recovery>,
}

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Lumencast project", &["ron"])
}

impl App {
    /// Notes that `path` was just read or written, so the external-change check starts fresh.
    pub(crate) fn note_file(&mut self) {
        self.files.known_mtime = self.st.path.as_deref().and_then(autosave::modified_time);
        self.files.external_change = false;
        self.files.written = Some(self.st.project.clone());
        self.files.dirty_since = None;
        if let Some(p) = self.st.path.clone() {
            if self.prefs.note_recent(&p) {
                self.prefs.save(&self.data_dir);
            }
        }
    }

    /// Replaces the open project (New, Open, samples). Unsaved work stays in its autosave.
    pub(crate) fn load_project(&mut self, project: Project, path: Option<PathBuf>) {
        self.autosave_now();
        self.st.replace_project(project, path);
        self.first_light = FirstLight::default();
        self.ui.close_popovers();
        self.files.recovery = None;
        self.note_file();
    }

    pub fn new_project(&mut self) {
        self.load_project(sample::empty("Untitled"), None);
        self.st.status = "New project".into();
    }

    /// Opens a sample as an untitled project; `first_light` starts the three-step path.
    pub fn open_sample(&mut self, project: Project, target: Option<OutputTarget>, first_light: bool) {
        let mut project = project;
        if let Some(t) = target {
            project.projectors[0].target = t;
        }
        let name = project.name.clone();
        self.load_project(project, None);
        if first_light && !self.prefs.first_light_done {
            self.first_light = FirstLight::start(&self.st.project);
        }
        self.st.status = format!("Opened sample {name}");
    }

    pub fn open_dialog(&mut self) {
        if let Some(path) = dialog().pick_file() {
            self.open_path(path);
        }
    }

    pub fn open_path(&mut self, path: PathBuf) {
        match Project::load(&path) {
            Ok(p) => {
                let name = file_name(&path);
                self.load_project(p, Some(path));
                self.files.recovery = autosave::find_recovery(self.st.path.as_deref(), &self.data_dir);
                self.st.status = format!("Opened {name}");
            }
            Err(e) => {
                let text = format!("Could not open {}: {e}", file_name(&path));
                self.ui.toasts.push(Toast::error(&text));
                self.st.status = text;
            }
        }
    }

    /// Save (Cmd/Ctrl+S): to the project's file, or ask where for a new project.
    pub fn save(&mut self) {
        match self.st.path.clone() {
            Some(p) => {
                let _ = self.save_to(p);
            }
            None => self.save_as(),
        }
    }

    pub fn save_as(&mut self) {
        let suggested = self.st.path.as_deref().map_or_else(|| "show.ron".into(), file_name);
        if let Some(p) = dialog().set_file_name(suggested).save_file() {
            // Image paths are stored relative to the project's folder: keep them pointing at the
            // same files when the project is saved somewhere else.
            let from = self.st.path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
            if let Some(to) = p.parent().filter(|to| from.as_deref() != Some(*to)) {
                self.st.project.rebase_media(from.as_deref(), to);
            }
            let _ = self.save_to(p);
        }
    }

    /// Backs up the file on disk, writes the project and removes the autosave.
    pub fn save_to(&mut self, path: PathBuf) -> Result<(), String> {
        let backup = self.backup(&path);
        let old_autosave = self.st.path.clone();
        self.st.save(path.clone())?;
        autosave::remove_autosave(old_autosave.as_deref(), &self.data_dir);
        autosave::remove_autosave(Some(&path), &self.data_dir);
        self.files.autosave_error = None;
        self.note_file();
        self.st.status = match backup {
            Some(_) => format!("Saved {} · Backup made", autosave::clock_now()),
            None => format!("Saved {}", autosave::clock_now()),
        };
        Ok(())
    }

    /// Copies the file at `path` (if any) into its backup folder.
    fn backup(&mut self, path: &Path) -> Option<PathBuf> {
        match autosave::make_backup(path, &autosave::stamp_now()) {
            Ok(made) => made,
            Err(e) => {
                log::warn!("backup of {} failed: {e}", path.display());
                None
            }
        }
    }

    /// Writes the autosave now if there is anything new to keep.
    pub fn autosave_now(&mut self) {
        if !self.st.dirty || self.files.written.as_ref() == Some(&self.st.project) {
            return;
        }
        match autosave::write_autosave(&self.st.project, self.st.path.as_deref(), &self.data_dir) {
            Ok(_) => {
                self.files.written = Some(self.st.project.clone());
                self.files.autosave_error = None;
                self.files.dirty_since = Some(self.now);
            }
            Err(e) => self.files.autosave_error = Some(e),
        }
    }

    /// Call every frame: autosaves every 30 s while there are unsaved changes and watches the
    /// project file for changes made elsewhere.
    pub fn file_tick(&mut self, now: f64) {
        if self.st.dirty {
            self.files.dirty_since.get_or_insert(now);
        } else {
            self.files.dirty_since = None;
        }
        let pending = self.st.dirty && self.files.written.as_ref() != Some(&self.st.project);
        if self.files.clock.due(now, pending) {
            self.autosave_now();
        }
        if now - self.files.checked_at >= EXTERNAL_CHECK_SECONDS {
            self.files.checked_at = now;
            let mtime = self.st.path.as_deref().and_then(autosave::modified_time);
            if mtime.is_some() && self.files.known_mtime.is_some() && mtime != self.files.known_mtime {
                self.files.external_change = true;
            }
        }
    }

    /// Show: autosave and back up on entry (§4.11), then lock.
    pub fn enter_show(&mut self, now: f64) {
        if self.st.view == View::Show {
            return;
        }
        self.autosave_now();
        if let Some(path) = self.st.path.clone() {
            self.backup(&path);
        }
        self.canvas = Default::default();
        self.ui.close_popovers();
        self.st.view = View::Show;
        self.show.enter(now);
        self.st.status = "Show started · locked".into();
        let running = crate::prefs::ShowRunning { project: self.st.path.clone() };
        self.prefs.note_show(&self.data_dir, Some(running));
    }

    pub fn unlock(&mut self) {
        if self.st.view == View::Show {
            self.st.view = View::Map;
            self.show.hold = 0.0;
            self.show.unlock_key = Default::default();
            self.st.status = "Unlocked".into();
            self.prefs.note_show(&self.data_dir, None);
        }
    }

    /// The external-change bar's Reload.
    pub fn reload_from_disk(&mut self) {
        if let Some(path) = self.st.path.clone() {
            self.open_path(path);
        }
    }

    /// The external-change bar's Keep mine: the next Save overwrites the file.
    pub fn keep_mine(&mut self) {
        self.files.known_mtime = self.st.path.as_deref().and_then(autosave::modified_time);
        self.files.external_change = false;
        self.st.dirty = true;
    }

    /// The recovery bar's Restore: the autosaved project comes back, unsaved.
    pub fn restore_recovery(&mut self) {
        self.prefs.note_show(&self.data_dir, None);
        let Some(rec) = self.files.recovery.take() else { return };
        match Project::load(&rec.autosave) {
            Ok(p) => {
                let path = self.st.path.clone();
                self.st.replace_project(p, path);
                self.st.dirty = true;
                self.files.written = Some(self.st.project.clone());
                self.st.status = format!("Restored your work from {}", autosave::clock(rec.modified));
            }
            Err(e) => self.st.status = format!("Could not restore the autosave: {e}"),
        }
    }

    pub fn discard_recovery(&mut self) {
        if self.files.recovery.take().is_some() {
            autosave::remove_autosave(self.st.path.as_deref(), &self.data_dir);
        }
        self.prefs.note_show(&self.data_dir, None);
    }

    /// The recovery bar after a crash during the show: restore the autosave and lock again.
    pub fn restore_into_show(&mut self) {
        self.restore_recovery();
        let now = self.now;
        self.enter_show(now);
    }

    /// The bar after a crash during the show with nothing unsaved: lock the show again.
    pub fn back_to_show(&mut self) {
        let now = self.now;
        self.enter_show(now);
    }

    /// Revert calibration: `projector`'s surface shapes from `backup`, as one undo step.
    pub fn revert_calibration(&mut self, projector: u32, backup: &autosave::Backup) {
        let old = match Project::load(&backup.path) {
            Ok(p) => p,
            Err(e) => return self.st.status = format!("Could not read the backup: {e}"),
        };
        let mut next = self.st.project.clone();
        if autosave::revert_calibration(&mut next, &old, projector) == 0 {
            self.st.status = format!("P{projector} already matches that backup");
            return;
        }
        self.st.checkpoint();
        self.st.project = next;
        let text = format!("P{projector} calibration restored from {}", backup.label(&autosave::today()));
        self.ui.toasts.push(Toast::undo(&text, self.st.undo_depth()));
        self.st.status = text;
    }
}

pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Opens the system file manager at `path`.
pub fn show_in_folder(path: &Path) {
    let result = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg("-R").arg(path).spawn()
    } else if cfg!(windows) {
        std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn()
    };
    if let Err(e) = result {
        log::warn!("could not open the folder: {e}");
    }
}
