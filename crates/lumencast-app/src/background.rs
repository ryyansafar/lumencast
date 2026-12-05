//! The show keeps answering while the editor window is covered, minimised or the screen is
//! locked.
//!
//! eframe runs no egui pass at all (no [`eframe::App::ui`]) for a root window that is minimised
//! or covered, unless one of its child windows (a projector output) is visible; it only calls
//! [`eframe::App::logic`]. So the work that must never stop (control commands from agents and
//! scripts, OSC / WebSocket / phone / MIDI cue triggers, follow timers) also runs from `logic`
//! whenever `ui` did not run since the last call, and `logic` keeps itself polled while hidden.
//!
//! While a projector output window is visible, `ui` keeps running for it; each output window
//! asks for its own next frame, so it keeps the display's frame rate even when the editor
//! window is minimised (where eframe repaints the root window only every 100 ms).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand, ViewportInfo};

use crate::activity::Awake;

/// How often `logic` polls the remotes and the control port while `ui` is not running.
pub const BACKGROUND_POLL: Duration = Duration::from_millis(15);

/// Test hook: after this many seconds, hide the editor window (see [`TestHide`]).
pub const TEST_HIDE_AFTER_ENV: &str = "LUMENCAST_TEST_HIDE_AFTER";
/// Test hook: how to hide it, `minimise` (default), `hide` or `offscreen`.
pub const TEST_HIDE_ENV: &str = "LUMENCAST_TEST_HIDE";

/// The editor window as the window system last reported it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RootWindow {
    #[default]
    Unknown,
    Shown,
    /// Covered by other windows, off screen, or the screen is locked.
    Covered,
    Minimised,
}

impl RootWindow {
    pub fn of(info: &ViewportInfo) -> Self {
        match (info.minimized, info.occluded) {
            (Some(true), _) => RootWindow::Minimised,
            (_, Some(true)) => RootWindow::Covered,
            (Some(false), Some(false)) => RootWindow::Shown,
            _ => RootWindow::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RootWindow::Unknown => "unknown",
            RootWindow::Shown => "shown",
            RootWindow::Covered => "covered",
            RootWindow::Minimised => "minimised",
        }
    }
}

/// Frames per second of something drawn now and then, over about the last second.
#[derive(Clone, Copy, Debug)]
pub struct RateMeter {
    start: Instant,
    count: u32,
    rate: f32,
}

impl RateMeter {
    pub fn new(now: Instant) -> Self {
        Self { start: now, count: 0, rate: 0.0 }
    }

    pub fn tick(&mut self, now: Instant) {
        self.count += 1;
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        if elapsed >= 1.0 {
            self.rate = self.count as f32 / elapsed;
            self.count = 0;
            self.start = now;
        }
    }

    /// The rate; it falls towards 0 once the ticks stop for more than 2 seconds.
    pub fn rate(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        if elapsed >= 2.0 {
            self.count as f32 / elapsed
        } else {
            self.rate
        }
    }
}

/// Frame rates of the projector output windows, by projector id.
#[derive(Default)]
pub struct OutputRates {
    meters: HashMap<u32, RateMeter>,
}

impl OutputRates {
    /// Projector `id`'s output window was drawn.
    pub fn drawn(&mut self, id: u32, now: Instant) {
        self.meters.entry(id).or_insert_with(|| RateMeter::new(now)).tick(now);
    }

    /// Forgets windows that are no longer open.
    pub fn retain(&mut self, open: impl Fn(u32) -> bool) {
        self.meters.retain(|id, _| open(*id));
    }

    /// `(projector id, frames per second)`, by id.
    pub fn rates(&self, now: Instant) -> Vec<(u32, f32)> {
        let mut out: Vec<(u32, f32)> = self.meters.iter().map(|(id, m)| (*id, m.rate(now))).collect();
        out.sort_by_key(|(id, _)| *id);
        out
    }
}

