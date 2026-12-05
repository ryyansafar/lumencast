//! Soft edges and the projector edge fade on the GPU: the edge of a quad or a drawn shape goes
//! dark, its inside is untouched, the fade rises steadily over the width in projector pixels
//! (whatever the quad's stretch), soft edges off is pixel-identical to never having had them, and
//! guides drawn over a fading projector stay as they are. With `LUMENCAST_SOFT_RENDERS=1` the
//! off / on pictures are written to `design/renders/` for a look.

use glam::Vec2;
use lumencast_core::{Command, Pattern, Project, Shape, SoftEdges};
use lumencast_render::guides::{Guide, GuideSet, Guides};
use lumencast_render::{snapshot, wgpu, Engine};

const W: u32 = 1920;
const H: u32 = 1080;

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    match snapshot::headless_device() {
        Ok((_i, _a, device, queue)) => Some((device, queue)),
        Err(e) => {
            eprintln!("no GPU available ({e}); skipping");
            None
        }
    }
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> [Vec2; 4] {
    [Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)]
}

/// One 1920 x 1080 projector whose only surface is the quad `corners` in solid white.
fn white_quad(corners: [Vec2; 4]) -> Project {
    let mut p = Project::default();
    let s = &mut p.projectors[0].surfaces[0];
    s.source.pattern = Pattern::Solid;
    s.source.color_a = [1.0, 1.0, 1.0];
    s.shape = Shape::Quad { corners };
    p
}

fn run(p: &mut Project, line: &str) {
    Command::parse(line).and_then(|c| c.apply(p)).unwrap_or_else(|e| panic!("{line}: {e}"));
}

fn render(engine: &mut Engine, device: &wgpu::Device, queue: &wgpu::Queue, p: &Project) -> Vec<u8> {
    engine.render(device, queue, p, 0.0, false);
    snapshot::read_rgba(device, queue, engine.output(p.projectors[0].id).unwrap()).unwrap()
}

fn frame(device: &wgpu::Device, queue: &wgpu::Queue, p: &Project) -> Vec<u8> {
    render(&mut Engine::new(device), device, queue, p)
}

fn red(rgba: &[u8], x: u32, y: u32) -> u8 {
    rgba[((y * W + x) * 4) as usize]
}

/// The red channel along row `y` from `x0` (inclusive) to `x1` (exclusive).
fn row(rgba: &[u8], y: u32, x0: u32, x1: u32) -> Vec<u8> {
    (x0..x1).map(|x| red(rgba, x, y)).collect()
}

fn column(rgba: &[u8], x: u32, y0: u32, y1: u32) -> Vec<u8> {
    (y0..y1).map(|y| red(rgba, x, y)).collect()
}

fn rises_steadily(values: &[u8]) -> bool {
    values.windows(2).all(|w| u16::from(w[1]) + 1 >= u16::from(w[0]))
}

#[test]
fn a_soft_quad_fades_by_projector_pixels_on_every_side() {
    let Some((device, queue)) = gpu() else { return };
    // x 480..1440, y 270..810 on the 1920 x 1080 image.
    let mut p = white_quad(rect(0.25, 0.25, 0.75, 0.75));
    let hard = frame(&device, &queue, &p);
    assert_eq!(red(&hard, 482, 540), 255, "without soft edges the edge is full white");
    run(&mut p, "soft-edges 1 on");
    run(&mut p, "soft-edges 1 width 80");
    let soft = frame(&device, &queue, &p);
    let across = row(&soft, 540, 480, 570);
    assert!(across[1] < 30, "dark right at the outline: {}", across[1]);
    assert!(rises_steadily(&across), "the fade only gets brighter inwards: {across:?}");
    assert_eq!(across[85], 255, "full white past the 80 px fade");
    let down = column(&soft, 960, 270, 360);
    for d in [10usize, 20, 40, 60] {
        let (l, t) = (i32::from(across[d]), i32::from(down[d]));
        assert!((l - t).abs() <= 3, "{d} px in: left edge {l}, top edge {t}");
    }
    for (x, y) in [(960, 540), (600, 400), (1300, 700)] {
        assert_eq!(red(&soft, x, y), red(&hard, x, y), "the inside is unchanged at ({x}, {y})");
    }
}

