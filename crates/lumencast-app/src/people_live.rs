//! The live people commands a running editor answers: `people`, `phone-camera`,
//! `learn-background` and `clear` (see `lumencast_core::command_people`).

use lumencast_core::command_people::PeopleCmd;

use crate::app::App;

impl App {
    pub(crate) fn apply_people_live(&mut self, cmd: &PeopleCmd) -> Result<String, String> {
        match cmd {
            PeopleCmd::People => {
                let people = crate::people::describe(self.people.frame());
                Ok(match self.remote.phone_camera.describe() {
                    Some(phones) if people.is_empty() => phones,
                    Some(phones) => format!("{people}\n{phones}"),
                    None => people,
                })
            }
            PeopleCmd::PhoneCamera { on } => Ok(self.phone_camera_command(*on)),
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
            PeopleCmd::Clear { id } => {
                let is_drawing = self
                    .st
                    .project
                    .surface(*id)
                    .is_some_and(|s| matches!(s.source.kind, lumencast_core::SourceKind::Drawing(_)));
                if !is_drawing {
                    return Err(format!("surface {id} is not a Drawable wall"));
                }
                self.engine.compositor.clear_drawing(*id);
                Ok(format!("cleared the drawing on surface {id}"))
            }
            _ => Err("not a live command".into()),
        }
    }
}
