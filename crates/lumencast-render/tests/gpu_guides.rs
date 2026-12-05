//! GPU tests for the projector guides: the crosshair lands on the exact output pixel of the
//! point, it stays legible over any content (contrast is measured over white, black, mid grey,
//! saturated colours, the test card, stripes, plasma and noise), a fill tints what is under it,
//! guides never reach a blacked-out projector, and renders without guides (the CLI, snapshots)
//! are untouched. `LUMENCAST_UI_SNAPSHOTS=1` writes the legibility PNGs to
//! `design/screenshots/guides/`; `LUMENCAST_SNAPSHOT_DIR` keeps the others.

use glam::Vec2;
use lumencast_core::{Pattern, Project, SourceKind};
use lumencast_render::guides::{
    crosshair_widths, is_tick, pixel_of, to_pixels, unit, Guide, GuideSet, Guides, CROSSHAIR,
};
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

/// WCAG relative luminance of an sRGB pixel.
fn luminance(p: [u8; 4]) -> f32 {
    let ch = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(p[0]) + 0.7152 * ch(p[1]) + 0.0722 * ch(p[2])
}

fn contrast(a: [u8; 4], b: [u8; 4]) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// One projector filled edge to edge by a single surface showing a solid colour (linear RGB).
fn solid_project(color: [f32; 3]) -> Project {
    let mut project = Project::default();
    let s = &mut project.projectors[0].surfaces[0];
    s.source.pattern = Pattern::Solid;
    s.source.color_a = color;
    s.shape = lumencast_core::Shape::Quad {
        corners: [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)],
    };
    project
}

/// Mid grey: 50 % in sRGB (the generators take linear colours).
const GREY_50: [f32; 3] = [0.2158, 0.2158, 0.2158];

fn grey_project() -> Project {
    solid_project([0.5, 0.5, 0.5])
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
    engine.guides = Guides::from([(pid, GuideSet::new(vec![Guide::Crosshair { at: point }]))]);
    engine.render(&device, &queue, &project, 0.0, false);
    assert!(engine.has_guides(pid));
    let out = engine.output(pid).unwrap();
    let size = out.size;
    let rgba = snapshot::read_rgba(&device, &queue, out).unwrap();
    keep(&device, &queue, out, "guides_crosshair.png");

    let expected = to_pixels(point, size);
    let [x, y] = pixel_of(point, size);
    assert!((x as f32 + 0.5 - expected.x).abs() <= 1.0 && (y as f32 + 0.5 - expected.y).abs() <= 1.0);
    // The vertical line runs the full height centred on column x, the horizontal one the full
    // width centred on row y: a 3 px core (Medium, 1080 lines) in a 1 px dark halo.
    let (k, h) = crosshair_widths(unit(size, 1.0));
    assert_eq!((k, h), (1, 1));
    let u = unit(size, 1.0);
    let rows = [0, size[1] / 4, size[1] - 1].map(|r| (r..).find(|r| !is_tick(*r as i64 - y as i64, u)).unwrap());
    for row in rows.map(|r| r.min(size[1] - 1)) {
        if is_tick(row as i64 - y as i64, u) {
            continue;
        }
        for c in x - k..=x + k {
            assert!(white(at(&rgba, size, c, row)), "column {c} at row {row}: {:?}", at(&rgba, size, c, row));
        }
        assert!(dark(at(&rgba, size, x - k - 1, row)) && dark(at(&rgba, size, x + k + 1, row)), "halo at {row}");
        let beyond = at(&rgba, size, x + k + 2, row);
        assert!(!white(beyond) && !dark(beyond), "grey beyond the halo");
    }
    for col in [0, size[0] / 4, size[0] - 1].map(|c| (c..).find(|c| !is_tick(*c as i64 - x as i64, u)).unwrap()) {
        let col = col.min(size[0] - 1);
        if is_tick(col as i64 - x as i64, u) {
            continue;
        }
        assert!(white(at(&rgba, size, col, y)), "row {y} at column {col}");
        assert!(dark(at(&rgba, size, col, y - k - 1)) && dark(at(&rgba, size, col, y + k + 1)), "halo at {col}");
    }
    let row = rows[1];
    let white_cols = (0..size[0]).filter(|c| white(at(&rgba, size, *c, row))).count();
    assert_eq!(white_cols, 2 * k as usize + 1, "exactly the core columns away from the horizontal line");

    // The canvas's own copy has no guides.
    let clean = snapshot::read_rgba(&device, &queue, engine.clean_output(pid).unwrap()).unwrap();
    assert!(!white(at(&clean, size, x, row)), "the clean image has no crosshair");
    // The ruler ticks: black every 16 px along the line, the centre pixel always white.
    let ticks = (0..size[1]).filter(|r| r.abs_diff(y) > 3 && dark(at(&rgba, size, x, *r))).count();
    assert!((ticks as f32 - size[1] as f32 / 4.0).abs() < 12.0, "a 4 px tick every 16 px: {ticks} dark rows");
}

