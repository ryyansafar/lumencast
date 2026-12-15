use super::*;
use crate::effects::{BrushStyle, DrawPalette, PalettePos};

const COLOR_A: [f32; 3] = [0.1, 0.8, 1.0];
const COLOR_B: [f32; 3] = [1.0, 0.2, 0.6];

fn sample(person: u64, hand: u8, at: Vec2, touching: Option<bool>) -> HandSample {
    HandSample { person, hand, at, touching }
}

fn opts(hold: f32) -> PaintOpts<'static> {
    PaintOpts { hold, continuous: false, palette: None, fallback: [COLOR_A, COLOR_B] }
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
            &opts(0.3),
        );
    }
    assert_eq!(d.strokes().len(), 3, "one stroke per hand");
    assert_eq!(d.painting(), 3);
    assert!(d.is_painting(1, 0) && d.is_painting(1, 1) && d.is_painting(2, 1) && !d.is_painting(2, 0));
    assert_eq!(d.strokes()[0].rgb, COLOR_A, "left hand: colour A");
    assert_eq!(d.strokes()[1].rgb, COLOR_B, "right hand: colour B");
    for s in d.strokes() {
        assert!(s.points.windows(2).all(|w| w[0].y == w[1].y), "no stroke wanders to another hand");
    }
}

#[test]
fn a_hand_over_a_swatch_picks_that_colour_and_paints_no_stroke() {
    let mut d = Drawing::default();
    let palette = DrawPalette { on: true, position: PalettePos::Bottom, colors: vec![COLOR_A, [1.0, 0.0, 0.0]] };
    let opts = PaintOpts { hold: 0.3, continuous: false, palette: Some(&palette), fallback: [COLOR_A, COLOR_B] };
    // The right swatch (red) sits at x ~0.75 along the bottom band.
    for i in 0..10 {
        d.update(&[sample(1, 1, Vec2::new(0.75, 0.97), Some(true))], i as f64 / 30.0, &opts);
    }
    assert_eq!(d.strokes().len(), 0, "picking a colour paints nothing");
    assert_eq!(d.current_colour(1, 1, [COLOR_A, COLOR_B]), [1.0, 0.0, 0.0], "picked red");
    assert_eq!(d.swatch_active(2), vec![false, true], "the red swatch shows active");
    // Now paint on the wall above the strip: the stroke is red.
    for i in 0..6 {
        d.update(&[sample(1, 1, Vec2::new(0.4 + 0.02 * i as f32, 0.4), Some(true))], 1.0 + i as f64 / 30.0, &opts);
    }
    assert_eq!(d.strokes().len(), 1, "then a stroke");
    assert_eq!(d.strokes()[0].rgb, [1.0, 0.0, 0.0], "painted in the picked colour");
}

#[test]
fn two_hands_keep_their_own_picked_colours() {
    let mut d = Drawing::default();
    let palette =
        DrawPalette { on: true, position: PalettePos::Bottom, colors: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] };
    let opts = PaintOpts { hold: 0.3, continuous: false, palette: Some(&palette), fallback: [COLOR_A, COLOR_B] };
    // Left hand picks red (x ~0.25), right hand picks green (x ~0.75).
    d.update(
        &[sample(1, 0, Vec2::new(0.25, 0.97), Some(true)), sample(1, 1, Vec2::new(0.75, 0.97), Some(true))],
        0.0,
        &opts,
    );
    for i in 1..6 {
        let t = i as f64 / 30.0;
        d.update(
            &[
                sample(1, 0, Vec2::new(0.2 + 0.02 * i as f32, 0.3), Some(true)),
                sample(1, 1, Vec2::new(0.6 + 0.02 * i as f32, 0.6), Some(true)),
            ],
            t,
            &opts,
        );
    }
    assert_eq!(d.strokes().len(), 2);
    assert_eq!(d.strokes()[0].rgb, [1.0, 0.0, 0.0], "left hand red");
    assert_eq!(d.strokes()[1].rgb, [0.0, 1.0, 0.0], "right hand green");
}

#[test]
fn spray_keeps_depositing_on_a_held_spot() {
    let mut marker = Drawing::default();
    let mut spray = Drawing::default();
    let at = Vec2::new(0.5, 0.5);
    let marker_opts = PaintOpts { continuous: false, ..opts(0.3) };
    let spray_opts = PaintOpts { continuous: true, ..opts(0.3) };
    let _ = BrushStyle::Spray; // style maps to continuous at the render layer
    for i in 0..20 {
        let t = i as f64 / 30.0;
        marker.update(&[sample(1, 1, at, Some(true))], t, &marker_opts);
        spray.update(&[sample(1, 1, at, Some(true))], t, &spray_opts);
    }
    // The marker lays one dot then nothing more while still; spray keeps dotting the spot.
    assert_eq!(marker.take_segments().len(), 1, "marker: one dot on a held spot");
    assert!(spray.take_segments().len() >= 15, "spray: a dot nearly every frame (build-up)");
}

#[test]
fn crossing_tracks_that_swap_never_draw_a_line_across_the_wall() {
    let mut d = Drawing::default();
    d.update(&[sample(1, 1, Vec2::new(0.2, 0.5), Some(true))], 0.0, &opts(0.3));
    d.update(&[sample(1, 1, Vec2::new(0.22, 0.5), Some(true))], 0.03, &opts(0.3));
    // The tracker hands id 1 to someone on the other side of the wall.
    d.update(&[sample(1, 1, Vec2::new(0.8, 0.5), Some(true))], 0.06, &opts(0.3));
    d.update(&[sample(1, 1, Vec2::new(0.82, 0.5), Some(true))], 0.09, &opts(0.3));
    assert_eq!(d.strokes().len(), 2, "a new stroke, no jump");
    assert!(d.take_segments().iter().all(|s| s.a.distance(s.b) < MAX_JUMP));
}

#[test]
fn a_held_stroke_lifts_when_the_hand_stays_still() {
    let mut d = Drawing::default();
    let at = Vec2::new(0.5, 0.5);
    let mut t = 0.0;
    let mut step = |d: &mut Drawing, p: Vec2| {
        d.update(&[sample(4, 1, p, None)], t, &opts(0.3));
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
