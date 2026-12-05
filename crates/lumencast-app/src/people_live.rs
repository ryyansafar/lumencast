//! The live people commands a running editor answers: `people`, `learn-background` and
//! `clear` (see `lumencast_core::command_people`).

use lumencast_core::command_people::PeopleCmd;

use crate::app::App;

impl App {
    pub(crate) fn apply_people_live(&mut self, cmd: &PeopleCmd) -> Result<String, String> {
        match cmd {
            PeopleCmd::People => Ok("nobody is tracked yet".into()),
            PeopleCmd::LearnBackground { .. } => Err("no camera is tracking people".into()),
            PeopleCmd::Clear { id } => Err(format!("surface {id} is not a Drawable wall")),
            _ => Err("not a live command".into()),
        }
    }
}
