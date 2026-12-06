use std::sync::Arc;

use super::*;
use crate::people_mask_fx::{MaskParams, MaskProcessor};

const GROW: f32 = 4.0;

fn params(sparks: bool, echo: bool) -> OutlineParams {
    OutlineParams { edge_cells: GROW, cells_per_px: 0.15, thickness: 8.0, speed: 1.0, sparks, echo }
}

/// A body `x0..x0 + 12` cells wide, rows 40..140, through the mask processor.
fn frames(xs: impl IntoIterator<Item = u32>) -> Vec<(f64, MaskFrame)> {
    let mut p = MaskProcessor::new();
    let (w, h) = MaskProcessor::grid_for(320, 180);
    let params = MaskParams { grow_cells: GROW, feather_cells: 2.0 };
    xs.into_iter()
        .enumerate()
        .map(|(i, x0)| {
            let alpha =
                (0..w * h)
                    .map(|j| if (x0..x0 + 12).contains(&(j % w)) && (40..140).contains(&(j / w)) { 255 } else { 0 });
            let m = Mask { width: w, height: h, alpha: Arc::new(alpha.collect()), counter: i as u64 + 1 };
            let t = i as f64 / 30.0;
            (t, p.update(t, Some(&m), params).clone())
        })
        .collect()
}

fn distance_at(f: &MaskFrame, uv: Vec2) -> f32 {
    let (w, h) = (f.field.width, f.field.height);
    let x = ((uv.x * w as f32) as u32).min(w - 1);
    let y = ((uv.y * h as f32) as u32).min(h - 1);
    field_cells(f.field.alpha[(y * w + x) as usize])
}

#[test]
fn sparks_are_born_on_the_edge_and_drift_outward() {
    let still = frames(std::iter::repeat_n(150, 40));
    let mut p = OutlineProcessor::new();
    let mut born_at = Vec::new();
    for (t, f) in &still {
        p.update(*t, f, params(true, false));
        if born_at.is_empty() && !p.sparks().is_empty() {
            born_at = p.sparks();
        }
    }
    let last = &still.last().unwrap().1;
    assert!(!born_at.is_empty(), "a standing person still gives a few sparks");
    for s in &born_at {
        let d = distance_at(last, s.uv);
        assert!((GROW - 0.75..GROW + 2.5).contains(&d), "born on the edge, past Grow: {d} cells");
    }
    let sparks = p.sparks();
    assert!(sparks.iter().all(|s| distance_at(last, s.uv) >= GROW - 0.75), "never inside the margin");
    assert!(sparks.iter().any(|s| distance_at(last, s.uv) > GROW + 3.0), "older sparks drifted outward");
    assert!(sparks.iter().all(|s| (0.0..=1.0).contains(&s.alpha) && s.size > 0.0));
    let resting = sparks.len();
    // Moving 3 cells a frame (90 cells/s): many more.
    let moving = frames((0..40).map(|i| 100 + 3 * i));
    let mut q = OutlineProcessor::new();
    for (t, f) in &moving {
        q.update(*t, f, params(true, false));
    }
    assert!(q.busy() > 0.9, "busy {}", q.busy());
    assert!(q.sparks().len() > resting * 4, "movement throws more sparks: {} vs {resting}", q.sparks().len());
    assert!(q.sparks().len() <= MAX_SPARKS);
    // Speed 0 holds them: nothing new is born.
    let mut r = OutlineProcessor::new();
    for (t, f) in &still {
        r.update(*t, f, OutlineParams { speed: 0.0, ..params(true, false) });
    }
    assert!(r.sparks().is_empty());
}

#[test]
fn echo_keeps_the_outlines_of_the_last_moments() {
    let moving = frames((0..90).map(|i| 60 + 2 * i));
    let mut p = OutlineProcessor::new();
    for (t, f) in &moving {
        p.update(*t, f, params(false, true));
    }
    let now = moving.last().unwrap().0;
    let echoes = p.echoes(now);
    assert_eq!(echoes.len(), ECHO_LAYERS, "a full trail");
    assert!(echoes.windows(2).all(|e| e[0].age < e[1].age), "newest first");
    let oldest = echoes.last().unwrap().age as f64;
    assert!(oldest <= ECHO_STEP_S * (ECHO_LAYERS + 1) as f64, "{oldest}");
    assert!(p.sparks().is_empty(), "no sparks unless asked");
    // A different grid (another camera) starts over.
    let mut small = moving.last().unwrap().1.clone();
    small.field = Mask { width: 16, height: 9, alpha: Arc::new(vec![255; 144]), counter: 999 };
    p.update(now + 0.03, &small, params(false, true));
    assert_eq!(p.echoes(now + 0.03).len(), 1);
}
