//! Autosave, backups, crash recovery and revert calibration (design spec §4.10). No UI code:
//! the editor calls these and shows the results.
//!
//! * Autosave: while there are unsaved changes, `{name}.ron.autosave` is written beside the
//!   project every 30 s and when the show starts (untitled projects: the app data folder). The
//!   real file is only ever written by Save.
//! * Backups: every Save and every show start copies the file on disk to
//!   `{name}.backups/{name} 2026-12-15 21-03-10.ron`; the newest 30 are kept.
//! * Recovery: an autosave newer than its project means the editor closed without saving.
//! * Revert calibration: copies one projector's surface shapes from a backup, nothing else.
//!
//! Every write goes to a temp file first and is then renamed, so a crash never leaves a
//! half-written file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lumencast_core::Project;

/// Seconds between autosaves while there are unsaved changes.
pub const AUTOSAVE_SECONDS: f64 = 30.0;
/// Backups kept per project.
pub const KEEP_BACKUPS: usize = 30;
const UNTITLED_AUTOSAVE: &str = "Untitled.ron.autosave";

/// Where the autosave of `project` goes (`None`: an untitled project, in `data_dir`).
pub fn autosave_path(project: Option<&Path>, data_dir: &Path) -> PathBuf {
    match project {
        Some(p) => {
            let mut name = p.as_os_str().to_owned();
            name.push(".autosave");
            PathBuf::from(name)
        }
        None => data_dir.join(UNTITLED_AUTOSAVE),
    }
}

/// Writes `text` to `path` through a temp file and a rename. Creates the folder if needed.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

/// Decides when to autosave: `AUTOSAVE_SECONDS` after the first change that has not been
/// written yet, then again every `AUTOSAVE_SECONDS` while more changes come in.
#[derive(Default, Debug)]
pub struct AutosaveClock {
    since: Option<f64>,
}

impl AutosaveClock {
    /// Call every frame. `pending` is true while the project differs from the last autosave
    /// (and from the file). Returns true when an autosave should be written now.
    pub fn due(&mut self, now: f64, pending: bool) -> bool {
        if !pending {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if now - since >= AUTOSAVE_SECONDS {
            self.since = None;
            return true;
        }
        false
    }
}

/// Writes the autosave for `project`.
pub fn write_autosave(project: &Project, path: Option<&Path>, data_dir: &Path) -> Result<PathBuf, String> {
    let file = autosave_path(path, data_dir);
    let text = project.to_ron().map_err(|e| e.to_string())?;
    write_atomic(&file, &text).map_err(|e| describe_io(&e))?;
    Ok(file)
}

/// Removes the autosave (after a Save, or when the user discards it).
pub fn remove_autosave(path: Option<&Path>, data_dir: &Path) {
    let file = autosave_path(path, data_dir);
    if let Err(e) = fs::remove_file(&file) {
        if e.kind() != io::ErrorKind::NotFound {
            log::warn!("could not remove {}: {e}", file.display());
        }
    }
}

/// A short reason for an I/O error, e.g. "disk is full".
pub fn describe_io(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::StorageFull => "disk is full".into(),
        io::ErrorKind::PermissionDenied => "permission denied".into(),
        io::ErrorKind::ReadOnlyFilesystem => "the disk is read-only".into(),
        _ => e.to_string(),
    }
}

/// An autosave that is newer than its project: the editor closed without saving.
#[derive(Clone, Debug, PartialEq)]
pub struct Recovery {
    pub autosave: PathBuf,
    pub modified: SystemTime,
}

/// Finds an autosave newer than `project` (or any autosave of an untitled project).
pub fn find_recovery(project: Option<&Path>, data_dir: &Path) -> Option<Recovery> {
    let autosave = autosave_path(project, data_dir);
    let modified = fs::metadata(&autosave).and_then(|m| m.modified()).ok()?;
    if let Some(saved) = project.and_then(modified_time) {
        if saved >= modified {
            return None;
        }
    }
    Some(Recovery { autosave, modified })
}

pub fn modified_time(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The backup folder of a project: `{name}.backups` beside it.
pub fn backup_dir(project: &Path) -> PathBuf {
    project.with_file_name(format!("{}.backups", stem(project)))
}

fn stem(project: &Path) -> String {
    project.file_stem().map_or_else(|| "project".into(), |s| s.to_string_lossy().into_owned())
}

/// One backup file.
#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    /// `2026-12-15 21-03-10`, from the file name (sorts by time).
    pub stamp: String,
}

