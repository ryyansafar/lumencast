use std::time::Duration;

use glam::Vec2;
use lumencast_core::light_model::{GridPicture, LightPattern, LIGHT_GRID};
use lumencast_core::people_mask::{AlignPoint, CameraAlignment};

use super::*;

const W: u32 = 192;
const H: u32 = 108;

/// A camera picture: the wall lit by a flat level with a darker person-sized box.
fn picture(level: u8, person_x: Option<u32>, counter: u64) -> Picture {
    let rgba = (0..W * H)
        .flat_map(|i| {
            let (x, y) = (i % W, i / W);
            let on = person_x.is_some_and(|px| (px..px + 20).contains(&x) && y > 30);
            let v = if on { level / 3 } else { level };
            [v, v, v, 255]
        })
        .collect();
    Picture { width: W, height: H, rgba: Arc::new(rgba), counter }
}

fn grid(level: u8) -> GridPicture {
    let p = picture(level, None, 0);
    GridPicture::of(W, H, &p.rgba, false, LIGHT_GRID, 1)
}

/// A model learned from flat pictures: the camera sees the projector's level as it is.
fn model() -> LightModel {
    let level = |p: LightPattern| match p {
        LightPattern::Black => 10,
        LightPattern::Grey => 128,
        _ => 200,
    };
    let caps: Vec<_> = LightPattern::ALL.iter().map(|p| (*p, grid(level(*p)))).collect();
    LightModel::fit(1, None, &caps, &DMat3::IDENTITY).unwrap()
}

fn flat(level: u8, time: f64) -> OutputFrame {
    let rgba = (0..160 * 90).flat_map(|_| [level, level, level, 255]).collect();
    OutputFrame { width: 160, height: 90, rgba: Arc::new(rgba), time }
}

fn job(k: u64, m: &Arc<LightModel>) -> AwareJob {
    let person = (k > 2).then_some(40 + (k as u32 * 4) % 100);
    AwareJob {
        now: k as f64 / 30.0,
        picture: picture(200, person, k + 1),
        mirror: k == 1,
        layers: vec![(m.clone(), DMat3::IDENTITY, flat(255, k as f64 / 30.0))],
        hint: None,
    }
}

#[test]
fn the_thread_gives_exactly_what_the_editor_thread_would() {
    let m = Arc::new(model());
    let mut direct = Subtractor::new();
    let mut sub = Subtractor::new();
    let mut thread = JobThread::start("test", move |j| run_job(&mut sub, j));
    for k in 0..40 {
        let want = run_job(&mut direct, job(k, &m)).frame;
        let id = thread.submit(job(k, &m));
        let got = thread.wait(id, Duration::from_secs(5)).expect("the thread answers").frame;
        assert_eq!(want.mask, got.mask, "picture {k}");
        assert_eq!(want.inside, got.inside);
        assert_eq!(
            (want.health, want.coverage, want.misfit, want.gain),
            (got.health, got.coverage, got.misfit, got.gain)
        );
    }
    let last = run_job(&mut direct, job(40, &m)).frame;
    assert_eq!(last.health, SubtractHealth::Working);
    assert!(last.mask.alpha.contains(&255), "the person is found");
}

fn temp_dir() -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("lumencast-light-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn aligned(project: &mut Project) {
    let mut a = CameraAlignment::new(1, None);
    a.points = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .iter()
        .map(|(x, y)| AlignPoint { camera: Vec2::new(*x, *y), projector: Vec2::new(*x, *y) })
        .collect();
    a.solve((1920, 1080)).unwrap();
    project.space.set_alignment(a);
}

#[test]
fn states_follow_the_alignment_and_the_saved_light() {
    let dir = temp_dir();
    let mut rt = ProjectionRuntime { data_dir: dir.clone(), ..Default::default() };
    let mut project = Project::default();
    rt.begin_frame(&project);
    assert_eq!(rt.state(1), AwareState::Off, "off until switched on");
    project.people.mask_mut(1).ignore_projection = true;
    rt.begin_frame(&project);
    assert_eq!(rt.state(1), AwareState::NotAligned);
    assert!(rt.warnings()[0].contains("needs the camera aligned first"));
    aligned(&mut project);
    rt.begin_frame(&project);
    assert_eq!(rt.state(1), AwareState::NeedsLight);
    assert!(rt.state(1).line().contains("Needs light calibration"));
    assert_eq!(
        rt.warnings(),
        vec!["Ignore the projection needs a light calibration first: align-camera 1 default light".to_string()]
    );
    assert!(rt
        .status_suffix(&project)
        .contains("; ignore the projection P1 needs a light calibration first: align-camera 1 default light"));
    // Learned and saved: it survives a restart (a new runtime reads it back).
    let key = alignment_key(&project.space.alignment(1, None).unwrap().matrix().unwrap());
    let mut m = model();
    m.alignment = key;
    let path = rt.save(m.clone()).unwrap();
    assert!(path.starts_with(light_dir(&dir)));
    rt.begin_frame(&project);
    assert_eq!(rt.state(1), AwareState::Waiting);
    let mut again = ProjectionRuntime { data_dir: dir.clone(), ..Default::default() };
    again.begin_frame(&project);
    assert_eq!(again.state(1), AwareState::Waiting);
    assert_eq!(again.model(&project, 1, &None).map(|m| m.alignment), Some(key));
    // A new alignment (the camera moved) asks for the light again.
    let mut a = project.space.alignment(1, None).unwrap().clone();
    a.points[2].camera = Vec2::new(0.9, 0.95);
    a.solve((1920, 1080)).unwrap();
    project.space.set_alignment(a);
    again.begin_frame(&project);
    assert_eq!(again.state(1), AwareState::NeedsLight);
    assert!(again.status_suffix(&project).contains("ignore the projection P1"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn states_word_the_health_line() {
    assert_eq!(AwareState::Working { coverage: 0.1 }.warning(1), None);
    assert!(AwareState::Moved.warning(2).unwrap().contains("P2: camera seems to have moved: align again"));
    assert!(AwareState::Moved.line().contains("align again"));
}
