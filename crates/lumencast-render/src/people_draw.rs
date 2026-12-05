//! A Drawable wall driven by its projector's drawing camera: only that camera's hand tips draw,
//! through its alignment with the projector, touching or held as the projector's settings say;
//! plus the hand cursors shown on the wall.

use glam::Vec2;
use lumencast_core::draw_setup::{drawing_samples, DrawSetup, DrawWhen, TouchTest};
use lumencast_core::effects::{Drawing, DrawingFx, FxMapping, HandSample};
use lumencast_core::hand_tip::{hand_tips, TipTracker};
use lumencast_core::people::{surface_room, CameraPeople};
use lumencast_core::{PeopleFrame, Project, Surface};

/// Most hand cursors drawn on one wall.
pub const MAX_CURSORS: usize = 9;

/// The drawing camera of the projector `s` is on, if one is chosen and `s` is a Drawable wall.
pub fn drawing_camera<'a>(project: &'a Project, s: &Surface) -> Option<&'a DrawSetup> {
    if !matches!(s.source.kind, lumencast_core::SourceKind::Drawing(_)) {
        return None;
    }
    project.people.draw(project.owner_of(s.id)?)
}

/// This frame's hands from the drawing camera, smoothed by `tips`.
#[allow(clippy::too_many_arguments)]
pub fn camera_samples(
    setup: &DrawSetup,
    project: &Project,
    s: &Surface,
    fx: &DrawingFx,
    mapping: &FxMapping,
    camera: Option<&CameraPeople>,
    people: &PeopleFrame,
    tips: &mut TipTracker,
    time: f64,
) -> Vec<HandSample> {
    let Some(camera) = camera else {
        tips.clear();
        return Vec::new();
    };
    let tracked = tips.update(&hand_tips(camera, false), time);
    let band = project
        .owner_of(s.id)
        .and_then(|p| project.space.alignment(p, setup.camera.as_deref()))
        .and_then(|a| a.wall_band(camera.aspect));
    let when = setup.resolved(band.is_some());
    let test = match (when, band) {
        (DrawWhen::Touching, Some(b)) => TouchTest::Band(b),
        (DrawWhen::Touching, None) => room_touches(project, s, fx, people),
        _ => TouchTest::Unknown,
    };
    drawing_samples(&tracked, |uv| mapping.camera_to_content(uv), when, &test)
}

/// The room's hands within reach of the wall, on the surface's content (calibrated cameras).
fn room_touches(project: &Project, s: &Surface, fx: &DrawingFx, people: &PeopleFrame) -> TouchTest {
    let Some(room) = surface_room(project, s.id).filter(|_| !people.room.is_empty()) else {
        return TouchTest::Unknown;
    };
    let points = people
        .room
        .iter()
        .flat_map(|p| p.hands.iter().flatten())
        .filter(|h| room.distance(**h).abs() <= fx.reach)
        .filter_map(|h| room.to_content(*h))
        .collect();
    TouchTest::Room(points)
}

/// The cursors (x, y, radius in content heights, drawing 0/1) of every hand on the surface.
pub fn cursors(samples: &[HandSample], drawing: &Drawing, brush: f32) -> Vec<[f32; 4]> {
    let radius = (brush * 1.4).max(0.018);
    samples
        .iter()
        .filter(|h| (-0.05..=1.05).contains(&h.at.x) && (-0.05..=1.05).contains(&h.at.y))
        .take(MAX_CURSORS)
        .map(|h| {
            let on = drawing.is_painting(h.person, h.hand);
            [h.at.x, h.at.y, if on { radius * 0.6 } else { radius }, f32::from(u8::from(on))]
        })
        .collect()
}

/// The cursor colours (magenta, cyan, orange, as in the shader).
pub const CURSOR_COLOURS: [[f32; 3]; 3] = [[1.0, 0.2, 0.85], [0.1, 0.95, 1.0], [1.0, 0.55, 0.05]];

/// Which cursor colour is furthest from both paint colours.
pub fn cursor_colour(a: [f32; 3], b: [f32; 3]) -> usize {
    let d = |x: [f32; 3], y: [f32; 3]| (0..3).map(|i| (x[i] - y[i]).powi(2)).sum::<f32>();
    (0..CURSOR_COLOURS.len())
        .max_by(|&i, &j| {
            let score = |k: usize| d(CURSOR_COLOURS[k], a).min(d(CURSOR_COLOURS[k], b));
            score(i).total_cmp(&score(j))
        })
        .unwrap_or(0)
}

/// A point of the content as the drawing camera sees it (for tests and the editor).
pub fn content_to_camera(mapping: &FxMapping, content: Vec2) -> Option<Vec2> {
    lumencast_core::people::map_point(&mapping.to_camera, content)
}
