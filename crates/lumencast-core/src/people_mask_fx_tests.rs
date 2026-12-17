use super::*;

fn mask(w: u32, h: u32, counter: u64, on: impl Fn(u32, u32) -> bool) -> Mask {
    let alpha = (0..w * h).map(|i| if on(i % w, i / w) { 255 } else { 0 }).collect();
    Mask { width: w, height: h, alpha: Arc::new(alpha), counter }
}

const PARAMS: MaskParams = MaskParams { grow_cells: 4.0, feather_cells: 2.0 };

fn at(f: &MaskFrame, x: u32, y: u32) -> u8 {
    f.mask.alpha[(y * f.mask.width + x) as usize]
}

#[test]
fn distance_transform_matches_brute_force() {
    let (w, h) = (23, 17);
    let on: Vec<bool> = (0..w * h).map(|i| [5, 77, 200, 391].contains(&i)).collect();
    let d = distance(&on, w, h);
    for (i, got) in d.iter().enumerate() {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let best = (0..w * h)
            .filter(|j| on[*j])
            .map(|j| ((j % w) as f32 - x).hypot((j / w) as f32 - y))
            .fold(f32::MAX, f32::min);
        assert!((got - best).abs() < 1e-3, "cell {i}: {got} vs {best}");
    }
    assert!(distance(&[false; 6], 3, 2).iter().all(|d| *d > 1e4), "nothing on: far everywhere");
}

#[test]
fn grows_and_feathers_past_the_body() {
    let mut p = MaskProcessor::new();
    // A mask already at the grid size: a body 10 cells wide in the middle.
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let m = mask(w, h, 1, |x, _| (100..110).contains(&x));
    let f = p.update(0.0, Some(&m), PARAMS).clone();
    let y = h / 2;
    assert_eq!(at(&f, 105, y), 255, "inside the body");
    assert_eq!(at(&f, 113, y), 255, "within Grow (4 cells)");
    assert!((60..200).contains(&at(&f, 114, y)), "the feather ramps: {}", at(&f, 114, y));
    assert_eq!(at(&f, 116, y), 0, "past Grow + Feather");
    assert_eq!(at(&f, 96, y), 255, "on both sides");
    assert_eq!(f.health, MaskHealth::Working);
}

#[test]
fn hysteresis_keeps_a_flickering_edge_on() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let level = |a: u8, c| Mask { width: w, height: h, alpha: Arc::new(vec![a; (w * h) as usize]), counter: c };
    let zero = MaskParams { grow_cells: 0.0, feather_cells: 0.0 };
    assert_eq!(at(&p.update(0.0, Some(&level(100, 1)), zero).clone(), 0, 0), 0, "0.39 never turns a cell on");
    assert_eq!(at(&p.update(0.03, Some(&level(160, 2)), zero).clone(), 0, 0), 255, "0.63 does");
    assert_eq!(at(&p.update(0.06, Some(&level(100, 3)), zero).clone(), 0, 0), 255, "0.39 keeps it on");
    // Past the temporal hold, below 0.25 turns it off.
    assert_eq!(at(&p.update(0.40, Some(&level(40, 4)), zero).clone(), 0, 0), 0, "0.16 turns it off");
}

#[test]
fn the_leading_edge_is_pushed_ahead_and_the_trail_is_held() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let params = MaskParams { grow_cells: 0.0, feather_cells: 0.0 };
    // A body 20 cells wide moving right 3 cells per frame at 30 fps (90 cells/s).
    let body = |x0: u32, c: u64| mask(w, h, c, move |x, y| (x0..x0 + 20).contains(&x) && (20..100).contains(&y));
    let mut f = MaskFrame::default();
    for i in 0..10u32 {
        f = p.update(f64::from(i) / 30.0, Some(&body(40 + 3 * i, u64::from(i) + 1)), params).clone();
    }
    // Now the body spans 67..87.
    let lead = 90.0 * LATENCY_S;
    assert!((lead * 0.6..lead * 1.5).contains(&f.lead_cells), "lead {} cells, expected about {lead}", f.lead_cells);
    let y = 60;
    assert_eq!(at(&f, 87 + (lead * 0.6) as u32, y), 255, "ahead of the body: covered");
    assert_eq!(at(&f, 87 + (lead * 2.0) as u32, y), 0, "not too far ahead");
    // The trail: masks of the last 150 ms (4 frames back: x0 = 55) are still held.
    assert_eq!(at(&f, 59, y), 255, "behind the body, within the hold");
    assert_eq!(at(&f, 50, y), 0, "behind the hold");
    // Standing still, the lead goes away.
    for i in 10..20u32 {
        f = p.update(f64::from(i) / 30.0, Some(&body(67, u64::from(i) + 1)), params).clone();
    }
    assert!(f.lead_cells < 0.5, "{}", f.lead_cells);
    assert_eq!(at(&f, 92, y), 0);
}