/// Hides the editor window a while after start, so a script can check what keeps working.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TestHide {
    after: f64,
    how: HideHow,
    done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HideHow {
    Minimise,
    Hide,
    Offscreen,
}

impl TestHide {
    pub fn parse(after: Option<&str>, how: Option<&str>) -> Result<Option<Self>, String> {
        let Some(after) = after.map(str::trim).filter(|a| !a.is_empty()) else { return Ok(None) };
        let after: f64 = after
            .parse()
            .ok()
            .filter(|s: &f64| s.is_finite() && *s >= 0.0)
            .ok_or_else(|| format!("{TEST_HIDE_AFTER_ENV}={after} is not a number of seconds"))?;
        let how = match how.map(|h| h.trim().to_ascii_lowercase()).as_deref() {
            None | Some("") | Some("minimise") | Some("minimize") => HideHow::Minimise,
            Some("hide") => HideHow::Hide,
            Some("offscreen") => HideHow::Offscreen,
            Some(other) => return Err(format!("{TEST_HIDE_ENV}={other}: use minimise, hide or offscreen")),
        };
        Ok(Some(Self { after, how, done: false }))
    }

    pub fn from_env() -> Option<Self> {
        let after = std::env::var(TEST_HIDE_AFTER_ENV).ok();
        let how = std::env::var(TEST_HIDE_ENV).ok();
        TestHide::parse(after.as_deref(), how.as_deref()).unwrap_or_else(|e| {
            log::error!("{e}");
            None
        })
    }

    /// The command that hides the window, once, when `now` (seconds since start) is due.
    pub fn due(&mut self, now: f64) -> Option<ViewportCommand> {
        if self.done || now < self.after {
            return None;
        }
        self.done = true;
        log::warn!("test hook: hiding the editor window ({:?})", self.how);
        Some(match self.how {
            HideHow::Minimise => ViewportCommand::Minimized(true),
            HideHow::Hide => ViewportCommand::Visible(false),
            HideHow::Offscreen => ViewportCommand::OuterPosition(egui::pos2(-30_000.0, -30_000.0)),
        })
    }
}

/// What the editor knows about running in the background.
pub struct Background {
    /// `ui` ran since `logic` last looked.
    ui_ran: bool,
    /// The last `ui` pass: its time (egui seconds) and when it ran.
    clock: Option<(f64, Instant)>,
    pub root: RootWindow,
    /// How often `ui` runs.
    ui_rate: Option<RateMeter>,
    /// `logic` passes that did the background work (status and logs).
    pub background_passes: u64,
    /// Keeps App Nap away (and, in Show, idle sleep).
    pub awake: Awake,
    test_hide: Option<TestHide>,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            ui_ran: false,
            clock: None,
            root: RootWindow::Unknown,
            ui_rate: None,
            background_passes: 0,
            awake: Awake::default(),
            test_hide: TestHide::from_env(),
        }
    }
}

impl Background {
    /// Call at the start of every `ui` pass with its time.
    pub fn note_ui(&mut self, now: f64) -> Option<ViewportCommand> {
        self.ui_ran = true;
        let at = Instant::now();
        self.clock = Some((now, at));
        self.ui_rate.get_or_insert_with(|| RateMeter::new(at)).tick(at);
        self.test_hide.as_mut().and_then(|t| t.due(now))
    }

    /// Call at the start of every `logic` pass: true when `ui` did not run since the last call,
    /// so the background work has to happen here.
    pub fn take_turn(&mut self) -> bool {
        let turn = !self.ui_ran;
        self.ui_ran = false;
        if turn {
            self.background_passes += 1;
        }
        turn
    }

    /// The time now on `ui`'s clock (egui's input time is frozen while `ui` does not run).
    pub fn now(&self) -> f64 {
        self.clock.map_or(0.0, |(t, at)| t + at.elapsed().as_secs_f64())
    }

