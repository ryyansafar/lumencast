//! Image and camera sources and React to movement, rendered headlessly and checked by pixel.
//! Skipped (with a note) when no GPU adapter is available.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use lumencast_core::{Command, Pattern, Project, React, ReactTarget, SourceKind};
use lumencast_render::{snapshot, Engine, LiveInputs, VideoFrame};

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    match snapshot::headless_device() {
        Ok((_i, _a, device, queue)) => Some((device, queue)),
        Err(e) => {
            eprintln!("no GPU available ({e}); skipping");
            None
        }
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lumencast-gpu-media-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A 64x32 PNG: left half red, right half blue.
fn write_poster(dir: &std::path::Path) {
    let img = image::RgbaImage::from_fn(64, 32, |x, _| {
        if x < 32 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 0, 255, 255])
        }
    });
    img.save(dir.join("poster.png")).unwrap();
}

/// One projector with one full-size surface showing `kind`.
fn project_with(kind: SourceKind) -> (Project, u32, u32) {
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    let s = &mut p.projectors[0].surfaces[0];
    s.shape = lumencast_core::Shape::Quad {
        corners: [Vec2::new(0.1, 0.1), Vec2::new(0.9, 0.1), Vec2::new(0.9, 0.9), Vec2::new(0.1, 0.9)],
    };
    s.source.kind = kind;
    let sid = s.id;
    (p, pid, sid)
}

fn render(engine: &mut Engine, device: &wgpu::Device, queue: &wgpu::Queue, p: &Project, pid: u32, t: f32) -> Vec<u8> {
    engine.render(device, queue, p, t, false);
    snapshot::read_rgba(device, queue, engine.output(pid).unwrap()).unwrap()
}

