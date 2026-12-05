//! The Video source on the GPU: offline renders show the exact frame due at the render time, a
//! missing file shows the dim test card, and a cue can crossfade from a pattern to a video.

use glam::Vec2;
use lumencast_core::{Command, Project, Shape};
use lumencast_render::{crossfades, snapshot, wgpu, Crossfade, Engine, VideoStatus};

const FULL: [Vec2; 4] = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];

fn clip() -> String {
    format!("{}/../lumencast-video/assets/videos/waves.mp4", env!("CARGO_MANIFEST_DIR"))
}

fn project(source: &str) -> Project {
    let mut p = Project::default();
    p.projectors[0].width = 320;
    p.projectors[0].height = 180;
    p.projectors[0].surfaces[0].shape = Shape::Quad { corners: FULL };
    let id = p.projectors[0].surfaces[0].id;
    Command::parse(&format!("source {id} {source}")).and_then(|c| c.apply(&mut p)).unwrap();
    p
}

fn frame(engine: &mut Engine, device: &wgpu::Device, queue: &wgpu::Queue, p: &Project, t: f32) -> Vec<u8> {
    engine.render(device, queue, p, t, false);
    snapshot::read_rgba(device, queue, engine.output(p.projectors[0].id).unwrap()).unwrap()
}

fn mean(rgba: &[u8]) -> f32 {
    rgba.chunks(4).map(|p| (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) as f32).sum::<f32>()
        / (rgba.len() / 4) as f32
        / 3.0
}

#[test]
fn offline_video_renders_are_exact_and_move_with_time() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let p = project(&format!("video {}", clip()));
    let mut engine = Engine::new(&device);
    engine.set_blocking_loads(true);
    let a = frame(&mut engine, &device, &queue, &p, 1.0);
    let b = frame(&mut engine, &device, &queue, &p, 4.0);
    let a2 = frame(&mut engine, &device, &queue, &p, 1.0);
    assert!(mean(&a) > 10.0, "the clip is not black: {}", mean(&a));
    assert_ne!(a, b, "a later time shows a later frame");
    assert_eq!(a, a2, "the same time always gives the same picture");
    assert!(matches!(engine.compositor.media.video_status(&clip()), Some(VideoStatus::Playing { width: 1280, .. })));
}

#[test]
fn a_missing_video_shows_the_test_card_and_says_why() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let p = project("video /nowhere/missing.mp4");
    let mut engine = Engine::new(&device);
    engine.set_blocking_loads(true);
    let rgba = frame(&mut engine, &device, &queue, &p, 0.0);
    assert!(mean(&rgba) > 3.0, "dim test card, not black");
    let status = engine.compositor.media.video_status("/nowhere/missing.mp4");
    assert!(matches!(status, Some(VideoStatus::Missing(_) | VideoStatus::Unreadable(_))), "{status:?}");
}

#[test]
fn a_cue_crossfades_from_a_pattern_to_a_video() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let a = project("pattern");
    let b = project(&format!("video {}", clip()));
    let id = a.projectors[0].surfaces[0].id;
    let mut engine = Engine::new(&device);
    engine.set_blocking_loads(true);
    let only_a = frame(&mut engine, &device, &queue, &a, 2.0);
    let only_b = frame(&mut engine, &device, &queue, &b, 2.0);
    let incoming = lumencast_core::Look::of(b.surface(id).unwrap());
    engine.crossfades = crossfades(&a, &[lumencast_core::Layer { surface: id, incoming, mix: 0.5 }]);
    assert!(engine.crossfades.values().all(|x: &Crossfade| x.mix == 0.5));
    let mixed = frame(&mut engine, &device, &queue, &a, 2.0);
    assert!(mixed != only_a && mixed != only_b, "halfway shows both looks");
    assert_eq!(engine.compositor.layer_count(), 1);
}
