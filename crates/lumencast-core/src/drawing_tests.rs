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
fn a_hand_not_touching_the_wall_does_not_pick_a_swatch() {
    let mut d = Drawing::default();
    let palette = DrawPalette { on: true, position: PalettePos::Bottom, colors: vec![COLOR_A, [1.0, 0.0, 0.0]] };
    let o = PaintOpts { hold: 0.3, continuous: false, palette: Some(&palette), fallback: [COLOR_A, COLOR_B] };
    // Touching mode, a hand that is NOT touching, passing over the right swatch.
    for i in 0..6 {
        d.update(&[sample(1, 1, Vec2::new(0.75, 0.97), Some(false))], i as f64 / 30.0, &o);
    }
    assert_eq!(d.swatch_active(2), vec![false, false], "a hand off the wall picks nothing");
    assert_eq!(d.current_colour(1, 1, [COLOR_A, COLOR_B]), COLOR_B, "its colour stays the fallback");
    // A touching hand over the same swatch does pick it.
    d.update(&[sample(1, 1, Vec2::new(0.75, 0.97), Some(true))], 1.0, &o);
    assert_eq!(d.swatch_active(2), vec![false, true], "touching the swatch picks it");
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

#[test]
fn a_render_gap_starts_a_new_stroke_not_a_line_across_the_wall() {
    // The surface is hidden / blacked out / at zero opacity, so `update` is not called for a
    // while; when it resumes, the hand's new point must not be joined to the pre-gap point.
    let mut d = Drawing::default();
    let o = opts(0.3);
    for i in 0..6 {
        d.update(&[sample(1, 0, Vec2::new(0.30 + 0.01 * i as f32, 0.30), Some(true))], i as f64 / 30.0, &o);
    }
    assert_eq!(d.strokes().len(), 1, "one stroke before the gap");
    let _ = d.take_segments();
    // Long gap (> LOST_HAND), then the hand reappears < MAX_JUMP away (so `jumped` would not fire).
    d.update(&[sample(1, 0, Vec2::new(0.40, 0.30), Some(true))], 2.0, &o);
    assert_eq!(d.strokes().len(), 2, "the resumed hand starts a fresh stroke");
    assert_eq!(d.strokes()[1].points, vec![Vec2::new(0.40, 0.30)], "it begins at the new point, not joined");
    let fresh = d.take_segments();
    assert!(fresh.iter().all(|s| s.a == s.b), "no line segment spans the gap");
}

#[test]
fn evicting_the_oldest_stroke_never_merges_into_an_active_hand() {
    // Hand A keeps its (oldest) stroke active while a stream of one-touch hands fills the cap. The
    // eviction must never alias A onto a foreign stroke, never underflow an index, and never drop
    // A itself — it evicts the oldest stroke no hand is still painting.
    // Hand A is hand 0 (colour A) and keeps moving, so its stroke is the oldest and keeps growing.
    // Each foreign hand is a fresh person's hand 1 (colour B) that touches exactly once.
    let mut d = Drawing::default();
    let o = opts(0.3);
    let mut t = 0.0;
    d.update(&[sample(1, 0, Vec2::new(0.10, 0.10), Some(true))], t, &o);
    for p in 0..(MAX_STROKES as u64 + 5) {
        t += 1.0 / 60.0;
        // A moves exactly MIN_STEP each frame within a small band, so it appends a point and stays
        // touching (active) and the oldest.
        let ax = 0.10 + MIN_STEP * (p % 20) as f32;
        d.update(
            &[sample(1, 0, Vec2::new(ax, 0.10), Some(true)), sample(1000 + p, 1, Vec2::new(0.50, 0.50), Some(true))],
            t,
            &o,
        );
    }
    // No colour-B (one-touch) stroke may have grown past a single point (that would be A's paint
    // aliased in), and A itself must still be painting (it is never the eviction victim).
    assert!(d.strokes().len() <= MAX_STROKES, "the cap holds");
    let foreign_grew = d.strokes().iter().filter(|s| s.rgb == COLOR_B && s.points.len() > 1).count();
    assert_eq!(foreign_grew, 0, "no one-touch colour-B stroke was aliased into and grown");
    assert!(d.is_painting(1, 0), "the hand on the oldest stroke keeps painting; eviction skips active strokes");
}

#[test]
fn a_departed_hands_pick_stops_highlighting_its_swatch() {
    let mut d = Drawing::default();
    let palette =
        DrawPalette { on: true, position: PalettePos::Bottom, colors: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] };
    let o = PaintOpts { hold: 0.3, continuous: false, palette: Some(&palette), fallback: [COLOR_A, COLOR_B] };
    d.update(&[sample(1, 1, Vec2::new(0.75, 0.97), Some(true))], 0.0, &o);
    assert_eq!(d.swatch_active(2), vec![false, true], "right swatch active while the hand is present");
    d.update(&[], 0.1, &o);
    d.update(&[], 0.1 + PICK_HELD + 0.1, &o);
    assert_eq!(d.swatch_active(2), vec![false, false], "no swatch stays active after the hand has left");
}

#[test]
fn clear_also_resets_the_swatch_highlight() {
    let mut d = Drawing::default();
    let palette =
        DrawPalette { on: true, position: PalettePos::Bottom, colors: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] };
    let o = PaintOpts { hold: 0.3, continuous: false, palette: Some(&palette), fallback: [COLOR_A, COLOR_B] };
    d.update(&[sample(1, 1, Vec2::new(0.75, 0.97), Some(true))], 0.0, &o);
    assert_eq!(d.swatch_active(2), vec![false, true]);
    assert_eq!(
        d.current_colour(1, 1, [COLOR_A, COLOR_B]),
        [0.0, 1.0, 0.0],
        "picked the right swatch (green) before the clear"
    );
    d.clear();
    assert_eq!(d.swatch_active(2), vec![false, false], "clear wipes the highlight too");
    assert_eq!(
        d.current_colour(1, 1, [COLOR_A, COLOR_B]),
        COLOR_B,
        "and the pick itself: the colour reverts to the fallback, so highlight and colour agree"
    );
}

#[test]
fn a_held_hand_resumes_without_re_holding_after_a_render_gap() {
    // Held mode (touching unknown): a hand is mid-stroke, a long render gap passes, then the hand
    // reappears moving. It must paint again at once (a fresh stroke, no line across the gap), not
    // have to hold still for `hold` seconds all over again.
    let mut d = Drawing::default();
    let o = opts(0.5);
    let mut t = 0.0;
    // Hold still to start, then paint a moving held stroke.
    for _ in 0..20 {
        d.update(&[sample(7, 1, Vec2::new(0.30, 0.30), None)], t, &o);
        t += 1.0 / 30.0;
    }
    for i in 1..6 {
        d.update(&[sample(7, 1, Vec2::new(0.30 + 0.02 * i as f32, 0.30), None)], t, &o);
        t += 1.0 / 30.0;
    }
    assert!(d.is_painting(7, 1), "painting a held stroke before the gap");
    let before = d.strokes().len();
    let _ = d.take_segments();
    // Long gap (> LOST_HAND), then the hand reappears moving, at a new spot.
    d.update(&[sample(7, 1, Vec2::new(0.60, 0.30), None)], t + 2.0, &o);
    assert_eq!(d.strokes().len(), before + 1, "a fresh stroke, started at once");
    assert!(d.is_painting(7, 1), "it is painting again immediately, with no new hold");
    let fresh = d.take_segments();
    assert!(fresh.iter().all(|s| s.a == s.b), "no line segment spans the gap");
}
