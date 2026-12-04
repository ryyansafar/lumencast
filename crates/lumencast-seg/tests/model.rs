//! The real models on the test photo. Each test skips (passes with a note) when the models
//! have not been downloaded: run `scripts/fetch-models.sh seg` first.

use std::sync::Arc;
use std::time::{Duration, Instant};

use lumencast_seg::{
    find_model, Mask, OutputSize, PostConfig, Provider, SegConfig, SegEngine, SegError, SegFrame, SegModel, SegWorker,
    WorkerStatus,
};

/// The models that segment whole bodies (MODNet is a portrait model and misses most of the
/// walkers in the test photo).
const BODY_MODELS: [SegModel; 3] = [SegModel::Rvm, SegModel::MediaPipeSelfie, SegModel::MediaPipeLandscape];

/// The test photo (619x939: two people walking away, small people far behind them), or `None`
/// with a note when it or the model is missing.
fn setup(model: SegModel) -> Option<(Vec<u8>, u32, u32)> {
    let have_model = find_model(model.file_name(false)).or_else(|_| find_model(model.file_name(true))).is_ok();
    let photo = find_model("test/people-walking.jpg");
    let (true, Ok(photo)) = (have_model, photo) else {
        eprintln!("skipping: {} or the test photo is not downloaded (run scripts/fetch-models.sh seg)", model.name());
        return None;
    };
    let img = image::open(photo).expect("test photo").to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn engine(model: SegModel, provider: Provider) -> SegEngine {
    SegEngine::new(SegConfig { provider, ..SegConfig::with_model(model) }).expect("load model")
}

/// A few frames of the same picture, as a camera would give them.
fn settle(e: &mut SegEngine, rgba: &[u8], w: u32, h: u32) -> Mask {
    let mut m = e.segment(rgba, w, h).unwrap();
    for _ in 0..3 {
        m = e.segment(rgba, w, h).unwrap();
    }
    m
}

fn check_two_walkers(model: SegModel, m: &Mask) {
    let cov = m.coverage(0.5);
    assert!((0.15..0.45).contains(&cov), "{}: coverage {cov}", model.name());
    // Torsos (the black jacket, the red shirt) and hair are person; pavement and trees are not.
    for (what, b) in [
        ("left torso", (0.30, 0.33, 0.42, 0.45)),
        ("right torso", (0.58, 0.33, 0.72, 0.50)),
        ("left legs", (0.28, 0.55, 0.40, 0.70)),
        ("right hair", (0.64, 0.20, 0.70, 0.25)),
    ] {
        let v = m.region_mean(b.0, b.1, b.2, b.3);
        assert!(v > 0.75, "{}: {what} {v}", model.name());
    }
    for (what, b) in [
        ("pavement left", (0.0, 0.75, 0.15, 0.95)),
        ("pavement right", (0.80, 0.70, 0.92, 0.95)),
        ("trees", (0.0, 0.0, 0.2, 0.2)),
    ] {
        let v = m.region_mean(b.0, b.1, b.2, b.3);
        assert!(v < 0.1, "{}: {what} {v}", model.name());
    }
}

#[test]
fn finds_the_two_walkers() {
    for model in BODY_MODELS {
        let Some((rgba, w, h)) = setup(model) else { continue };
        let mut e = engine(model, Provider::Cpu);
        let m = settle(&mut e, &rgba, w, h);
        assert_eq!((m.width, m.height), engine_area(&e, w, h), "{}", model.name());
        check_two_walkers(model, &m);
        // At the camera's size the answer is the same.
        let mut post = e.config().post;
        post.output = OutputSize::Camera;
        e.set_post(post).unwrap();
        let big = e.segment(&rgba, w, h).unwrap();
        assert_eq!((big.width, big.height), (w, h));
        check_two_walkers(model, &big);
    }
}

/// The picture's area of the model input.
fn engine_area(e: &SegEngine, w: u32, h: u32) -> (u32, u32) {
    let p = lumencast_seg::Placement::new((w, h), e.input_size(), e.config().fit());
    (p.rect.2, p.rect.3)
}

#[test]
fn same_picture_same_answer() {
    for model in BODY_MODELS {
        let Some((rgba, w, h)) = setup(model) else { continue };
        let (mut a, mut b) = (engine(model, Provider::Cpu), engine(model, Provider::Cpu));
        let first = a.segment(&rgba, w, h).unwrap();
        assert_eq!(b.segment(&rgba, w, h).unwrap(), first, "{}: two engines", model.name());
        settle(&mut a, &rgba, w, h);
        a.reset();
        assert_eq!(a.segment(&rgba, w, h).unwrap(), first, "{}: after a reset", model.name());
    }
}

#[test]
fn an_empty_scene_has_nobody_in_it() {
    for model in BODY_MODELS {
        let Some(_) = setup(model) else { continue };
        let mut e = engine(model, Provider::Cpu);
        for (w, h, grey) in [(1280u32, 720u32, 128u8), (640, 480, 20), (300, 900, 230)] {
            let rgba: Vec<u8> = (0..w * h).flat_map(|_| [grey, grey, grey, 255]).collect();
            let m = settle(&mut e, &rgba, w, h);
            assert!(m.coverage(0.5) < 0.02, "{}: {w}x{h} grey {grey}: coverage {}", model.name(), m.coverage(0.5));
        }
    }
}

#[test]
fn motion_follows_people_arriving_and_standing_still() {
    let model = SegModel::MediaPipeSelfie;
    let Some((rgba, w, h)) = setup(model) else { return };
    let mut e = engine(model, Provider::Cpu);
    let empty: Vec<u8> = (0..w * h).flat_map(|_| [128, 128, 128, 255]).collect();
    settle(&mut e, &empty, w, h);
    e.segment(&rgba, w, h).unwrap();
    let arrived = e.motion().clone();
    assert!(arrived.energy > 0.05, "{arrived:?}");
    assert!(arrived.at(0.36, 0.4) > 0.3, "the torso arrived");
    let ((_, py), _) = arrived.peak().expect("a peak");
    assert!((0.1..0.95).contains(&py));
    for _ in 0..15 {
        e.segment(&rgba, w, h).unwrap();
    }
    assert!(e.motion().energy < 0.01, "standing still: {}", e.motion().energy);
}

#[test]
fn mirror_flips_the_mask() {
    let model = SegModel::MediaPipeSelfie;
    let Some((rgba, w, h)) = setup(model) else { return };
    let mut e = engine(model, Provider::Cpu);
    let plain = e.segment(&rgba, w, h).unwrap();
    e.reset();
    e.set_post(PostConfig { mirror: true, ..e.config().post }).unwrap();
    let mirrored = e.segment(&rgba, w, h).unwrap();
    let row = plain.width as usize;
    for (a, b) in plain.alpha.chunks(row).zip(mirrored.alpha.chunks(row)) {
        assert!(a.iter().eq(b.iter().rev()));
    }
}

#[test]
fn bad_pictures_and_missing_models_are_errors() {
    if setup(SegModel::MediaPipeLandscape).is_some() {
        let mut e = engine(SegModel::MediaPipeLandscape, Provider::Cpu);
        assert!(matches!(e.segment(&[0; 10], 4, 4), Err(SegError::InvalidFrame(_))));
        assert!(matches!(e.segment(&[], 0, 0), Err(SegError::InvalidFrame(_))));
    }
    let cfg = SegConfig { model_path: Some("/no/such/folder/model.onnx".into()), ..Default::default() };
    assert!(matches!(SegEngine::new(cfg), Err(SegError::ModelNotFound { .. })));
    let cfg = SegConfig { model_path: Some(std::env::temp_dir()), ..Default::default() };
    assert!(SegEngine::new(cfg).is_err(), "a folder is not a model");
}

/// CoreML (fp16 for RVM) must give about the same mask as the CPU (fp32).
#[cfg(target_os = "macos")]
#[test]
fn coreml_agrees_with_the_cpu() {
    for model in [SegModel::Rvm, SegModel::MediaPipeLandscape] {
        let Some((rgba, w, h)) = setup(model) else { continue };
        if model == SegModel::Rvm && find_model(model.file_name(true)).is_err() {
            continue;
        }
        let cpu = settle(&mut engine(model, Provider::Cpu), &rgba, w, h);
        let mut fast = engine(model, Provider::CoreMl);
        assert_eq!(fast.provider(), lumencast_seg::ActiveProvider::CoreMl);
        let m = settle(&mut fast, &rgba, w, h);
        check_two_walkers(model, &m);
        let (mut inter, mut union) = (0, 0);
        for (a, b) in cpu.alpha.iter().zip(&m.alpha) {
            inter += usize::from(*a >= 128 && *b >= 128);
            union += usize::from(*a >= 128 || *b >= 128);
        }
        let iou = inter as f32 / union.max(1) as f32;
        assert!(iou > 0.9, "{}: IoU {iou}", model.name());
    }
}

#[test]
fn the_worker_reports_results_without_blocking() {
    let model = SegModel::MediaPipeLandscape;
    let Some((rgba, w, h)) = setup(model) else { return };
    let worker = SegWorker::start("test", SegConfig { provider: Provider::Cpu, ..SegConfig::with_model(model) });
    let rgba = Arc::new(rgba);
    let start = Instant::now();
    let mut counter = 0;
    while start.elapsed() < Duration::from_secs(60) {
        counter += 1;
        let t = Instant::now();
        worker.submit(SegFrame { width: w, height: h, rgba: rgba.clone(), counter, timestamp: Instant::now() });
        assert!(t.elapsed() < Duration::from_millis(50), "submit must not wait for the model");
        if let WorkerStatus::Error(e) = worker.status() {
            panic!("{e}");
        }
        if worker.latest().is_some_and(|r| r.frame >= 3) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let r = worker.latest().expect("a result within 60 s");
    assert!(r.frame <= counter && r.inference_ms > 0.0);
    assert!((0.15..0.45).contains(&r.coverage), "{}", r.coverage);
    assert_eq!((r.width, r.height), (w, h));
    assert!(matches!(worker.status(), WorkerStatus::Ready { ms } if ms > 0.0));
    worker.set_post(PostConfig { mirror: true, ..PostConfig::default() });
    worker.reset();
}

#[test]
fn a_worker_without_a_model_reports_the_error() {
    let cfg = SegConfig { model_path: Some("/no/such/model.onnx".into()), ..Default::default() };
    let worker = SegWorker::start("missing", cfg);
    let start = Instant::now();
    while worker.status() == WorkerStatus::Loading && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(worker.status(), WorkerStatus::Error(e) if e.contains("not found")), "{:?}", worker.status());
    assert!(worker.latest().is_none());
}