    /// `; editor window covered; output P1 60 fps` for `status`.
    pub fn status_suffix(&self, outputs: &OutputRates, now: Instant) -> String {
        let ui_fps = self.ui_rate.map_or(0.0, |m| m.rate(now));
        let mut text = format!("; editor window {} ({ui_fps:.0} fps)", self.root.label());
        let rates = outputs.rates(now);
        if !rates.is_empty() {
            let list: Vec<String> = rates.iter().map(|(id, fps)| format!("P{id} {fps:.0} fps")).collect();
            text.push_str(&format!("; output {}", list.join(", ")));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logic_takes_over_only_while_ui_does_not_run() {
        let mut bg = Background { test_hide: None, ..Background::default() };
        assert!(bg.take_turn(), "before the first ui pass");
        bg.note_ui(1.0);
        assert!(!bg.take_turn(), "ui ran: logic leaves the work to it");
        assert!(bg.take_turn(), "ui stopped (window hidden): logic does the work");
        assert!(bg.take_turn());
        bg.note_ui(2.0);
        assert!(!bg.take_turn());
        assert_eq!(bg.background_passes, 3);
    }

    #[test]
    fn the_clock_keeps_running_while_ui_is_frozen() {
        let mut bg = Background { test_hide: None, ..Background::default() };
        assert_eq!(bg.now(), 0.0);
        bg.note_ui(100.0);
        std::thread::sleep(Duration::from_millis(30));
        let now = bg.now();
        assert!((100.03..100.5).contains(&now), "{now}");
    }

    #[test]
    fn the_root_window_state_reads_minimised_before_covered() {
        let info = |minimized, occluded| ViewportInfo { minimized, occluded, ..Default::default() };
        assert_eq!(RootWindow::of(&info(Some(false), Some(false))), RootWindow::Shown);
        assert_eq!(RootWindow::of(&info(Some(false), Some(true))), RootWindow::Covered);
        assert_eq!(RootWindow::of(&info(Some(true), Some(true))), RootWindow::Minimised);
        assert_eq!(RootWindow::of(&info(None, None)), RootWindow::Unknown);
    }

    #[test]
    fn output_rates_measure_and_decay() {
        let t0 = Instant::now();
        let mut rates = OutputRates::default();
        for i in 0..=120 {
            rates.drawn(1, t0 + Duration::from_secs_f64(i as f64 / 60.0));
        }
        let at = t0 + Duration::from_secs(2);
        let fps = rates.rates(at)[0].1;
        assert!((55.0..65.0).contains(&fps), "{fps}");
        let later = t0 + Duration::from_secs(30);
        assert!(rates.rates(later)[0].1 < 1.0, "a frozen output reads ~0 fps");
        rates.drawn(2, t0);
        rates.retain(|id| id == 2);
        assert_eq!(rates.rates(at).len(), 1);
        let bg = Background { test_hide: None, root: RootWindow::Covered, ..Background::default() };
        assert_eq!(bg.status_suffix(&rates, at), "; editor window covered (0 fps); output P2 0 fps");
        assert_eq!(bg.status_suffix(&OutputRates::default(), at), "; editor window covered (0 fps)");
    }

    #[test]
    fn the_test_hook_hides_once_when_due() {
        assert_eq!(TestHide::parse(None, Some("hide")), Ok(None));
        assert!(TestHide::parse(Some("soon"), None).is_err());
        assert!(TestHide::parse(Some("2"), Some("sideways")).is_err());
        let mut t = TestHide::parse(Some("2.5"), None).unwrap().unwrap();
        assert_eq!(t.due(1.0), None);
        assert_eq!(t.due(2.5), Some(ViewportCommand::Minimized(true)));
        assert_eq!(t.due(3.0), None, "only once");
        let mut t = TestHide::parse(Some("0"), Some("Hide")).unwrap().unwrap();
        assert_eq!(t.due(0.0), Some(ViewportCommand::Visible(false)));
        let mut t = TestHide::parse(Some("0"), Some("offscreen")).unwrap().unwrap();
        assert!(matches!(t.due(0.0), Some(ViewportCommand::OuterPosition(_))));
    }
}
