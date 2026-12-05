//! Per-machine preferences (not per project): Advanced on or off, the recent projects, whether
//! the first-light path was finished, agent access, the projector guide size, Reduce motion and
//! the cue remotes (OSC / WebSocket cues, the phone remote and its PIN, MIDI keys).
//! Stored as `prefs.ron` in the data folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::autosave::write_atomic;

const FILE: &str = "prefs.ron";
/// How many projects File > Open Recent lists.
pub const MAX_RECENT: usize = 8;

/// How big the projector guides are drawn (Settings, View > Guide size). Large is for far walls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuideSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl GuideSize {
    pub const ALL: [GuideSize; 3] = [GuideSize::Small, GuideSize::Medium, GuideSize::Large];

    /// The multiplier of the guides' reference pixels (1 = Medium).
    pub fn scale(self) -> f32 {
        match self {
            GuideSize::Small => 0.75,
            GuideSize::Medium => 1.0,
            GuideSize::Large => 1.5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GuideSize::Small => "Small",
            GuideSize::Medium => "Medium",
            GuideSize::Large => "Large",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub advanced: bool,
    /// The project opened or saved last.
    pub recent: Option<PathBuf>,
    /// The three-step first-light path was finished once and never shows again.
    pub first_light_done: bool,
    /// Settings: let local agents change projects without asking.
    pub always_allow_agents: bool,
    /// Settings: no agent access at all.
    pub agents_off: bool,
    /// Settings: how big the projector guides are.
    pub guide_size: GuideSize,
    /// Settings: no pulses or fades; highlights simply show for their time.
    pub reduce_motion: bool,
    /// Projects opened or saved before `recent`, newest first (File > Open Recent).
    pub recent_files: Vec<PathBuf>,
    /// Settings ▸ Remote control: act on OSC and WebSocket cue messages (no PIN).
    pub remote_cues: bool,
    /// Settings ▸ Remote control: the phone remote page on port 9102 (PIN, local network only).
    pub phone_remote: bool,
    /// The phone remote's PIN (four digits, made on first use); the phone camera uses it too.
    pub phone_pin: String,
    /// Cameras ▸ Add phone camera: the phone camera page on port 9103 (HTTPS, PIN, local
    /// network only).
    pub phone_camera: bool,
    /// Settings ▸ MIDI: the input device and what its keys do.
    pub midi: crate::midi::MidiPrefs,
    /// The Show view was running and the editor has not stopped cleanly since: after a crash,
    /// the recovery bar offers to go straight back to Show.
    pub show_running: Option<ShowRunning>,
}

/// Which project was in the Show view (`None`: an untitled one).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShowRunning {
    pub project: Option<PathBuf>,
}

impl ShowRunning {
    /// True if `path` is the project that was in Show.
    pub fn matches(&self, path: Option<&Path>) -> bool {
        self.project.as_deref() == path
    }
}

/// The app's data folder: `LUMENCAST_DATA_DIR` if set, else the OS data folder + `Lumencast`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LUMENCAST_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("Lumencast")
}

impl Prefs {
    /// Reads the preferences; a missing or broken file gives the defaults.
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join(FILE)).ok().and_then(|t| ron::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        let text = match ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new()) {
            Ok(t) => t,
            Err(e) => return log::warn!("could not encode preferences: {e}"),
        };
        if let Err(e) = write_atomic(&dir.join(FILE), &text) {
            log::warn!("could not save preferences: {e}");
        }
    }

    /// Notes that the Show view started (`Some`, with its project) or stopped cleanly (`None`).
    pub fn note_show(&mut self, dir: &Path, running: Option<ShowRunning>) {
        if self.show_running != running {
            self.show_running = running;
            self.save(dir);
        }
    }

    /// True if the editor stopped during the show of the project at `path` (a crash).
    pub fn show_interrupted(&self, path: Option<&Path>) -> bool {
        self.show_running.as_ref().is_some_and(|s| s.matches(path))
    }

    /// The recent project, if it still exists.
    pub fn recent_project(&self) -> Option<PathBuf> {
        self.recent.clone().filter(|p| p.is_file())
    }

    /// Notes `path` as the project opened or saved last. Returns true if anything changed.
    pub fn note_recent(&mut self, path: &Path) -> bool {
        let before = (self.recent.clone(), self.recent_files.clone());
        self.recent = Some(path.to_path_buf());
        self.recent_files.retain(|p| p != path);
        self.recent_files.insert(0, path.to_path_buf());
        self.recent_files.truncate(MAX_RECENT);
        before != (self.recent.clone(), self.recent_files.clone())
    }

    /// Recent projects that still exist, newest first.
    pub fn recent_list(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> =
            self.recent.iter().chain(&self.recent_files).filter(|p| p.is_file()).cloned().collect();
        out.dedup();
        out.truncate(MAX_RECENT);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_round_trip_and_survive_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("lumencast-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Prefs::load(&dir), Prefs::default());
        let p = Prefs { advanced: true, first_light_done: true, recent: Some("/x/gig.ron".into()), ..Prefs::default() };
        p.save(&dir);
        assert_eq!(Prefs::load(&dir), p);
        assert_eq!(p.recent_project(), None, "a recent file that is gone is ignored");
        std::fs::write(dir.join(FILE), "not ron").unwrap();
        assert_eq!(Prefs::load(&dir), Prefs::default());
        std::fs::write(dir.join(FILE), "(advanced: true)").unwrap();
        let old = Prefs::load(&dir);
        assert!(old.advanced && old.guide_size == GuideSize::Medium && !old.reduce_motion, "older files still load");
        assert_eq!(old.show_running, None);
    }

    #[test]
    fn recent_projects_are_newest_first_without_repeats() {
        let dir = std::env::temp_dir().join(format!("lumencast-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<PathBuf> = (0..10).map(|i| dir.join(format!("p{i}.ron"))).collect();
        files.iter().for_each(|f| std::fs::write(f, "").unwrap());
        let mut p = Prefs::default();
        for f in &files {
            assert!(p.note_recent(f));
        }
        assert!(p.note_recent(&files[3]), "opening an older one moves it to the top");
        assert!(!p.note_recent(&files[3]), "again: nothing changes");
        let list = p.recent_list();
        assert_eq!(list.len(), MAX_RECENT);
        assert_eq!((&list[0], &list[1]), (&files[3], &files[9]));
        std::fs::remove_file(&files[9]).unwrap();
        assert!(!p.recent_list().contains(&files[9]), "a file that is gone is left out");
        assert_eq!(GuideSize::default().scale(), 1.0);
    }

    #[test]
    fn a_show_that_did_not_stop_cleanly_is_remembered_per_project() {
        let dir = std::env::temp_dir().join(format!("lumencast-prefs-show-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Prefs::default();
        let gig = Path::new("/shows/gig.ron");
        p.note_show(&dir, Some(ShowRunning { project: Some(gig.into()) }));
        let after_crash = Prefs::load(&dir);
        assert!(after_crash.show_interrupted(Some(gig)));
        assert!(!after_crash.show_interrupted(None), "not for an untitled project");
        assert!(!after_crash.show_interrupted(Some(Path::new("/shows/other.ron"))));
        p.note_show(&dir, None);
        assert!(!Prefs::load(&dir).show_interrupted(Some(gig)), "a clean stop forgets it");
    }
}
