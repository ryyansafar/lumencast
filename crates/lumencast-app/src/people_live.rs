//! The live people commands a running editor answers: `people`, `learn-background` and
//! `clear` (see `lumencast_core::command_people`).

use lumencast_core::command_people::PeopleCmd;

use crate::app::App;

impl App {
    pub(crate) fn apply_people_live(&mut self, cmd: &PeopleCmd) -> Result<String, String> {
        match cmd {
            PeopleCmd::People => Ok(crate::people::describe(self.people.frame())),
            PeopleCmd::LearnBackground { camera } => {
                if self.people.learn_background(camera.as_deref()) {
                    Ok(format!(
                        "learning the empty room on {} (keep out of view for a second)",
                        camera.as_deref().unwrap_or("the first camera")
                    ))
                } else {
                    Err(format!(
                        "{} does not track people; turn tracking on first ('tracking {} on')",
                        camera.as_deref().unwrap_or("the first camera"),
                        camera.as_deref().unwrap_or("")
                    ))
                }
            }
            PeopleCmd::Clear { id } => Err(format!("surface {id} is not a Drawable wall")),
            _ => Err("not a live command".into()),
        }
    }
}