#[test]
fn a_stretched_quad_fades_over_the_same_pixels() {
    let Some((device, queue)) = gpu() else { return };
    let profile = |corners: [Vec2; 4], y: u32| {
        let mut p = white_quad(corners);
        run(&mut p, "soft-edges 1 on");
        run(&mut p, "soft-edges 1 width 40");
        let rgba = frame(&device, &queue, &p);
        let x0 = (corners[0].x * W as f32) as u32;
        row(&rgba, y, x0, x0 + 50)
    };
    // A square-ish quad and a long thin one (1728 x 216 px), both starting at x = 96.
    let square = profile(rect(0.05, 0.25, 0.45, 0.75), 540);
    let long = profile(rect(0.05, 0.4, 0.95, 0.6), 540);
    for d in [5usize, 10, 20, 30, 45] {
        let (a, b) = (i32::from(square[d]), i32::from(long[d]));
        assert!((a - b).abs() <= 3, "{d} px in: {a} on the square, {b} on the stretched quad");
    }
}

#[test]
fn a_drawn_shape_fades_at_its_outline_and_keeps_its_inside() {
    let Some((device, queue)) = gpu() else { return };
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    p.projectors[0].surfaces.clear();
    let pts = vec![Vec2::new(0.2, 0.8), Vec2::new(0.5, 0.15), Vec2::new(0.8, 0.8)];
    let id = p.add_polygon(pid, "Triangle", pts).unwrap();
    let s = p.surface_mut(id).unwrap();
    s.source.pattern = Pattern::Plasma;
    let hard = frame(&device, &queue, &p);
    run(&mut p, &format!("soft-edges {id} on"));
    run(&mut p, &format!("soft-edges {id} width 60"));
    let soft = frame(&device, &queue, &p);
    // The bottom edge is at y = 864; just above it is dark, 100 px above it is unchanged.
    let luma = |rgba: &[u8], x: u32, y: u32| {
        let i = ((y * W + x) * 4) as usize;
        u32::from(rgba[i]) + u32::from(rgba[i + 1]) + u32::from(rgba[i + 2])
    };
    assert!(luma(&hard, 960, 862) > 60, "the plasma reaches the edge without soft edges");
    assert!(luma(&soft, 960, 862) < 30, "dark at the outline: {}", luma(&soft, 960, 862));
    let up: Vec<u32> = (0..70).map(|d| luma(&soft, 960, 862 - d) * 1000 / luma(&hard, 960, 862 - d).max(1)).collect();
    assert!(up.windows(2).all(|w| w[1] + 15 >= w[0]), "the share of light rises inwards: {up:?}");
    for (x, y) in [(960, 700), (900, 600), (1000, 500)] {
        assert_eq!(luma(&soft, x, y), luma(&hard, x, y), "the inside is unchanged at ({x}, {y})");
    }
}

#[test]
fn soft_edges_off_is_pixel_identical() {
    let Some((device, queue)) = gpu() else { return };
    let corners = [Vec2::new(0.1, 0.1), Vec2::new(0.9, 0.15), Vec2::new(0.85, 0.9), Vec2::new(0.2, 0.8)];
    let mut p = white_quad(corners);
    p.projectors[0].surfaces[0].source.pattern = Pattern::TestCard;
    let plain = frame(&device, &queue, &p);
    let s = &mut p.projectors[0].surfaces[0];
    s.soft_edges = SoftEdges { on: false, width: 300.0, ..SoftEdges::default() };
    s.soft_edges.shape = lumencast_core::FadeShape::Long;
    assert!(frame(&device, &queue, &p) == plain, "off (with other settings) draws exactly as before");
    p.projectors[0].surfaces[0].soft_edges = SoftEdges { on: true, width: 0.0, ..SoftEdges::default() };
    assert!(frame(&device, &queue, &p) == plain, "a width of 0 draws exactly as before");
    // Switching off again in the same engine (cached mesh) also restores every pixel of the
    // second frame.
    p.projectors[0].surfaces[0].soft_edges = SoftEdges::default();
    let mut engine = Engine::new(&device);
    render(&mut engine, &device, &queue, &p);
    let plain_second = render(&mut engine, &device, &queue, &p);
    let mut engine = Engine::new(&device);
    p.projectors[0].surfaces[0].soft_edges = SoftEdges { on: true, ..SoftEdges::default() };
    let soft = render(&mut engine, &device, &queue, &p);
    assert!(soft != plain);
    p.projectors[0].surfaces[0].soft_edges.on = false;
    assert!(render(&mut engine, &device, &queue, &p) == plain_second);
}