#[test]
fn a_lost_camera_fades_the_mask_out_over_a_second() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let m = |c| mask(w, h, c, |x, _| x < 20);
    assert_eq!(p.update(0.0, None, PARAMS).health, MaskHealth::Waiting);
    let mut t = 0.0;
    for c in 1..=20 {
        t = c as f64 / 30.0;
        p.update(t, Some(&m(c)), PARAMS);
    }
    assert_eq!(p.frame().health, MaskHealth::Working);
    assert!((p.frame().envelope - 1.0).abs() < 1e-6, "full once working");
    // The camera stops: the same mask (same counter) or none at all.
    let mut log = Vec::new();
    while t < 4.0 {
        t += 1.0 / 30.0;
        let f = p.update(t, None, PARAMS);
        log.push((t, f.envelope, f.health, f.hold_left_s()));
    }
    // Lost is declared after LOST_AFTER_S, then the mask is held full for LOST_HOLD_S more, then
    // the fade begins and takes FADE_S.
    let lost_at = 20.0 / 30.0 + LOST_AFTER_S;
    let fade_at = lost_at + f64::from(LOST_HOLD_S);
    for (t, env, health, hold_left) in &log {
        let want_left = (fade_at - *t).max(0.0) as f32;
        assert!((hold_left - want_left).abs() < 0.04, "{t}: {hold_left} s of hold left, not {want_left}");
        if *t < lost_at - 0.02 {
            assert!((env - 1.0).abs() < 1e-6 && *health == MaskHealth::Working, "{t}: {env}");
        }
        if (lost_at + 0.02..fade_at - 0.02).contains(t) {
            assert_eq!(*health, MaskHealth::CameraLost);
            assert!((env - 1.0).abs() < 1e-6, "held full through the hold at {t}: {env}");
        }
        if *t > fade_at + 0.02 {
            assert_eq!(*health, MaskHealth::CameraLost);
            let expected = (1.0 - (*t - fade_at) as f32 / FADE_S).max(0.0);
            assert!((env - expected).abs() < 0.06, "{t}: {env} vs {expected}");
        }
    }
    assert_eq!(log.last().unwrap().1, 0.0, "gone after the hold plus the fade");
    // It comes back quickly once pictures arrive again.
    for c in 21..30 {
        t += 1.0 / 30.0;
        p.update(t, Some(&m(c)), PARAMS);
    }
    assert_eq!(p.frame().health, MaskHealth::Working);
    assert!(p.frame().envelope > 0.99);
}

#[test]
fn a_brief_dropout_within_the_hold_never_lowers_the_mask() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let m = |c| mask(w, h, c, |x, _| x < 20);
    let mut t = 0.0;
    for c in 1..=20 {
        t = c as f64 / 30.0;
        p.update(t, Some(&m(c)), PARAMS);
    }
    assert_eq!(p.frame().health, MaskHealth::Working);
    assert!((p.frame().envelope - 1.0).abs() < 1e-6);
    // The camera drops out for just short of LOST_AFTER_S + LOST_HOLD_S, then returns. The mask
    // is held full the whole time: nobody is re-lit by a momentary webcam hiccup.
    let gap = (LOST_AFTER_S + f64::from(LOST_HOLD_S)) - 0.05;
    let resume = t + gap;
    while t < resume {
        t += 1.0 / 30.0;
        let f = p.update(t, None, PARAMS);
        assert!((f.envelope - 1.0).abs() < 1e-6, "held full during a brief dropout at {t}: {}", f.envelope);
    }
    // A fresh picture arrives: straight back to Working, still full.
    t += 1.0 / 30.0;
    let f = p.update(t, Some(&m(21)), PARAMS);
    assert_eq!(f.health, MaskHealth::Working);
    assert!((f.envelope - 1.0).abs() < 1e-6, "no dip on recovery: {}", f.envelope);
}

#[test]
fn a_mask_covering_most_of_the_image_is_capped_not_blacked_out() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let mut t = 0.0;
    for c in 1..10 {
        t = c as f64 / 30.0;
        p.update(t, Some(&mask(w, h, c, |x, _| x < 30)), PARAMS);
    }
    assert!(p.frame().coverage < 0.3 && p.frame().health == MaskHealth::Working);
    // The camera suddenly sees everything as "person" (the projection, a light change).
    let mut c = 10;
    while t < 2.5 {
        t += 1.0 / 30.0;
        c += 1;
        p.update(t, Some(&mask(w, h, c, |_, _| true)), PARAMS);
    }
    let f = p.frame();
    assert_eq!(f.health, MaskHealth::TooMuch);
    assert!(f.coverage > COVERAGE_CAP);
    assert_eq!(f.envelope, 0.0, "faded out: the show stays lit");
    assert!(MaskHealth::TooMuch.warning().unwrap().contains("paused"));
    assert!(f.coverage > COVERAGE_HARD_CAP, "everything: paused however it got there");
    assert!(!f.jumped, "the hard cap fired, not the sudden-jump rule");
    // Back to normal.
    for _ in 0..20 {
        t += 1.0 / 30.0;
        c += 1;
        p.update(t, Some(&mask(w, h, c, |x, _| x < 30)), PARAMS);
    }
    assert_eq!(p.frame().health, MaskHealth::Working);
    assert!(p.frame().envelope > 0.99);
}

