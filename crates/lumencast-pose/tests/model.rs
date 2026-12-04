//! The real models on the test photo. Each test skips (passes with a note) when the models
//! have not been downloaded: run `scripts/fetch-models.sh` first.

use std::time::{Duration, Instant};

use lumencast_pose::{
    find_model, Joint, PersonPose, PoseConfig, PoseEngine, PoseError, PoseModel, PoseWorker, Provider, TrackerConfig,
    Vec2, WorkerStatus,
};

/// The test photo (619x939: two people walking away, a few small people behind them), or
/// `None` with a note when it or the model is missing.
fn setup(model: PoseModel) -> Option<(Vec<u8>, u32, u32)> {
    let (Ok(_), Ok(photo)) = (find_model(model.file_name()), find_model("test/people-walking.jpg")) else {
        eprintln!("skipping: {} or the test photo is not downloaded (run scripts/fetch-models.sh)", model.name());
        return None;
    };
    let img = image::open(photo).expect("test photo").to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn engine(model: PoseModel, provider: Provider) -> PoseEngine {
    PoseEngine::new(PoseConfig { provider, ..PoseConfig::with_model(model) }).expect("load model")
}

fn y(p: &PersonPose, joints: &[Joint]) -> f32 {
    let seen: Vec<f32> = joints.iter().filter_map(|&j| p.seen(j)).map(|k| k.y).collect();
    assert!(!seen.is_empty(), "none of {joints:?} seen in {p:?}");
    seen.iter().sum::<f32>() / seen.len() as f32
}

fn check_two_walkers(model: PoseModel, people: &[PersonPose]) {
    let big: Vec<&PersonPose> = people.iter().filter(|p| p.bbox.size().y > 0.5).collect();
    assert_eq!(big.len(), 2, "{}: the two people in front: {people:#?}", model.name());
    for p in big {
        let head = p.head_point().expect("head").y;
        let hips = y(p, &[Joint::LeftHip, Joint::RightHip]);
        let ankles = p.feet_point().expect("feet").y;
        assert!(head < hips && hips < ankles, "{}: head {head} / hips {hips} / ankles {ankles}", model.name());
        assert!(ankles > 0.75 && head < 0.35, "{}: head {head}, ankles {ankles}", model.name());
        for k in p.keypoints.iter().filter(|k| k.seen()) {
            let near = p.bbox.grow(Vec2::splat(0.05));
            assert!(near.contains(k.pos()), "{}: keypoint {k:?} outside {:?}", model.name(), p.bbox);
        }
    }
}

#[test]
fn finds_the_two_people_with_plausible_keypoints() {
    for model in PoseModel::ALL {
        let Some((rgba, w, h)) = setup(model) else { continue };
        let people = engine(model, Provider::Cpu).detect(&rgba, w, h).unwrap();
        check_two_walkers(model, &people);
    }
}

#[test]
fn same_picture_same_answer() {
    let model = PoseModel::RtmoS;
    let Some((rgba, w, h)) = setup(model) else { return };
    let mut e = engine(model, Provider::Cpu);
    let first = e.detect(&rgba, w, h).unwrap();
    for _ in 0..3 {
        assert_eq!(e.detect(&rgba, w, h).unwrap(), first);
    }
}

#[test]
fn an_empty_scene_has_nobody_in_it() {
    for model in PoseModel::ALL {
        let Some(_) = setup(model) else { continue };
        let mut e = engine(model, Provider::Cpu);
        for (w, h, grey) in [(1280u32, 720u32, 128u8), (640, 480, 20), (300, 900, 230)] {
            let rgba: Vec<u8> = (0..w * h).flat_map(|_| [grey, grey, grey, 255]).collect();
            let people = e.detect(&rgba, w, h).unwrap();
            assert!(people.is_empty(), "{}: {w}x{h} grey {grey}: {people:?}", model.name());
        }
    }
}

#[test]
fn a_wrong_size_picture_is_an_error() {
    let Some(_) = setup(PoseModel::RtmoT) else { return };
    let mut e = engine(PoseModel::RtmoT, Provider::Cpu);
    assert!(matches!(e.detect(&[0; 10], 4, 4), Err(PoseError::InvalidFrame(_))));
    assert!(matches!(e.detect(&[], 0, 0), Err(PoseError::InvalidFrame(_))));
}

#[test]
fn a_missing_model_file_is_an_error() {
    let cfg = PoseConfig { model_path: Some("/no/such/folder/model.onnx".into()), ..Default::default() };
    assert!(matches!(PoseEngine::new(cfg), Err(PoseError::ModelNotFound { .. })));
    let cfg = PoseConfig { model_path: Some(std::env::temp_dir()), ..Default::default() };
    assert!(PoseEngine::new(cfg).is_err(), "a folder is not a model");
}

/// CoreML runs the network and the CPU the post-processing; the answer must match the CPU's.
#[cfg(target_os = "macos")]
#[test]
fn coreml_agrees_with_the_cpu() {
    for model in [PoseModel::RtmoT, PoseModel::MoveNetMultiPose] {
        let Some((rgba, w, h)) = setup(model) else { continue };
        let cpu = engine(model, Provider::Cpu).detect(&rgba, w, h).unwrap();
        let mut coreml = engine(model, Provider::CoreMl);
        assert_eq!(coreml.provider(), lumencast_pose::ActiveProvider::CoreMl);
        let fast = coreml.detect(&rgba, w, h).unwrap();
        check_two_walkers(model, &fast);
        let big = |v: &[PersonPose]| v.iter().filter(|p| p.bbox.size().y > 0.5).copied().collect::<Vec<_>>();
        for (a, b) in big(&cpu).iter().zip(big(&fast).iter()) {
            assert!((a.bbox.center() - b.bbox.center()).length() < 0.01, "{}: {a:?} vs {b:?}", model.name());
            for (ka, kb) in a.keypoints.iter().zip(&b.keypoints).filter(|(ka, kb)| ka.score > 0.6 && kb.score > 0.6) {
                assert!((ka.pos() - kb.pos()).length() < 0.02, "{}: {ka:?} vs {kb:?}", model.name());
            }
        }
        // An empty picture must not trip CoreML over zero detections.
        let grey: Vec<u8> = (0..w * h).flat_map(|_| [128, 128, 128, 255]).collect();
        assert!(coreml.detect(&grey, w, h).unwrap().is_empty());
    }
}

#[test]
fn the_worker_reports_results_without_blocking() {
    let model = PoseModel::RtmoT;
    let Some((rgba, w, h)) = setup(model) else { return };
    let cfg = PoseConfig { provider: Provider::Cpu, ..PoseConfig::with_model(model) };
    let worker = PoseWorker::start("test", cfg, TrackerConfig::default());
    let rgba = std::sync::Arc::new(rgba);
    let start = Instant::now();
    let mut counter = 0;
    while start.elapsed() < Duration::from_secs(60) {
        counter += 1;
        let t = Instant::now();
        worker.submit(lumencast_pose::PoseFrame {
            width: w,
            height: h,
            rgba: rgba.clone(),
            counter,
            timestamp: Instant::now(),
        });
        assert!(t.elapsed() < Duration::from_millis(50), "submit must not wait for the model");
        if let WorkerStatus::Error(e) = worker.status() {
            panic!("{e}");
        }
        if worker.latest().is_some_and(|r| r.people.len() >= 2) {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let r = worker.latest().expect("a result within 60 s");
    assert!(r.people.len() >= 2, "{:?}", r.people);
    assert!(r.frame <= counter && r.inference_ms > 0.0);
    assert!(matches!(worker.status(), WorkerStatus::Ready { ms } if ms > 0.0));
    let json = r.to_protocol_json("test");
    assert!(json.contains("\"type\":\"pose\"") && json.contains("\"layout\":\"coco17\""));
}

#[test]
fn a_worker_without_a_model_reports_the_error() {
    let cfg = PoseConfig { model_path: Some("/no/such/model.onnx".into()), ..Default::default() };
    let worker = PoseWorker::start("missing", cfg, TrackerConfig::default());
    let start = Instant::now();
    while worker.status() == WorkerStatus::Loading && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(worker.status(), WorkerStatus::Error(e) if e.contains("not found")), "{:?}", worker.status());
    assert!(worker.latest().is_none());
}