#[test]
fn the_long_fade_stays_dimmer_than_smooth() {
    let Some((device, queue)) = gpu() else { return };
    let mut p = white_quad(rect(0.25, 0.25, 0.75, 0.75));
    run(&mut p, "soft-edges 1 on");
    run(&mut p, "soft-edges 1 width 100");
    let smooth = row(&frame(&device, &queue, &p), 540, 480, 600);
    run(&mut p, "soft-edges 1 shape long");
    let long = row(&frame(&device, &queue, &p), 540, 480, 600);
    assert!(rises_steadily(&long));
    for d in [20usize, 40, 60] {
        assert!(long[d] + 10 < smooth[d], "{d} px in: long {} vs smooth {}", long[d], smooth[d]);
    }
    assert_eq!(long[110], 255);
}

#[test]
fn only_the_top_and_bottom_fade_when_asked() {
    let Some((device, queue)) = gpu() else { return };
    let mut p = white_quad(rect(0.25, 0.25, 0.75, 0.75));
    run(&mut p, "soft-edges 1 on");
    run(&mut p, "soft-edges 1 edges top-bottom");
    let rgba = frame(&device, &queue, &p);
    assert_eq!(red(&rgba, 482, 540), 255, "the left edge stays sharp");
    assert!(red(&rgba, 960, 272) < 30, "the top edge fades");
    assert!(red(&rgba, 960, 807) < 30, "the bottom edge fades");
}

/// A full-image white surface with a horizontal crosshair guide through the middle.
fn full_white_with_guides(fade: bool) -> (Project, Guides) {
    let mut p = white_quad(rect(0.0, 0.0, 1.0, 1.0));
    if fade {
        run(&mut p, "projector-fade 1 on");
    }
    let pid = p.projectors[0].id;
    let guides = vec![
        Guide::Crosshair { at: Vec2::new(0.5, 0.25) },
        Guide::Path {
            points: rect(0.004, 0.004, 0.996, 0.996).to_vec(),
            closed: true,
            width: 2.0,
            color: [0, 255, 0, 255],
            halo: true,
        },
    ];
    (p, Guides::from([(pid, GuideSet::new(guides))]))
}

