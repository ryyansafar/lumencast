//! End-to-end GPU test: render a two-projector project headlessly and check the pixels.
//! Set LUMENCAST_SNAPSHOT_DIR to also keep the PNGs for a visual check.

use glam::Vec2;
use lumencast_core::{Pattern, Project, Shape};
use lumencast_render::{snapshot, Engine};

fn pixel(rgba: &[u8], size: [u32; 2], uv: Vec2) -> [u8; 4] {
    let x = ((uv.x * size[0] as f32) as u32).min(size[0] - 1);
    let y = ((uv.y * size[1] as f32) as u32).min(size[1] - 1);
    let i = ((y * size[0] + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn lit(p: [u8; 4]) -> bool {
    p[0] as u32 + p[1] as u32 + p[2] as u32 > 30
}

/// A slanted edge of a solid white surface must fade over a pixel (multisampled coverage), not
/// jump straight from black to white in a 1-pixel staircase.
#[test]
fn slanted_surface_edges_are_antialiased() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let mut project = Project::default();
    let pid = project.projectors[0].id;
    let s = &mut project.projectors[0].surfaces[0];
    s.source.pattern = Pattern::Solid;
    s.source.color_a = [1.0, 1.0, 1.0];
    s.shape =
        Shape::Quad { corners: [Vec2::new(0.1, 0.1), Vec2::new(0.9, 0.1), Vec2::new(0.9, 0.9), Vec2::new(0.3, 0.9)] };
    let mut engine = Engine::new(&device);
    engine.render(&device, &queue, &project, 0.0, false);
    let out = engine.output(pid).unwrap();
    let rgba = snapshot::read_rgba(&device, &queue, out).unwrap();
    let [w, h] = out.size;
    let (mut rows, mut soft_rows) = (0, 0);
    for y in (h / 5..h * 4 / 5).step_by(7) {
        rows += 1;
        let row = &rgba[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
        let soft = row.chunks(4).take((w * 2 / 5) as usize).any(|p| (16..240).contains(&p[0]));
        soft_rows += soft as u32;
    }
    assert!(engine.compositor.samples() >= 1);
    if engine.compositor.samples() == 1 {
        eprintln!("note: this GPU has no 4x MSAA; edges are not anti-aliased");
        return;
    }
    assert!(soft_rows * 10 >= rows * 8, "only {soft_rows} of {rows} rows have intermediate edge pixels");
    let inside = pixel(&rgba, out.size, Vec2::new(0.6, 0.5));
    assert!(inside[..3].iter().all(|c| *c == 255), "the inside stays fully white: {inside:?}");
}

#[test]
fn renders_two_projectors_and_room() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let mut project = Project::default();
    let p1 = project.projectors[0].id;
    let p2 = project.add_projector();
    project.projectors[1].width = 1280;
    project.projectors[1].height = 720;
    let s2 = project
        .add_polygon(p2, "Triangle", vec![Vec2::new(0.2, 0.8), Vec2::new(0.5, 0.15), Vec2::new(0.8, 0.8)])
        .unwrap();
    {
        let s = project.surface_mut(s2).unwrap();
        s.source.pattern = Pattern::Solid;
        s.source.color_a = [1.0, 0.0, 0.0];
    }
    let q = project
        .add_quad(
            p1,
            "Small",
            [Vec2::new(0.02, 0.02), Vec2::new(0.08, 0.02), Vec2::new(0.08, 0.08), Vec2::new(0.02, 0.08)],
        )
        .unwrap();
    project.surface_mut(q).unwrap().enabled = false;
    let _ = Shape::default_quad_corners();

    let mut engine = Engine::new(&device);
    engine.playground.target.resize(&device, [960, 540]);
    for frame in 0..3 {
        engine.render(&device, &queue, &project, frame as f32 * 0.1, true);
    }

    let out1 = engine.output(p1).unwrap();
    let out2 = engine.output(p2).unwrap();
    assert_eq!(out2.size, [1280, 720]);
    let rgba1 = snapshot::read_rgba(&device, &queue, out1).unwrap();
    let rgba2 = snapshot::read_rgba(&device, &queue, out2).unwrap();

    // Projector 1: test card inside the default quad, black outside it, hidden surface not drawn.
    assert!(lit(pixel(&rgba1, out1.size, Vec2::new(0.5, 0.5))));
    assert!(!lit(pixel(&rgba1, out1.size, Vec2::new(0.03, 0.5))));
    assert!(!lit(pixel(&rgba1, out1.size, Vec2::new(0.05, 0.05))));
    // Projector 2: solid red triangle, black outside it.
    let inside = pixel(&rgba2, out2.size, Vec2::new(0.5, 0.6));
    assert!(inside[0] > 200 && inside[1] < 30 && inside[2] < 30, "{inside:?}");
    assert!(!lit(pixel(&rgba2, out2.size, Vec2::new(0.1, 0.2))));

    // Room: something is lit.
    let room = snapshot::read_rgba(&device, &queue, &engine.playground.target).unwrap();
    assert!(room.chunks(4).filter(|p| lit([p[0], p[1], p[2], p[3]])).count() > 1000);

    // Blackout turns projector 2 fully black.
    project.projector_mut(p2).unwrap().blackout = true;
    engine.render(&device, &queue, &project, 0.5, false);
    let dark = snapshot::read_rgba(&device, &queue, engine.output(p2).unwrap()).unwrap();
    assert!(dark.chunks(4).all(|p| !lit([p[0], p[1], p[2], p[3]])));
    project.projector_mut(p2).unwrap().blackout = false;
    engine.render(&device, &queue, &project, 0.5, true);

    if let Ok(dir) = std::env::var("LUMENCAST_SNAPSHOT_DIR") {
        let dir = std::path::Path::new(&dir);
        snapshot::save_png(&device, &queue, engine.output(p1).unwrap(), &dir.join("projector1.png")).unwrap();
        snapshot::save_png(&device, &queue, engine.output(p2).unwrap(), &dir.join("projector2.png")).unwrap();
        snapshot::save_png(&device, &queue, &engine.playground.target, &dir.join("room.png")).unwrap();
    }
}

/// A mask's Grow moves its edge by projector pixels and Feather makes a soft ramp across it.
#[test]
fn mask_feather_and_grow_shape_the_edge() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let mut project = Project::default();
    let pid = project.projectors[0].id;
    let s = &mut project.projectors[0].surfaces[0];
    s.source.pattern = Pattern::Solid;
    s.source.color_a = [1.0, 1.0, 1.0];
    s.shape = Shape::Quad { corners: [Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::ONE, Vec2::new(0.0, 1.0)] };
    // A 400 px wide mask in the middle of the 1920 x 1080 output.
    let (x0, x1) = (760.0 / 1920.0, 1160.0 / 1920.0);
    let corners = [Vec2::new(x0, 0.3), Vec2::new(x1, 0.3), Vec2::new(x1, 0.7), Vec2::new(x0, 0.7)];
    let mask = project.add_quad(pid, "Mask", corners).unwrap();
    project.surface_mut(mask).unwrap().role = lumencast_core::Role::Mask;
    let mut engine = Engine::new(&device);
    let mut row = |edge: lumencast_core::MaskEdge| -> Vec<u8> {
        project.surface_mut(mask).unwrap().mask_edge = edge;
        engine.render(&device, &queue, &project, 0.0, false);
        let out = engine.output(pid).unwrap();
        let rgba = snapshot::read_rgba(&device, &queue, out).unwrap();
        let [w, h] = out.size;
        assert_eq!([w, h], [1920, 1080]);
        let y = h / 2;
        rgba[(y * w * 4) as usize..((y + 1) * w * 4) as usize].chunks(4).map(|p| p[0]).collect()
    };
    let sharp = row(lumencast_core::MaskEdge::default());
    assert!(
        sharp[750] == 255 && sharp[770] == 0 && sharp[1150] == 0 && sharp[1170] == 255,
        "a hard edge at 760 / 1160"
    );
    let grown = row(lumencast_core::MaskEdge { feather: 0.0, grow: 30.0 });
    assert!(grown[735] == 0 && grown[725] == 255 && grown[1185] == 0 && grown[1195] == 255, "grown 30 px each side");
    let shrunk = row(lumencast_core::MaskEdge { feather: 0.0, grow: -30.0 });
    assert!(shrunk[780] == 255 && shrunk[800] == 0, "shrunk 30 px");
    let soft = row(lumencast_core::MaskEdge { feather: 60.0, grow: 0.0 });
    assert!(soft[720] == 255 && soft[800] == 0, "fully lit outside the feather, black inside it");
    let mid = soft[760];
    // Half the light half way across (the output is sRGB-encoded, so 50 % light reads ~188).
    assert!((170..205).contains(&mid), "half way across the 60 px feather: {mid}");
    assert!(soft[745] > mid && mid > soft[775], "a ramp, darker towards the inside");
}
