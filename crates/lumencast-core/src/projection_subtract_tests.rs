use super::*;
use crate::light_model::LightModel;
use crate::projection_testkit::{content, iou, truth_mask, Body, Scene, CAM, PROJ};

/// Runs `frames` pictures of `people` lit by moving content; returns the last result.
fn run(
    sub: &mut Subtractor,
    scene: &mut Scene,
    model: &LightModel,
    people: &[Body],
    frames: u32,
    t0: f64,
) -> SubtractFrame {
    let aligned = scene.to_projector;
    run_aligned(sub, scene, model, people, frames, t0, aligned)
}

/// [`run`] with the alignment the editor believes in (the scene's own, unless the camera moved).
fn run_aligned(
    sub: &mut Subtractor,
    scene: &mut Scene,
    model: &LightModel,
    people: &[Body],
    frames: u32,
    t0: f64,
    aligned: DMat3,
) -> SubtractFrame {
    for k in 0..frames {
        let t = t0 + f64::from(k) / 30.0;
        let frame = content(t as f32);
        let rgba = scene.picture(&frame, people);
        let pic = Picture { width: CAM.0, height: CAM.1, rgba: &rgba, counter: (t * 1000.0) as u64 + 1, mirror: false };
        let layer = Layer { model, to_projector: aligned, frame: &frame };
        sub.update(t, &pic, &[layer], None);
    }
    sub.frame().clone()
}

fn found(f: &SubtractFrame) -> Vec<bool> {
    f.mask.alpha.iter().map(|a| *a >= 128).collect()
}

/// The person's cells inside the lit area.
fn lit_truth(people: &[Body], f: &SubtractFrame) -> Vec<bool> {
    let t = truth_mask(people, (f.mask.width, f.mask.height));
    t.iter().zip(f.inside.iter()).map(|(t, i)| *t && *i).collect()
}

#[test]
fn finds_a_person_lit_by_the_projection() {
    let mut scene = Scene::default();
    let model = scene.learn();
    let mut sub = Subtractor::new();
    let people = [Body::at(0.45)];
    let f = run(&mut sub, &mut scene, &model, &people, 6, 0.0);
    assert_eq!(f.health, SubtractHealth::Working);
    let score = iou(&found(&f), &lit_truth(&people, &f));
    assert!(score > 0.7, "projection-aware IoU {score}");
    assert!(f.coverage < 0.2, "only the person: {}", f.coverage);
}