#[test]
fn outlines_rings_and_labels_are_drawn_where_the_points_are() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let project = solid_project([0.0, 0.0, 0.0]);
    let pid = project.projectors[0].id;
    let (a, b) = (Vec2::new(0.25, 0.25), Vec2::new(0.75, 0.25));
    let red = [255, 0, 0, 255];
    let guides = vec![
        Guide::Path { points: vec![a, b], closed: false, width: 2.0, color: [0, 255, 0, 255], halo: true },
        Guide::Ring { at: b, radius: 7.0, width: 2.0, color: red, halo: true },
        Guide::Label { at: a, offset: Vec2::new(10.0, -40.0), text: "TL".into(), color: red },
    ];
    let mut engine = Engine::new(&device);
    engine.guides = Guides::from([(pid, GuideSet::new(guides))]);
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
    let label = to_pixels(a, size) + Vec2::new(10.0, -40.0);
    let reds = (0..60).flat_map(|dx| (0..32).map(move |dy| (dx, dy))).filter(|(dx, dy)| {
        let p = at(&rgba, size, label.x as u32 + dx, label.y as u32 + dy);
        p[0] > 200 && p[1] < 60
    });
    assert!(reds.count() >= 60, "the label's glyphs are drawn, 21 px tall");
}

/// What the crosshair looks like over one background, measured on its vertical line: the core
/// against the halo beside it, and the whole stroke against the background (the better of core
/// and halo against what lies beyond), the worst row of each.
struct Measure {
    name: &'static str,
    background: f32,
    core_to_halo: f32,
    stroke_to_background: f32,
    halo: f32,
    label: f32,
}

fn measure(name: &'static str, rgba: &[u8], size: [u32; 2], point: Vec2, label_at: Vec2) -> Measure {
    let [x, y] = pixel_of(point, size);
    let (k, h) = crosshair_widths(unit(size, 1.0));
    let u = unit(size, 1.0);
    // Rows on the white part of the ruler, away from the horizontal line and the ring.
    let rows = (40..size[1] - 40).step_by(7).filter(|r| r.abs_diff(y) > 60 && !is_tick(*r as i64 - y as i64, u));
    let mut m = Measure {
        name,
        background: 0.0,
        core_to_halo: f32::MAX,
        stroke_to_background: f32::MAX,
        halo: 0.0,
        label: 0.0,
    };
    let mut n = 0.0;
    for row in rows {
        let core = at(rgba, size, x, row);
        let (left, right) = (at(rgba, size, x - k - 1, row), at(rgba, size, x + k + 1, row));
        let bg = at(rgba, size, x + k + h + 4, row);
        m.core_to_halo = m.core_to_halo.min(contrast(core, left)).min(contrast(core, right));
        m.stroke_to_background = m.stroke_to_background.min(contrast(core, bg).max(contrast(left, bg)));
        m.halo = m.halo.max(luminance(left)).max(luminance(right));
        m.background += luminance(bg);
        n += 1.0;
    }
    m.background /= n;
    // The label: its brightest text pixel against the pill around it.
    let lo = to_pixels(label_at, size);
    let (mut pill, mut text) = (1.0_f32, 0.0_f32);
    let mut best = [[0; 4]; 2];
    for dy in 0..30 {
        for dx in 0..150 {
            let p = at(rgba, size, lo.x as u32 + dx, lo.y as u32 + dy);
            if luminance(p) > text {
                (text, best[0]) = (luminance(p), p);
            }
            if luminance(p) < pill {
                (pill, best[1]) = (luminance(p), p);
            }
        }
    }
    m.label = contrast(best[0], best[1]);
    m
}

