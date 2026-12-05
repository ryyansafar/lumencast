//! Keeps macOS from napping the editor while it runs. With every window covered, minimised or
//! the screen locked, App Nap would otherwise slow its timers down to seconds, and a GO from the
//! phone, a MIDI pad, OSC or an agent would wait that long (or time out).
//!
//! The editor tells macOS its work is user-initiated and latency-critical for as long as it
//! runs. In the Show view the computer is also kept from idle sleep. The display may still go to
//! sleep when nobody touches the computer (set Energy settings for the show, see the show-day
//! checklist). Other systems have no App Nap; there this does nothing.

/// How awake the editor asks the computer to stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Editing: no App Nap and no timer throttling; the computer may still idle-sleep.
    Editing,
    /// The Show view: as Editing, and the computer does not idle-sleep.
    Show,
}

impl Level {
    pub fn for_view(show: bool) -> Self {
        if show {
            Level::Show
        } else {
            Level::Editing
        }
    }

    /// What macOS is told, in words (Activity Monitor and `pmset -g assertions` show it).
    pub fn reason(self) -> &'static str {
        match self {
            Level::Editing => "Lumencast drives projector outputs and answers show remotes",
            Level::Show => "Lumencast is running a show",
        }
    }
}

/// The activity the editor holds now. Dropping it ends the activity.
#[derive(Default)]
pub struct Awake {
    level: Option<Level>,
    #[cfg(target_os = "macos")]
    activity: Option<mac::Activity>,
    /// Tests: only an `Awake` made for the activity test asks macOS for real, so the editors
    /// the UI tests run (in the same process) never add to the assertion it counts.
    #[cfg(test)]
    pub real: bool,
}

impl Awake {
    /// Holds `level` from now on. Call as often as you like: only a change does anything. The
    /// new activity begins before the old one ends, so there is never a gap.
    pub fn set(&mut self, level: Level) {
        if self.level == Some(level) {
            return;
        }
        #[cfg(all(target_os = "macos", test))]
        if self.real {
            self.activity = Some(mac::Activity::begin(level));
        }
        #[cfg(all(target_os = "macos", not(test)))]
        {
            self.activity = Some(mac::Activity::begin(level));
        }
        log::info!("awake: {}", level.reason());
        self.level = Some(level);
    }

    #[cfg(test)]
    pub fn level(&self) -> Option<Level> {
        self.level
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};

    use super::Level;

    /// One `NSProcessInfo` activity, ended when dropped.
    pub struct Activity(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    pub fn options(level: Level) -> NSActivityOptions {
        let base = match level {
            Level::Editing => NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
            // During a show neither the computer nor the displays may sleep: a sleeping display
            // would blank the projector mid-show.
            Level::Show => NSActivityOptions::UserInitiated | NSActivityOptions::IdleDisplaySleepDisabled,
        };
        base | NSActivityOptions::LatencyCritical
    }

    impl Activity {
        pub fn begin(level: Level) -> Self {
            let reason = NSString::from_str(level.reason());
            Self(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options(level), &reason))
        }
    }

    impl Drop for Activity {
        fn drop(&mut self) {
            // SAFETY: the object is the token `beginActivityWithOptions:reason:` returned.
            unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_show_view_keeps_the_computer_awake_and_editing_does_not() {
        assert_eq!(Level::for_view(true), Level::Show);
        assert_eq!(Level::for_view(false), Level::Editing);
        #[cfg(target_os = "macos")]
        {
            use objc2_foundation::NSActivityOptions as O;
            for level in [Level::Editing, Level::Show] {
                let o = mac::options(level);
                assert!(o.contains(O::LatencyCritical), "{level:?}: timers stay on time");
                assert!(o.contains(O::UserInitiatedAllowingIdleSystemSleep), "{level:?}: no App Nap");
            }
            assert!(mac::options(Level::Show).contains(O::IdleDisplaySleepDisabled), "the projector never blanks");
            assert!(!mac::options(Level::Editing).contains(O::IdleDisplaySleepDisabled), "displays may sleep");
            assert!(mac::options(Level::Show).contains(O::IdleSystemSleepDisabled));
            assert!(!mac::options(Level::Editing).contains(O::IdleSystemSleepDisabled));
        }
    }

    /// The Show level's power assertion exists exactly while it is held.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_show_assertion_lives_exactly_as_long_as_the_guard() {
        let held = || {
            let out = std::process::Command::new("pmset").args(["-g", "assertions"]).output();
            let Ok(out) = out else { return None };
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            let pid = format!("pid {}(", std::process::id());
            Some(text.lines().any(|l| l.contains(&pid) && l.contains(Level::Show.reason())))
        };
        if held().is_none() {
            return eprintln!("pmset is not available; skipping");
        }
        let mut awake = Awake { real: true, ..Awake::default() };
        assert_eq!(held(), Some(false));
        awake.set(Level::Show);
        assert_eq!(awake.level(), Some(Level::Show));
        assert_eq!(held(), Some(true), "Show keeps the computer from idle sleep");
        awake.set(Level::Show);
        assert_eq!(held(), Some(true), "setting the same level again changes nothing");
        awake.set(Level::Editing);
        assert_eq!(held(), Some(false), "back to editing: the computer may sleep again");
        awake.set(Level::Show);
        assert_eq!(held(), Some(true));
        drop(awake);
        assert_eq!(held(), Some(false), "quitting ends the activity");
    }
}