#[test]
fn coverage_counts_only_what_lands_on_the_projector() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    p.update(0.0, Some(&mask(w, h, 1, |x, _| x < 10)), PARAMS);
    // Only the left quarter of the camera picture lands on the projector.
    p.set_inside(7, |uv| uv.x < 0.25);
    p.update(0.03, Some(&mask(w, h, 2, |x, _| x < w / 4)), PARAMS);
    assert!(p.frame().coverage > 0.99, "{}", p.frame().coverage);
}

#[test]
fn big_masks_are_averaged_down_to_the_grid() {
    let m = mask(1280, 720, 1, |x, _| x < 640);
    let grid = MaskProcessor::grid_for(1280, 720);
    assert_eq!(grid, (320, 180));
    let a = resample(&m, grid);
    assert_eq!(a[0], 1.0);
    assert_eq!(a[319], 0.0);
    let mid = a[160];
    assert!((0.0..=1.0).contains(&mid));
}

#[test]
fn someone_walking_up_to_the_lens_stays_masked() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let zero = MaskParams { grow_cells: 0.0, feather_cells: 0.0 };
    // Over three seconds the body grows from 10% to 75% of the picture.
    for i in 0..=90u32 {
        let share = 0.1 + 0.65 * i as f32 / 90.0;
        let edge = (share * w as f32) as u32;
        p.update(f64::from(i) / 30.0, Some(&mask(w, h, u64::from(i) + 1, move |x, _| x < edge)), zero);
    }
    let f = p.frame();
    assert!(f.coverage > COVERAGE_CAP && f.coverage < COVERAGE_HARD_CAP, "{}", f.coverage);
    assert_eq!(f.health, MaskHealth::Working, "growing gradually is a person, not a glitch");
    assert!(f.envelope > 0.99);
    // A jump from there to 75% within a moment, from a low start, would have paused it.
    let mut q = MaskProcessor::new();
    q.update(0.0, Some(&mask(w, h, 1, |x, _| x < 20)), zero);
    q.update(0.1, Some(&mask(w, h, 2, move |x, _| x < w * 3 / 4)), zero);
    assert_eq!(q.frame().health, MaskHealth::TooMuch);
    assert!(q.frame().jumped, "the sudden-jump rule fired, not the hard cap");
}

#[test]
fn the_field_holds_the_distance_from_the_body_and_motion_the_edge_speed() {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let body = |x0: u32, c: u64| mask(w, h, c, move |x, _| (x0..x0 + 10).contains(&x));
    let f = p.update(0.0, Some(&body(100, 1)), PARAMS).clone();
    let field = |f: &MaskFrame, x: u32| field_cells(f.field.alpha[((h / 2) * w + x) as usize]);
    assert_eq!((f.field.width, f.field.height), (w, h));
    assert_eq!(field(&f, 105), 0.0, "inside the body");
    assert!((field(&f, 115) - 6.0).abs() < 0.2, "6 cells right of the body: {}", field(&f, 115));
    assert!((field(&f, 96) - 4.0).abs() < 0.2, "4 cells left of it: {}", field(&f, 96));
    assert_eq!(field(&f, 300), FIELD_RANGE_CELLS, "far away: the top of the range");
    assert_eq!(f.motion, 0.0, "the first mask has no motion");
    // Moving right 2 cells per frame at 30 fps: 60 cells per second.
    let mut f = f;
    for i in 1..6u32 {
        f = p.update(f64::from(i) / 30.0, Some(&body(100 + 2 * i, u64::from(i) + 1)), PARAMS).clone();
    }
    assert!((40.0..80.0).contains(&f.motion), "edge speed {} cells/s", f.motion);
}

/// What one new mask costs: `cargo test --release -p lumencast-core -- --ignored --nocapture
/// mask_processing_cost`.
#[test]
#[ignore]
fn mask_processing_cost() {
    let (w, h) = (256, 144);
    let mut p = MaskProcessor::new();
    let params = MaskParams { grow_cells: 12.0, feather_cells: 6.0 };
    let n = 300;
    let started = std::time::Instant::now();
    for k in 0..n {
        let x = 40 + (k % 160);
        let m = mask(w, h, k as u64 + 1, |px, py| {
            (x..x + 24).contains(&px) && py > 30 || (x + 30..x + 50).contains(&px) && py > 60
        });
        p.update(k as f64 / 30.0, Some(&m), params);
    }
    let ms = started.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
    println!("MaskProcessor: {ms:.2} ms per new mask ({w} x {h} in, {:?} grid)", p.grid());
}