#[test]
fn guides_stay_legible_on_any_background() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let noise = std::env::temp_dir().join(format!("lumencast-guides-noise-{}.png", std::process::id()));
    let mut seed = 0x2545_f491_u32;
    let img = image::RgbaImage::from_fn(480, 270, |_, _| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        image::Rgba([seed as u8, (seed >> 8) as u8, (seed >> 16) as u8, 255])
    });
    img.save(&noise).unwrap();
    let pattern = |p: Pattern| {
        let mut project = solid_project([1.0, 1.0, 1.0]);
        project.projectors[0].surfaces[0].source.pattern = p;
        project
    };
    let mut photo = solid_project([0.0; 3]);
    photo.projectors[0].surfaces[0].source.kind = SourceKind::Image { path: noise.display().to_string() };
    let backgrounds: Vec<(&str, Project)> = vec![
        ("white", solid_project([1.0, 1.0, 1.0])),
        ("black", solid_project([0.0, 0.0, 0.0])),
        ("grey50", solid_project(GREY_50)),
        ("red", solid_project([1.0, 0.0, 0.0])),
        ("blue", solid_project([0.0, 0.0, 1.0])),
        ("yellow", solid_project([1.0, 1.0, 0.0])),
        ("testcard", pattern(Pattern::TestCard)),
        ("stripes", pattern(Pattern::Stripes)),
        ("plasma", pattern(Pattern::Plasma)),
        ("noise", photo),
    ];
    let point = Vec2::new(0.4137, 0.3712);
    // The X/Y readout as the editor draws it: beside the crosshair (below right, clear of the
    // 14 px ring), giving the crosshair's own output pixel. Reference pixels are output pixels
    // at 1080 lines.
    let readout_offset = Vec2::splat(22.0);
    let label_at = point + readout_offset / Vec2::new(1920.0, 1080.0);
    let readout = {
        let px = (point * Vec2::new(1920.0, 1080.0)).round();
        format!("X {}  Y {}", px.x, px.y)
    };
    let corners = vec![Vec2::new(0.2, 0.15), Vec2::new(0.8, 0.18), Vec2::new(0.78, 0.7), Vec2::new(0.22, 0.66)];
    let guides = vec![
        Guide::Path { points: corners.clone(), closed: true, width: 2.0, color: [60, 214, 245, 255], halo: true },
        Guide::Ring { at: corners[0], radius: 9.0, width: 2.0, color: [255, 59, 48, 255], halo: true },
        Guide::Label { at: corners[0], offset: Vec2::new(14.0, -44.0), text: "TL".into(), color: [255, 59, 48, 255] },
        Guide::Crosshair { at: point },
        Guide::Ring { at: point, radius: 14.0, width: 2.0, color: CROSSHAIR, halo: true },
        Guide::Label { at: point, offset: readout_offset, text: readout.clone(), color: CROSSHAIR },
    ];
    let shots = std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() == Ok("1");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots/guides");
    println!(
        "{:<10} {:>6} {:>11} {:>15} {:>6} {:>7}",
        "background", "lum", "core:halo", "stroke:backgr.", "halo", "label"
    );
    for (name, project) in backgrounds {
        let pid = project.projectors[0].id;
        assert_eq!(project.projectors[0].width, 1920, "the readout offset assumes a 1080p output");
        let mut engine = Engine::new(&device);
        engine.set_blocking_loads(true);
        engine.guides = Guides::from([(pid, GuideSet::new(guides.clone()))]);
        engine.render(&device, &queue, &project, 1.25, false);
        let out = engine.output(pid).unwrap();
        let rgba = snapshot::read_rgba(&device, &queue, out).unwrap();
        if shots {
            std::fs::create_dir_all(&dir).unwrap();
            snapshot::save_png(&device, &queue, out, &dir.join(format!("guides_{name}.png"))).unwrap();
        }
        let m = measure(name, &rgba, out.size, point, label_at);
        println!(
            "{:<10} {:>6.3} {:>10.1}:1 {:>14.1}:1 {:>6.3} {:>5.1}:1",
            m.name, m.background, m.core_to_halo, m.stroke_to_background, m.halo, m.label
        );
        assert!(m.core_to_halo >= 3.0, "{name}: the core has too little contrast with its halo");
        assert!(m.stroke_to_background >= 3.0, "{name}: the line does not stand out from the background");
        assert!(m.halo < 0.02, "{name}: there is no dark halo beside the core ({})", m.halo);
        assert!(m.label >= 3.0, "{name}: the label text does not stand out from its pill");
    }
    std::fs::remove_file(noise).ok();
}

#[test]
fn a_fill_tints_the_content_under_it() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let project = solid_project(GREY_50);
    let pid = project.projectors[0].id;
    // An L-shaped (concave) outline, tinted 18 % cyan.
    let l = [(0.1, 0.1), (0.6, 0.1), (0.6, 0.4), (0.35, 0.4), (0.35, 0.8), (0.1, 0.8)];
    let points: Vec<Vec2> = l.iter().map(|(x, y)| Vec2::new(*x, *y)).collect();
    let tint = [60, 214, 245, 46];
    let mut engine = Engine::new(&device);
    engine.guides = Guides::from([(pid, GuideSet::new(vec![Guide::Fill { points, color: tint }]))]);
    engine.render(&device, &queue, &project, 0.0, false);
    let out = engine.output(pid).unwrap();
    let size = out.size;
    let rgba = snapshot::read_rgba(&device, &queue, out).unwrap();
    keep(&device, &queue, out, "guides_fill.png");
    let px = |x: f32, y: f32| {
        let p = to_pixels(Vec2::new(x, y), size);
        at(&rgba, size, p.x as u32, p.y as u32)
    };
    let (inside, notch, outside) = (px(0.2, 0.6), px(0.5, 0.6), px(0.8, 0.2));
    assert_eq!(notch, outside, "the notch of the L is not tinted");
    assert!((i32::from(outside[0]) - 128).abs() <= 2, "the content is mid grey: {outside:?}");
    // 18 % of cyan over grey, blended in linear light: blue up, red down, still mostly grey.
    assert!(inside[2] > outside[2] + 15 && inside[0] < outside[0], "tinted: {inside:?} vs {outside:?}");
    assert!(inside[0] > 90, "but the content still shows through: {inside:?}");
}

#[test]
fn guides_never_reach_a_blacked_out_projector_or_an_unguided_render() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let mut project = grey_project();
    let pid = project.projectors[0].id;
    let set = GuideSet::new(vec![Guide::Crosshair { at: Vec2::splat(0.5) }]);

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
