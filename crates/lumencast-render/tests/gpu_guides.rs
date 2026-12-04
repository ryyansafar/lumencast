//! GPU tests for the projector guides: the crosshair lands on the exact output pixel of the
//! point, guides never reach a blacked-out projector, and renders without guides (the CLI,
//! snapshots) are untouched. Set LUMENCAST_SNAPSHOT_DIR to keep the PNGs.

use glam::Vec2;
use lumencast_core::{Pattern, Project};
use lumencast_render::guides::{pixel_of, to_pixels, Guide, GuideSet, Guides};
use lumencast_render::{snapshot, wgpu, Engine};

fn at(rgba: &[u8], size: [u32; 2], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * size[0] + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn white(p: [u8; 4]) -> bool {
    p[..3].iter().all(|c| *c >= 250)
}

fn dark(p: [u8; 4]) -> bool {
    p[..3].iter().all(|c| *c < 110)
}

/// One projector filled with mid grey (so both the white line and its dark halo show).
fn grey_project() -> Project {
    let mut project = Project::default();
    let s = &mut project.projectors[0].surfaces[0];
    s.source.pattern = Pattern::Solid;
    s.source.color_a = [0.5, 0.5, 0.5];
    s.shape = lumencast_core::Shape::Quad {
        corners: [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)],
    };
    project
}

fn keep(device: &wgpu::Device, queue: &wgpu::Queue, rt: &lumencast_render::RenderTarget, name: &str) {
    if let Ok(dir) = std::env::var("LUMENCAST_SNAPSHOT_DIR") {
        snapshot::save_png(device, queue, rt, &std::path::Path::new(&dir).join(name)).unwrap();
    }
}

#[test]
fn crosshair_lands_on_the_points_output_pixel() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let project = grey_project();
    let pid = project.projectors[0].id;
    // A corner as the canvas stores it; the canvas draws its handle at point * raster size.
    let point = Vec2::new(0.3127, 0.6481);
    let mut engine = Engine::new(&device);
    engine.guides = Guides::from([(pid, GuideSet { guides: vec![Guide::Crosshair { at: point }] })]);
    engine.render(&device, &queue, &project, 0.0, false);
    assert!(engine.has_guides(pid));
    let out = engine.output(pid).unwrap();
    let size = out.size;
    let rgba = snapshot::read_rgba(&device, &queue, out).unwrap();
    keep(&device, &queue, out, "guides_crosshair.png");

    let expected = to_pixels(point, size);
    let [x, y] = pixel_of(point, size);
    assert!((x as f32 + 0.5 - expected.x).abs() <= 1.0 && (y as f32 + 0.5 - expected.y).abs() <= 1.0);
    // The vertical line runs the full height through column x, the horizontal one the full
    // width through row y, each 1 px wide over a dark 1 px halo, with the content beyond.
    for row in [0, size[1] / 4, size[1] - 1] {
        assert!(white(at(&rgba, size, x, row)), "column {x} at row {row}: {:?}", at(&rgba, size, x, row));
        assert!(dark(at(&rgba, size, x - 1, row)) && dark(at(&rgba, size, x + 1, row)), "halo at row {row}");
        assert!(!white(at(&rgba, size, x + 2, row)) && !dark(at(&rgba, size, x + 2, row)), "grey beyond the halo");
    }
    for col in [0, size[0] / 4, size[0] - 1] {
        assert!(white(at(&rgba, size, col, y)), "row {y} at column {col}");
        assert!(dark(at(&rgba, size, col, y - 1)) && dark(at(&rgba, size, col, y + 1)), "halo at column {col}");
    }
    let white_cols = (0..size[0]).filter(|c| white(at(&rgba, size, *c, size[1] / 4))).count();
    assert_eq!(white_cols, 1, "exactly one white column away from the horizontal line");

    // The canvas's own copy has no guides.
    let clean = snapshot::read_rgba(&device, &queue, engine.clean_output(pid).unwrap()).unwrap();
    assert!(!white(at(&clean, size, x, size[1] / 4)), "the clean image has no crosshair");
}

