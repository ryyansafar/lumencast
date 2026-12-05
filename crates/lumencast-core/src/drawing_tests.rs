use super::*;

fn sample(person: u64, hand: u8, at: Vec2, touching: Option<bool>) -> HandSample {
    HandSample { person, hand, at, touching }
}

#[test]
fn several_people_and_both_hands_draw_their_own_strokes() {
    let mut d = Drawing::default();
    for i in 0..20 {
        let t = i as f64 / 30.0;
        let s = 0.01 * i as f32;
        d.update(
            &[
                sample(1, 0, Vec2::new(0.1 + s, 0.2), Some(true)),
                sample(1, 1, Vec2::new(0.1 + s, 0.4), Some(true)),
                sample(2, 1, Vec2::new(0.6 + s, 0.7), Some(true)),
            ],
            t,
            0.3,
        );
    }
    assert_eq!(d.strokes().len(), 3, "one stroke per hand");
    assert_eq!(d.painting(), 3);
    assert!(d.is_painting(1, 0) && d.is_painting(1, 1) && d.is_painting(2, 1) && !d.is_painting(2, 0));
    assert_eq!(d.strokes()[0].color, 0, "left hand: colour A");
    for s in d.strokes() {
        assert!(s.points.windows(2).all(|w| w[0].y == w[1].y), "no stroke wanders to another hand");
    }
}

#[test]
fn crossing_tracks_that_swap_never_draw_a_line_across_the_wall() {
    let mut d = Drawing::default();
    d.update(&[sample(1, 1, Vec2::new(0.2, 0.5), Some(true))], 0.0, 0.3);
    d.update(&[sample(1, 1, Vec2::new(0.22, 0.5), Some(true))], 0.03, 0.3);
    // The tracker hands id 1 to someone on the other side of the wall.
    d.update(&[sample(1, 1, Vec2::new(0.8, 0.5), Some(true))], 0.06, 0.3);
    d.update(&[sample(1, 1, Vec2::new(0.82, 0.5), Some(true))], 0.09, 0.3);
    assert_eq!(d.strokes().len(), 2, "a new stroke, no jump");
    assert!(d.take_segments().iter().all(|s| s.a.distance(s.b) < MAX_JUMP));
}

#[test]
fn a_held_stroke_lifts_when_the_hand_stays_still() {
    let mut d = Drawing::default();
    let at = Vec2::new(0.5, 0.5);
    let mut t = 0.0;
    let mut step = |d: &mut Drawing, p: Vec2| {
        d.update(&[sample(4, 1, p, None)], t, 0.3);
        t += 1.0 / 30.0;
    };
    for _ in 0..12 {
        step(&mut d, at);
    }
    assert_eq!(d.painting(), 1, "held 0.4 s: painting");
    for i in 0..10 {
        step(&mut d, at + Vec2::new(0.01 * i as f32, 0.0));
    }
    let end = at + Vec2::new(0.09, 0.0);
    for _ in 0..50 {
        step(&mut d, end);
    }
    assert_eq!(d.painting(), 0, "still for 1.6 s: lifted");
    for _ in 0..30 {
        step(&mut d, end);
    }
    assert_eq!(d.strokes().len(), 1, "staying there does not start again");
    for i in 0..20 {
        step(&mut d, end + Vec2::new(0.0, 0.1 + 0.001 * i as f32));
    }
    assert_eq!(d.strokes().len(), 2, "moved away and held again: a new stroke");
}