/// What plain background subtraction and a naive colour difference make of the same picture.
#[test]
fn plain_background_subtraction_and_naive_difference_fail_where_it_works() {
    let mut scene = Scene::default();
    let people = [Body::at(0.45)];
    let size = Subtractor::grid_for(CAM.0, CAM.1);
    let grid = |rgba: &[u8]| crate::light_model::GridPicture::of(CAM.0, CAM.1, rgba, false, size, 1);
    // Background learned on the empty wall a moment earlier (other content was playing).
    let empty = grid(&scene.picture(&content(0.0), &[]));
    let frame = content(1.5);
    let live = grid(&scene.picture(&frame, &people));
    let truth = truth_mask(&people, size);
    let differs = |a: [f32; 3], b: [f32; 3]| {
        l1(a, b) / (0.036 + 0.16 * 0.5 * (a.iter().sum::<f32>() + b.iter().sum::<f32>())) > 1.0
    };
    let background: Vec<bool> = live.rgb.iter().zip(&empty.rgb).map(|(a, b)| differs(*a, *b)).collect();
    // Naive: the projector's picture warped into the camera, compared as it is.
    let table = crate::light_model::srgb_table();
    let (w, h) = (size.0 as usize, size.1 as usize);
    let naive: Vec<bool> = (0..w * h)
        .map(|i| {
            let uv = Vec2::new(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
            let p = apply(&scene.to_projector, uv.as_dvec2()).map(|q| q.as_vec2());
            match p.filter(|q| (0.0..=1.0).contains(&q.x) && (0.0..=1.0).contains(&q.y)) {
                Some(q) => differs(live.rgb[i], frame.sample(q, table)),
                None => false,
            }
        })
        .collect();
    let bg = iou(&background, &truth);
    let nv = iou(&naive, &truth);
    assert!(bg < 0.4, "background subtraction is fooled by the changing projection: IoU {bg}");
    assert!(nv < 0.4, "a naive colour difference is fooled by the camera's response: IoU {nv}");
    let model = scene.learn();
    let f = run(&mut Subtractor::new(), &mut scene, &model, &people, 6, 1.5);
    let ours = iou(&found(&f), &lit_truth(&people, &f));
    assert!(ours > 0.7 && ours > bg + 0.3 && ours > nv + 0.3, "ours {ours}, background {bg}, naive {nv}");
}

#[test]
fn follows_the_camera_changing_its_exposure() {
    let mut scene = Scene::default();
    let model = scene.learn();
    let mut sub = Subtractor::new();
    let people = [Body::at(0.6)];
    run(&mut sub, &mut scene, &model, &people, 4, 0.0);
    // Automatic exposure and white balance kick in.
    scene.exposure = [1.35, 1.25, 1.1];
    let f = run(&mut sub, &mut scene, &model, &people, 8, 0.2);
    assert_eq!(f.health, SubtractHealth::Working);
    assert!((f.gain[0] - 1.35).abs() < 0.12 && (f.gain[2] - 1.1).abs() < 0.12, "gain {:?}", f.gain);
    let score = iou(&found(&f), &lit_truth(&people, &f));
    assert!(score > 0.7, "IoU {score} after the exposure change");
}

#[test]
fn a_wrong_model_does_not_flood_the_mask() {
    let mut scene = Scene::default();
    let mut model = scene.learn();
    // A badly wrong model: colours swapped.
    for m in model.response.iter_mut() {
        m.swap(0, 2);
        m.swap(3, 5);
        m.swap(6, 8);
        m.rotate_left(3);
    }
    let mut sub = Subtractor::new();
    let f = run(&mut sub, &mut scene, &model, &[], 6, 0.0);
    let flagged = found(&f).iter().filter(|o| **o).count();
    let lit = f.inside.iter().filter(|i| **i).count();
    assert!((flagged as f32) < 0.05 * lit as f32, "{flagged} of {lit} cells, health {:?}", f.health);
    // Kept up for seconds on the empty wall: the camera seems to have moved.
    let f = run(&mut sub, &mut scene, &model, &[], 100, 0.2);
    assert_eq!(f.health, SubtractHealth::Moved, "misfit {}", f.misfit);
    assert!(found(&f).iter().all(|o| !o));
}

#[test]
fn a_moved_camera_is_noticed() {
    let mut scene = Scene::default();
    let model = scene.learn();
    let mut sub = Subtractor::new();
    let f = run(&mut sub, &mut scene, &model, &[], 4, 0.0);
    assert_eq!(f.health, SubtractHealth::Working);
    assert!(f.misfit < 0.15, "the empty wall fits: {}", f.misfit);
    // The camera is knocked: the picture shifts by a tenth.
    let shifted = Scene {
        to_projector: scene.to_projector * DMat3::from_translation(glam::DVec2::new(0.1, 0.03)),
        ..scene.clone()
    };
    let mut moved = shifted;
    let f = run_aligned(&mut sub, &mut moved, &model, &[], 120, 0.2, scene.to_projector);
    assert_eq!(f.health, SubtractHealth::Moved, "misfit {}", f.misfit);
}

#[test]
fn blobs_bigger_than_a_person_or_specks_are_dropped() {
    let size = (20, 10);
    let mut on = vec![false; 200];
    on[0] = true; // a speck
    for y in 2..6 {
        for x in 10..13 {
            on[y * 20 + x] = true; // 12 cells: a person
        }
    }
    let kept = drop_blobs(&on, size, 100);
    assert!(!kept[0] && kept[3 * 20 + 11]);
    assert!(drop_blobs(&[true; 200], size, 100).iter().all(|k| !k), "one huge blob goes");
}

#[test]
fn dark_spots_hold_what_was_on() {
    let mut scene = Scene::default();
    let model = scene.learn();
    let mut sub = Subtractor::new();
    let people = [Body::at(0.5)];
    run(&mut sub, &mut scene, &model, &people, 5, 0.0);
    // The projector goes black on the person (the people mask) and the room is dark there.
    let black = crate::projection_testkit::flat([0, 0, 0]);
    scene.noise = 0.0;
    let still = |sub: &mut Subtractor, scene: &mut Scene, t: f64| {
        let rgba = scene.picture(&black, &people);
        let pic = Picture { width: CAM.0, height: CAM.1, rgba: &rgba, counter: (t * 1000.0) as u64, mirror: false };
        sub.update(t, &pic, &[Layer { model: &model, to_projector: scene.to_projector, frame: &black }], None).clone()
    };
    let f = still(&mut sub, &mut scene, 0.5);
    let centre = |f: &SubtractFrame| {
        let (w, h) = (f.mask.width as usize, f.mask.height as usize);
        f.mask.alpha[(h * 6 / 10) * w + w / 2]
    };
    assert_eq!(centre(&f), 255, "held while the camera cannot tell");
    let f = still(&mut sub, &mut scene, 0.5 + UNKNOWN_HOLD_S + 0.5);
    assert_eq!(centre(&f), 0, "not forever");
    let _ = PROJ;
}

/// What one camera picture costs: `cargo test --release -p lumencast-core -- --ignored
/// --nocapture subtraction_cost`.
#[test]
#[ignore]
fn subtraction_cost() {
    let mut scene = Scene::default();
    let model = scene.learn();
    let frames: Vec<OutputFrame> = (0..8).map(|k| content(k as f32 * 0.1)).collect();
    // A 1280 x 720 camera picture, as most webcams deliver.
    let big: Vec<u8> = {
        let small = scene.picture(&frames[0], &[Body::at(0.4)]);
        let mut out = Vec::with_capacity(1280 * 720 * 4);
        for y in 0..720 {
            for x in 0..1280 {
                let i = ((y * CAM.1 as usize / 720) * CAM.0 as usize + x * CAM.0 as usize / 1280) * 4;
                out.extend_from_slice(&small[i..i + 4]);
            }
        }
        out
    };
    let mut sub = Subtractor::new();
    let n = 200;
    let started = std::time::Instant::now();
    for k in 0..n {
        let frame = &frames[k % frames.len()];
        let pic = Picture { width: 1280, height: 720, rgba: &big, counter: k as u64 + 1, mirror: false };
        sub.update(k as f64 / 30.0, &pic, &[Layer { model: &model, to_projector: scene.to_projector, frame }], None);
    }
    let ms = started.elapsed().as_secs_f64() * 1000.0 / n as f64;
    println!("Subtractor: {ms:.2} ms per 1280 x 720 picture");
}