fn pixel(rgba: &[u8], uv: [f32; 2]) -> [u8; 3] {
    let (w, h) = (1920.0, 1080.0);
    let (x, y) = ((uv[0] * w) as usize, (uv[1] * h) as usize);
    let i = (y * 1920 + x) * 4;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

fn brightest(rgba: &[u8], from: [f32; 2], to: [f32; 2]) -> u8 {
    let mut max = 0;
    for y in (from[1] * 1080.0) as usize..(to[1] * 1080.0) as usize {
        for x in (from[0] * 1920.0) as usize..(to[0] * 1920.0) as usize {
            let i = (y * 1920 + x) * 4;
            max = max.max(rgba[i]).max(rgba[i + 1]).max(rgba[i + 2]);
        }
    }
    max
}

#[test]
fn image_source_shows_the_picture_warped_onto_the_surface() {
    let Some((device, queue)) = gpu() else { return };
    let dir = temp_dir("image");
    write_poster(&dir);
    let (p, pid, _) = project_with(SourceKind::Image { path: "poster.png".into() });
    let mut engine = Engine::new(&device);
    engine.set_media_root(Some(dir.clone()));
    engine.set_blocking_loads(true);
    let rgba = render(&mut engine, &device, &queue, &p, pid, 0.0);
    assert_eq!(pixel(&rgba, [0.3, 0.5]), [255, 0, 0], "left of the surface shows the red half");
    assert_eq!(pixel(&rgba, [0.7, 0.5]), [0, 0, 255], "right of the surface shows the blue half");
    assert_eq!(pixel(&rgba, [0.05, 0.5]), [0, 0, 0], "outside the surface stays black");
    if let Ok(out) = std::env::var("LUMENCAST_SNAPSHOT_DIR") {
        snapshot::save_png(&device, &queue, engine.output(pid).unwrap(), &PathBuf::from(out).join("image.png"))
            .unwrap();
    }
    let status = engine.compositor.image_status("poster.png");
    assert_eq!(status, Some(lumencast_render::ImageStatus::Ready { width: 64, height: 32 }));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_missing_image_shows_a_dim_test_card_and_appears_once_the_file_exists() {
    let Some((device, queue)) = gpu() else { return };
    let dir = temp_dir("missing");
    let (p, pid, _) = project_with(SourceKind::Image { path: "poster.png".into() });
    let mut engine = Engine::new(&device);
    engine.set_media_root(Some(dir.clone()));
    let rgba = render(&mut engine, &device, &queue, &p, pid, 0.0);
    let inside = brightest(&rgba, [0.15, 0.15], [0.85, 0.85]);
    assert!((60..200).contains(&inside), "dim test card, not black and not full brightness: {inside}");
    // The background loader reports the missing file a moment later.
    let start = Instant::now();
    while !matches!(engine.compositor.image_status("poster.png"), Some(lumencast_render::ImageStatus::Missing(_))) {
        assert!(start.elapsed() < Duration::from_secs(3), "{:?}", engine.compositor.image_status("poster.png"));
        render(&mut engine, &device, &queue, &p, pid, 0.0);
        std::thread::sleep(Duration::from_millis(20));
    }

    // The file turns up (e.g. copied in, or found with Locate…): picked up within the retry time.
    write_poster(&dir);
    let start = Instant::now();
    loop {
        let rgba = render(&mut engine, &device, &queue, &p, pid, 0.0);
        if pixel(&rgba, [0.3, 0.5]) == [255, 0, 0] {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(6), "the image never appeared");
        std::thread::sleep(Duration::from_millis(50));
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn camera_frames_are_shown_mirrored_and_a_missing_camera_is_a_dim_test_card() {
    let Some((device, queue)) = gpu() else { return };
    let (mut p, pid, sid) = project_with(SourceKind::Camera { device: None, mirror: true });
    let mut engine = Engine::new(&device);
    let rgba = render(&mut engine, &device, &queue, &p, pid, 0.0);
    let inside = brightest(&rgba, [0.15, 0.15], [0.85, 0.85]);
    assert!((60..200).contains(&inside), "no camera yet: dim test card ({inside})");

    // 2x1 camera picture: green on the left, white on the right.
    let rgba_frame = Arc::new(vec![0, 255, 0, 255, 255, 255, 255, 255]);
    let frame = VideoFrame { source: "cam".into(), counter: 1, width: 2, height: 1, rgba: rgba_frame };
    engine.live = LiveInputs { frames: [(sid, frame.clone())].into(), ..Default::default() };
    let rgba = render(&mut engine, &device, &queue, &p, pid, 0.1);
    assert_eq!(pixel(&rgba, [0.2, 0.5]), [255, 255, 255], "mirrored: white on the left");
    assert_eq!(pixel(&rgba, [0.8, 0.5]), [0, 255, 0], "mirrored: green on the right");

    Command::parse(&format!("mirror {sid} off")).unwrap().apply(&mut p).unwrap();
    let rgba = render(&mut engine, &device, &queue, &p, pid, 0.2);
    assert_eq!(pixel(&rgba, [0.2, 0.5]), [0, 255, 0]);

    // A new, bigger picture replaces the texture.
    let big = Arc::new([255u8, 0, 0, 255].repeat(8 * 4));
    engine.live.frames.insert(sid, VideoFrame { counter: 2, width: 8, height: 4, rgba: big, ..frame });
    let rgba = render(&mut engine, &device, &queue, &p, pid, 0.3);
    assert_eq!(pixel(&rgba, [0.5, 0.5]), [255, 0, 0]);
}

#[test]
fn react_brightness_runs_from_the_rest_level_to_full() {
    let Some((device, queue)) = gpu() else { return };
    let (mut p, pid, sid) = project_with(SourceKind::Pattern);
    let s = p.surface_mut(sid).unwrap();
    s.source.pattern = Pattern::Solid;
    s.source.color_a = [1.0, 1.0, 1.0];
    s.react = Some(React { target: ReactTarget::Brightness, rest: 0.2, ..React::default() });
    let mut engine = Engine::new(&device);
    let still = pixel(&render(&mut engine, &device, &queue, &p, pid, 0.0), [0.5, 0.5]);
    // 0.2 linear is about 124 in sRGB.
    assert!((110..140).contains(&still[0]), "standing still gives the rest level: {still:?}");
    engine.live.movement.insert(sid, 1.0);
    let moving = pixel(&render(&mut engine, &device, &queue, &p, pid, 0.1), [0.5, 0.5]);
    assert_eq!(moving, [255, 255, 255], "full movement gives full brightness");
    p.surface_mut(sid).unwrap().react = None;
    engine.live.movement.clear();
    assert_eq!(pixel(&render(&mut engine, &device, &queue, &p, pid, 0.2), [0.5, 0.5]), [255, 255, 255]);
}

#[test]
fn react_speed_freezes_a_pattern_when_nothing_moves() {
    let Some((device, queue)) = gpu() else { return };
    let (mut p, pid, sid) = project_with(SourceKind::Pattern);
    let s = p.surface_mut(sid).unwrap();
    s.source.pattern = Pattern::Plasma;
    s.react = Some(React { target: ReactTarget::Speed, rest: 0.0, ..React::default() });
    let mut engine = Engine::new(&device);
    let a = render(&mut engine, &device, &queue, &p, pid, 1.0);
    let b = render(&mut engine, &device, &queue, &p, pid, 2.0);
    assert!(a == b, "rest level 0 and no movement: the plasma stands still");
    engine.live.movement.insert(sid, 1.0);
    let c = render(&mut engine, &device, &queue, &p, pid, 3.0);
    assert!(b != c, "movement makes it run again");
}