#[test]
fn outlines_and_rings_are_drawn_where_the_points_are() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let mut project = grey_project();
    project.projectors[0].surfaces[0].source.color_a = [0.0, 0.0, 0.0];
    let pid = project.projectors[0].id;
    let (a, b) = (Vec2::new(0.25, 0.25), Vec2::new(0.75, 0.25));
    let red = [255, 0, 0, 255];
    let guides = vec![
        Guide::Path { points: vec![a, b], closed: false, width: 2.0, color: [0, 255, 0, 255], halo: true },
        Guide::Ring { at: b, radius: 7.0, width: 2.0, color: red, halo: true },
        Guide::Label { at: a, offset: Vec2::new(10.0, -20.0), text: "TL".into(), color: red },
    ];
    let mut engine = Engine::new(&device);
    engine.guides = Guides::from([(pid, GuideSet { guides })]);
    engine.render(&device, &queue, &project, 0.0, false);
    let out = engine.output(pid).unwrap();
    let rgba = snapshot::read_rgba(&device, &queue, out).unwrap();
    keep(&device, &queue, out, "guides_shapes.png");
    let size = out.size;
    let mid = to_pixels((a + b) * 0.5, size);
    let p = at(&rgba, size, mid.x as u32, mid.y as u32);
    assert!(p[1] > 200 && p[0] < 40, "green line through its points: {p:?}");
    let ring = to_pixels(b, size) + Vec2::new(7.0, 0.0);
    let p = at(&rgba, size, ring.x as u32, ring.y as u32);
    assert!(p[0] > 200 && p[1] < 60, "red ring 7 px from its centre: {p:?}");
    let label = to_pixels(a, size) + Vec2::new(10.0, -20.0);
    let reds = (0..12).flat_map(|dx| (0..10).map(move |dy| (dx, dy))).filter(|(dx, dy)| {
        let p = at(&rgba, size, label.x as u32 + dx, label.y as u32 + dy);
        p[0] > 200 && p[1] < 60
    });
    assert!(reds.count() >= 8, "the label's glyphs are drawn");
}

#[test]
fn guides_never_reach_a_blacked_out_projector_or_an_unguided_render() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let mut project = grey_project();
    let pid = project.projectors[0].id;
    let set = GuideSet { guides: vec![Guide::Crosshair { at: Vec2::splat(0.5) }] };

    // What `lumencast-cli render`, the player and offline snapshots do: no guides set.
    let mut plain = Engine::new(&device);
    plain.render(&device, &queue, &project, 0.0, false);
    let reference = snapshot::read_rgba(&device, &queue, plain.output(pid).unwrap()).unwrap();
    assert!(!plain.has_guides(pid));

    let mut engine = Engine::new(&device);
    engine.guides = Guides::from([(pid, set.clone())]);
    engine.render(&device, &queue, &project, 0.0, false);
    assert_ne!(snapshot::read_rgba(&device, &queue, engine.output(pid).unwrap()).unwrap(), reference);
    assert_eq!(
        snapshot::read_rgba(&device, &queue, engine.clean_output(pid).unwrap()).unwrap(),
        reference,
        "the clean copy is exactly the unguided frame"
    );

    engine.guides.clear();
    engine.render(&device, &queue, &project, 0.0, false);
    assert_eq!(snapshot::read_rgba(&device, &queue, engine.output(pid).unwrap()).unwrap(), reference);

    project.projectors[0].blackout = true;
    engine.guides = Guides::from([(pid, set)]);
    engine.render(&device, &queue, &project, 0.0, false);
    assert!(!engine.has_guides(pid));
    let black = snapshot::read_rgba(&device, &queue, engine.output(pid).unwrap()).unwrap();
    assert!(black.chunks(4).all(|p| p[..3] == [0, 0, 0]), "blackout stays pure black");
}
