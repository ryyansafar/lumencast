//! Sample projects for the first run and the editor's Project → Open sample menu.

use glam::Vec2;

use crate::project::{Project, RoomConfig, PROJECT_FORMAT};

/// A project with one projector and no surfaces.
pub fn empty(name: &str) -> Project {
    let mut p = Project {
        format: PROJECT_FORMAT,
        name: name.into(),
        projectors: Vec::new(),
        // Brighter than the default room so walls and floor are readable (design spec §4.13).
        room: RoomConfig { ambient: 0.35, ..RoomConfig::default() },
        next_projector_id: 1,
        next_surface_id: 1,
        space: Default::default(),
        cues: Default::default(),
        people: Default::default(),
        events: Default::default(),
    };
    p.add_projector();
    p
}

/// "Boxes and wall": one wall quad showing the test card and two box faces, with the box itself
/// standing in the 3D room, so the first-light path has something to fit straight away.
pub fn boxes_and_wall() -> Project {
    let mut p = empty("Boxes and wall");
    // Where the "Box front" quad lands from the default projector: its front face 0.75 m out
    // from the wall, 1 m wide and 0.84 m tall.
    p.room.room_box = Some(crate::project::RoomBox { x: 1.24, z: 0.45, size: [1.0, 0.84, 0.6] });
    let pid = p.projectors[0].id;
    let v = Vec2::new;
    let quads = [
        ("Wall", [v(0.06, 0.08), v(0.60, 0.08), v(0.60, 0.90), v(0.06, 0.90)]),
        ("Box front", [v(0.68, 0.52), v(0.92, 0.52), v(0.92, 0.88), v(0.68, 0.88)]),
        ("Box top", [v(0.71, 0.36), v(0.95, 0.36), v(0.92, 0.52), v(0.68, 0.52)]),
    ];
    for (name, corners) in quads {
        p.add_quad(pid, name, corners).expect("the projector exists");
    }
    p
}

/// "One wall": a single wall-sized quad showing the test card.
pub fn one_wall() -> Project {
    let mut p = empty("One wall");
    let pid = p.projectors[0].id;
    p.add_quad(pid, "Wall", crate::Shape::default_quad_corners()).expect("the projector exists");
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pattern;

    #[test]
    fn samples_are_valid_and_round_trip() {
        for p in [boxes_and_wall(), one_wall(), empty("New")] {
            p.validate().unwrap();
            assert_eq!(Project::from_ron(&p.to_ron().unwrap()).unwrap(), p);
        }
        let s = boxes_and_wall();
        let names: Vec<&str> = s.surfaces().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Wall", "Box front", "Box top"]);
        assert_eq!(s.surfaces().next().unwrap().source.pattern, Pattern::TestCard, "the wall shows the test card");
        assert_eq!(s.surfaces().map(|s| s.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(empty("New").projectors[0].surfaces.is_empty());
    }
}