impl Backup {
    /// `21:03` for today's backups, else `12 Dec 21:03`.
    pub fn label(&self, today: &str) -> String {
        let (date, time) = self.stamp.split_once(' ').unwrap_or((&self.stamp, ""));
        let hm = time.get(..5).unwrap_or(time).replace('-', ":");
        if date == today {
            return hm;
        }
        let month = date.get(5..7).and_then(|m| m.parse::<usize>().ok()).filter(|m| (1..=12).contains(m));
        let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        match (month, date.get(8..10)) {
            (Some(m), Some(d)) => format!("{} {} {hm}", d.trim_start_matches('0'), names[m - 1]),
            _ => format!("{date} {hm}"),
        }
    }
}

/// Backups of `project`, newest first.
pub fn list_backups(project: &Path) -> Vec<Backup> {
    let prefix = format!("{} ", stem(project));
    let Ok(entries) = fs::read_dir(backup_dir(project)) else { return Vec::new() };
    let mut out: Vec<Backup> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let stamp = name.strip_prefix(&prefix)?.strip_suffix(".ron")?.to_string();
            Some(Backup { path: e.path(), stamp })
        })
        .collect();
    out.sort_by(|a, b| b.stamp.cmp(&a.stamp));
    out
}

/// Copies the file currently on disk at `project` into its backup folder as
/// `{name} {stamp}.ron`, unless it equals the newest backup, then keeps the newest
/// `KEEP_BACKUPS`. Returns the new backup, or `None` when there was nothing new to keep.
pub fn make_backup(project: &Path, stamp: &str) -> io::Result<Option<PathBuf>> {
    let text = match fs::read_to_string(project) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if list_backups(project).first().and_then(|b| fs::read_to_string(&b.path).ok()).as_deref() == Some(&text) {
        return Ok(None);
    }
    let file = backup_dir(project).join(format!("{} {stamp}.ron", stem(project)));
    write_atomic(&file, &text)?;
    prune_backups(project, KEEP_BACKUPS)?;
    Ok(Some(file))
}

/// Deletes all but the newest `keep` backups. Returns how many were deleted.
pub fn prune_backups(project: &Path, keep: usize) -> io::Result<usize> {
    let old = list_backups(project).into_iter().skip(keep).collect::<Vec<_>>();
    for b in &old {
        fs::remove_file(&b.path)?;
    }
    Ok(old.len())
}

/// Replaces the shapes (points) of `projector`'s surfaces with the ones in `backup`, matched by
/// surface id. Sources, other settings and other projectors are untouched. Returns how many
/// surfaces changed.
pub fn revert_calibration(current: &mut Project, backup: &Project, projector: u32) -> usize {
    let (Some(old), Some(p)) = (backup.projector(projector), current.projector_mut(projector)) else { return 0 };
    let mut changed = 0;
    for s in &mut p.surfaces {
        if let Some(o) = old.surfaces.iter().find(|o| o.id == s.id) {
            if s.shape != o.shape {
                s.shape = o.shape.clone();
                changed += 1;
            }
        }
    }
    changed
}

/// One-line summary for the Backups list, e.g. `2 projectors · 5 surfaces`.
pub fn summary(project: &Project) -> String {
    let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    format!("{} · {}", plural(project.projectors.len(), "projector"), plural(project.surface_count(), "surface"))
}

/// Local time now as a backup stamp, `2026-12-15 21-03-10`.
pub fn stamp_now() -> String {
    jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H-%M-%S").to_string()
}

/// Today's date as in a stamp, `2026-12-15`.
pub fn today() -> String {
    jiff::ZonedDateTime::now().strftime("%Y-%m-%d").to_string()
}

/// Local clock time, `21:07`.
pub fn clock(t: SystemTime) -> String {
    jiff::Timestamp::try_from(t)
        .map(|ts| ts.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%H:%M").to_string())
        .unwrap_or_else(|_| "--:--".into())
}

/// Local clock time now, `21:07`.
pub fn clock_now() -> String {
    clock(SystemTime::now())
}

#[cfg(test)]
#[path = "autosave_tests.rs"]
mod tests;