#[test]
fn the_projector_edge_fade_darkens_the_border_and_leaves_guides_alone() {
    let Some((device, queue)) = gpu() else { return };
    let mut p = white_quad(rect(0.0, 0.0, 1.0, 1.0));
    let plain = frame(&device, &queue, &p);
    run(&mut p, "projector-fade 1 on");
    run(&mut p, "projector-fade 1 width 60");
    let faded = frame(&device, &queue, &p);
    let across = row(&faded, 540, 0, 80);
    assert!(across[0] < 20, "black at the image border: {}", across[0]);
    assert!(rises_steadily(&across), "{across:?}");
    assert!((60..250).contains(&across[30]), "part way at 30 px: {}", across[30]);
    assert_eq!(across[70], 255, "untouched past the fade");
    assert!(red(&faded, 1919, 540) < 20 && red(&faded, 960, 1079) < 20 && red(&faded, 960, 0) < 20);
    assert_eq!(red(&faded, 960, 540), red(&plain, 960, 540));

    // Guides are drawn after the fade: the same pixels with and without it.
    let shots: Vec<Vec<u8>> = [false, true]
        .into_iter()
        .map(|fade| {
            let (p, guides) = full_white_with_guides(fade);
            let mut engine = Engine::new(&device);
            engine.guides = guides;
            render(&mut engine, &device, &queue, &p)
        })
        .collect();
    let green = |rgba: &[u8], x: u32, y: u32| {
        let i = ((y * W + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    for (x, y) in [(8, 540), (960, 4), (1912, 300)] {
        assert_eq!(green(&shots[0], x, y), green(&shots[1], x, y), "the outline guide at ({x}, {y})");
        assert!(green(&shots[1], x, y)[1] > 200, "still green at ({x}, {y})");
    }
    let cross = H / 4;
    assert_eq!(green(&shots[0], 30, cross), green(&shots[1], 30, cross), "the crosshair through the fade");
}

/// Writes the off / on pictures for the founder to judge.
#[test]
fn soft_edge_renders() {
    if std::env::var("LUMENCAST_SOFT_RENDERS").as_deref() != Ok("1") {
        return;
    }
    let Some((device, queue)) = gpu() else { return };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/renders");
    std::fs::create_dir_all(&dir).unwrap();
    let save = |p: &Project, name: &str| {
        let mut engine = Engine::new(&device);
        engine.render(&device, &queue, p, 4.0, false);
        let out = engine.output(p.projectors[0].id).unwrap();
        snapshot::save_png(&device, &queue, out, &dir.join(name)).unwrap();
        println!("wrote design/renders/{name}");
    };
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    p.projectors[0].surfaces.clear();
    let window = p
        .add_quad(
            pid,
            "Window",
            [Vec2::new(0.08, 0.12), Vec2::new(0.56, 0.08), Vec2::new(0.58, 0.9), Vec2::new(0.06, 0.86)],
        )
        .unwrap();
    run(&mut p, &format!("pattern {window} plasma"));
    run(&mut p, &format!("color {window} 0.05 0.35 0.9"));
    run(&mut p, &format!("color2 {window} 0.95 0.3 0.6"));
    let blob: Vec<Vec2> = (0..48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            let r = 0.17 * (1.0 + 0.18 * (3.0 * a).sin());
            Vec2::new(0.79 + r * a.cos() * 0.5625, 0.5 + r * a.sin())
        })
        .collect();
    let shape = p.add_polygon(pid, "Blob", blob).unwrap();
    run(&mut p, &format!("pattern {shape} plasma"));
    save(&p, "soft_edges_off.png");
    run(&mut p, &format!("soft-edges P{pid} all on"));
    run(&mut p, &format!("soft-edges {window} width 120"));
    save(&p, "soft_edges_on.png");
    // A big drawn cloud on its own, with the long fade.
    let mut cloud = Project::default();
    cloud.projectors[0].surfaces.clear();
    let pts: Vec<Vec2> = (0..72)
        .map(|i| {
            let a = i as f32 / 72.0 * std::f32::consts::TAU;
            let r = 0.36 * (1.0 + 0.1 * (4.0 * a).sin() + 0.04 * (7.0 * a + 1.0).cos());
            Vec2::new(0.5 + r * a.cos() * 0.5625 * 1.5, 0.5 + r * a.sin())
        })
        .collect();
    let id = cloud.add_polygon(pid, "Cloud", pts).unwrap();
    for line in ["pattern {id} plasma", "color {id} 0.1 0.8 0.7", "color2 {id} 0.35 0.1 0.9", "soft-edges {id} on"] {
        run(&mut cloud, &line.replace("{id}", &id.to_string()));
    }
    run(&mut cloud, &format!("soft-edges {id} shape long"));
    run(&mut cloud, &format!("soft-edges {id} width 120"));
    save(&cloud, "soft_edges_drawn_shape.png");
    let mut full = white_quad(rect(0.0, 0.0, 1.0, 1.0));
    run(&mut full, "pattern 1 plasma");
    run(&mut full, "projector-fade 1 on");
    run(&mut full, "projector-fade 1 width 120");
    save(&full, "projector_edge_fade.png");
}
