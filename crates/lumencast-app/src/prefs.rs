//! Per-machine preferences (not per project): Advanced on or off, the last project, whether the
//! first-light path was finished, and agent access. Stored as `prefs.ron` in the data folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::autosave::write_atomic;

const FILE: &str = "prefs.ron";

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

    /// The recent project, if it still exists.
    pub fn recent_project(&self) -> Option<PathBuf> {
        self.recent.clone().filter(|p| p.is_file())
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
    }
}
