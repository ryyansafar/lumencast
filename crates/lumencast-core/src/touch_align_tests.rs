use glam::DVec2;

use super::*;
use crate::homography::{Homography, UNIT_SQUARE};

/// Projector image → camera picture for a camera far off to the left of the projector, looking
/// at the wall at a steep angle: the left edge of the image looks 4 times shorter than the right.
fn steep() -> Homography {
    let cam = [DVec2::new(0.10, 0.40), DVec2::new(0.90, 0.10), DVec2::new(0.92, 0.90), DVec2::new(0.12, 0.60)];
    Homography::from_points(&UNIT_SQUARE, &cam).unwrap()
}

fn seen(h: &Homography, p: Vec2) -> Vec2 {
    h.apply(p.as_dvec2()).unwrap().as_vec2()
}

/// Holds a hand (key 7) on target `i` with jitter for 1.2 s from `t0`, then lowers it for 0.3 s.
fn touch(w: &mut TouchAlign, h: &Homography, at: Vec2, t0: f64) -> (Vec<TouchEvent>, f64) {
    let mut events = Vec::new();
    let mut t = t0;
    for f in 0..36 {
        let jitter = Vec2::new(((f * 7) % 5) as f32 - 2.0, ((f * 3) % 5) as f32 - 2.0) * 0.0015;
        let e = w.feed(&[(7, seen(h, at) + jitter)], t);
        if e != TouchEvent::Nothing {
            events.push(e);
        }
        t += 1.0 / 30.0;
    }
    for _ in 0..9 {
        w.feed(&[], t);
        t += 1.0 / 30.0;
    }
    (events, t)
}

#[test]
fn touching_nine_targets_from_a_steep_angle_recovers_the_mapping() {
    let h = steep();
    let mut w = TouchAlign::new(9, None);
    let mut t = 0.0;
    for i in 0..9 {
        assert_eq!(w.current(), Some(i));
        assert_eq!(w.has_provisional(), i >= 4, "a provisional mapping from 4 touches on");
        let target = w.targets[i];
        let (events, next) = touch(&mut w, &h, target, t);
        t = next;
        let want = if i == 8 { TouchEvent::Done } else { TouchEvent::Captured(i) };
        assert_eq!(events, vec![want], "target {i}");
    }
    let mut a = CameraAlignment::new(1, None);
    a.points = w.points.clone();
    let rms = a.solve((1920, 1080)).unwrap();
    assert!(rms < 4.0, "rms {rms} px");
    let errors = a.point_errors((1920, 1080));
    assert_eq!(errors.len(), 9);
    // Camera → projector agrees with the truth everywhere on the wall, corners included.
    let m = a.matrix().unwrap();
    for p in [Vec2::new(0.02, 0.03), Vec2::new(0.5, 0.5), Vec2::new(0.97, 0.95)] {
        let got = apply(&m, seen(&h, p).as_dvec2()).unwrap().as_vec2();
        let px = ((got - p) * Vec2::new(1920.0, 1080.0)).length();
        assert!(px < 8.0, "{p} off by {px:.1} px");
    }
}

#[test]
fn far_or_repeated_touches_are_refused_and_undo_takes_one_back() {
    let h = steep();
    let mut w = TouchAlign::new(9, None);
    let mut t = 0.0;
    for i in 0..4 {
        let target = w.targets[i];
        t = touch(&mut w, &h, target, t).1;
    }
    assert!(w.has_provisional());
    // Target 5 is (0.5, 0.5); holding at (0.85, 0.5) instead is refused.
    let (events, next) = touch(&mut w, &h, Vec2::new(0.85, 0.5), t);
    assert!(matches!(&events[..], [TouchEvent::Refused(why)] if why.contains("target 5")), "{events:?}");
    assert_eq!(w.points.len(), 4);
    let t3 = w.targets[3];
    let (events, next) = touch(&mut w, &h, t3, next);
    assert!(matches!(&events[..], [TouchEvent::Refused(why)] if why.contains("already")), "{events:?}");
    w.undo();
    assert_eq!((w.points.len(), w.has_provisional()), (3, false), "back to 3 touches: no mapping of its own");
    let (events, _) = touch(&mut w, &h, t3, next);
    assert_eq!(events, vec![TouchEvent::Captured(3)]);
}

#[test]
fn a_moving_hand_never_touches_and_the_saved_alignment_shows_the_cursor_first() {
    let h = steep();
    let mut w = TouchAlign::new(4, None);
    assert!(w.to_projector(Vec2::splat(0.5)).is_none(), "no mapping yet: no cursor on the projector");
    for f in 0..90 {
        let at = Vec2::new(0.2 + 0.01 * f as f32, 0.5);
        assert_eq!(w.feed(&[(1, at)], f as f64 / 30.0), TouchEvent::Nothing, "waving");
    }
    let saved = h.inverse().unwrap().0;
    let w = TouchAlign::new(4, Some(saved));
    let on = w.to_projector(seen(&h, Vec2::new(0.3, 0.6))).unwrap();
    assert!(on.distance(Vec2::new(0.3, 0.6)) < 1e-4);
    assert!(!w.has_provisional());
    let back = w.to_camera(Vec2::new(0.3, 0.6)).unwrap();
    assert!(back.distance(seen(&h, Vec2::new(0.3, 0.6))) < 1e-4);
}

#[test]
fn a_camera_along_the_wall_sees_it_as_a_band() {
    let aspect = 16.0 / 9.0;
    // Touches seen by a camera at a grazing angle: nearly on a line from (0.1, 0.62) to (0.9, 0.48).
    let line = |s: f32| Vec2::new(0.1 + 0.8 * s, 0.62 - 0.14 * s);
    let touched: Vec<Vec2> =
        (0..9).map(|i| line(i as f32 / 8.0) + Vec2::new(0.0, ((i % 3) as f32 - 1.0) * 0.006)).collect();
    let band = WallBand::fit(&touched, aspect).unwrap();
    assert!(band.touches(line(0.37)), "a hand on the wall");
    assert!(!band.touches(line(0.37) + Vec2::new(0.0, 0.06)), "a hand off the wall, towards the room");
    assert!(band.half_width < 0.03, "{}", band.half_width);
    // A camera facing the wall sees the touches spread out: no band.
    assert!(WallBand::fit(&touch_targets(9), aspect).is_none());
    assert!(WallBand::fit(&touched[..3], aspect).is_none(), "too few");
}
