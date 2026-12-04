//! The cue commands: `go`, `back`, `cue <number>`, `release` (playback, answered by a running
//! editor or player, allowed while the show is locked) and `cues`, `cue-record`, `cue-update`,
//! `cue-fade` (the list itself, saved in the project).

use crate::command::{num, Command};
use crate::cue::{check_fade, format_number, parse_number};
use crate::error::CoreError;
use crate::project::Project;

/// The reply of hosts without a cue player (`lumencast-cli` offline, plain `apply`).
pub const NEEDS_PLAYER: &str =
    "cue playback needs a running show: the editor (lumencast) or the player (lumencast-cli run)";

fn number(words: &[&str], i: usize) -> Result<f32, CoreError> {
    let w = words.get(i).ok_or_else(|| CoreError::Parse("missing cue number".into()))?;
    parse_number(w).map_err(CoreError::Parse)
}

/// Parses a cue command, or returns `None` when `verb` is not one.
pub(crate) fn parse_cue(verb: &str, words: &[&str]) -> Option<Result<Command, CoreError>> {
    let extra = |n: usize, usage: &str| -> Result<(), CoreError> {
        if words.len() > n {
            Err(CoreError::Parse(format!("too many words (use: {usage})")))
        } else {
            Ok(())
        }
    };
    Some(match verb {
        "go" => extra(1, "go").map(|()| Command::CueGo),
        "back" => extra(1, "back").map(|()| Command::CueBack),
        "release" => extra(1, "release").map(|()| Command::CueRelease),
        "cues" | "cue-list" => extra(1, "cues").map(|()| Command::CueList),
        "cue" => extra(2, "cue <number>").and_then(|()| number(words, 1)).map(|number| Command::CueJump { number }),
        "cue-record" => {
            // `cue-record`, `cue-record 4`, `cue-record 4 Big finish`, `cue-record Big finish`.
            let explicit = words.get(1).and_then(|w| parse_number(w).ok());
            let skip = if explicit.is_some() { 2 } else { 1 };
            Ok(Command::CueRecord { number: explicit, name: words.get(skip..).unwrap_or_default().join(" ") })
        }
        "cue-update" => {
            extra(2, "cue-update <number>").and_then(|()| number(words, 1)).map(|number| Command::CueUpdate { number })
        }
        "cue-fade" => extra(3, "cue-fade <number> <seconds>").and_then(|()| {
            let n = number(words, 1)?;
            let secs: f32 = num(words, 2, "fade time in seconds")?;
            check_fade(secs).map_err(CoreError::Invalid)?;
            Ok(Command::CueFade { number: n, seconds: secs })
        }),
        _ => return None,
    })
}

/// Applies the cue list commands to the project (playback commands need a host's player).
pub(crate) fn apply_cue(cmd: &Command, project: &mut Project) -> Result<String, CoreError> {
    let missing = |n: f32| CoreError::Invalid(format!("there is no cue {}", format_number(n)));
    match cmd {
        Command::CueList => Ok(project.cues.describe(None)),
        Command::CueRecord { number, name } => {
            let looks = project.capture_looks(None);
            let id = project.cues.record(*number, name, looks).map_err(CoreError::Invalid)?;
            let cue = project.cues.get(id).expect("just recorded");
            Ok(format!("recorded {} ({} surfaces)", cue.label(), cue.looks.len()))
        }
        Command::CueUpdate { number } => {
            let looks = project.capture_looks(None);
            let id = project.cues.by_number(*number).ok_or_else(|| missing(*number))?.id;
            let cue = project.cues.get_mut(id).expect("found above");
            cue.looks = looks;
            Ok(format!("updated {} ({} surfaces)", cue.label(), cue.looks.len()))
        }
        Command::CueFade { number, seconds } => {
            let fade = check_fade(*seconds).map_err(CoreError::Invalid)?;
            let id = project.cues.by_number(*number).ok_or_else(|| missing(*number))?.id;
            let cue = project.cues.get_mut(id).expect("found above");
            cue.fade = fade;
            Ok(format!("{} fades in {:.1} s", cue.label(), seconds))
        }
        _ => Err(CoreError::Invalid(NEEDS_PLAYER.into())),
    }
}
