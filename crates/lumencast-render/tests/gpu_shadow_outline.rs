//! Shadow outline on the GPU: people walking through a projector's light, as the people mask
//! processing and the outline's moving parts see them, must get an outline that sits just
//! outside the mask's Grow margin, never inside it, nowhere far from it, nothing under
//! Blackout. Skips without a GPU.
//!
//! `LUMENCAST_PEOPLE_RENDERS=1` writes `design/renders/shadow_outline_<style>.png`;
//! `cargo test -p lumencast-render --test gpu_shadow_outline -- --ignored --nocapture` measures
//! what it costs per frame.

use std::sync::Arc;
use std::time::Instant;

use glam::{DMat3, DVec2, Vec2};
use lumencast_core::people::Mask;
use lumencast_core::people_mask::cells_per_projector_px;
use lumencast_core::people_mask_fx::{field_cells, MaskFrame, MaskParams, MaskProcessor, FIELD_RANGE_CELLS};
use lumencast_core::shadow_outline::{OutlineColor, OutlineStyle, ShadowOutline};
use lumencast_core::shadow_outline_fx::{OutlineParams, OutlineProcessor};
use lumencast_core::{Homography, Pattern, Project};
use lumencast_render::people_mask::PeopleMaskInput;
use lumencast_render::shadow_outline::ShadowOutlineInput;
use lumencast_render::{snapshot, Engine};

const GRID: (u32, u32) = (320, 180);
const GROW_PX: f32 = 40.0;
const FEATHER_PX: f32 = 20.0;

/// A projector image of one colour (or a dimmed plasma for the renders).
fn project(pattern: Pattern, rgb: [f32; 3], opacity: f32) -> Project {
    let mut p = Project::default();
    let s = &mut p.projectors[0].surfaces[0];
    s.source.pattern = pattern;
    s.source.color_a = rgb;
    s.opacity = opacity;
    s.shape = lumencast_core::Shape::Quad {
        corners: [Vec2::new(-0.1, -0.1), Vec2::new(1.1, -0.1), Vec2::new(1.1, 1.1), Vec2::new(-0.1, 1.1)],
    };
    p
}

/// Camera picture → projector image: the camera beside the lens, a little rotated.
fn cam_to_proj() -> Homography {
    let cam = [DVec2::new(0.06, 0.05), DVec2::new(0.94, 0.07), DVec2::new(0.93, 0.95), DVec2::new(0.07, 0.92)];
    let proj = [DVec2::new(0.0, 0.0), DVec2::new(1.0, 0.0), DVec2::new(1.0, 1.0), DVec2::new(0.0, 1.0)];
    Homography::from_points(&cam, &proj).unwrap()
}

fn to_camera() -> DMat3 {
    cam_to_proj().inverse().unwrap().0
}

fn capsule(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// A person centred `cx` grid cells across, feet on row 152, about 100 cells tall, mid-stride
/// at `phase` (radians).
fn person(p: Vec2, cx: f32, phase: f32) -> bool {
    let swing = phase.sin() * 9.0;
    let at = |x: f32, y: f32| Vec2::new(cx + x, y - 8.0);
    let head = (p - at(0.0, 68.0)).length() < 8.0;
    let neck = capsule(p, at(0.0, 72.0), at(0.0, 82.0)) < 3.5;
    let torso = ((p - at(0.0, 98.0)) / Vec2::new(11.0, 20.0)).length() < 1.0;
    let legs = capsule(p, at(-4.5, 114.0), at(-5.0 + swing, 160.0)) < 4.8
        || capsule(p, at(4.5, 114.0), at(5.0 - swing, 160.0)) < 4.8;
    let arms = capsule(p, at(-10.0, 84.0), at(-14.0 - swing * 0.7, 120.0)) < 3.4
        || capsule(p, at(10.0, 84.0), at(14.0 + swing * 0.7, 120.0)) < 3.4;
    head || neck || torso || legs || arms
}

/// People at `xs` (grid cells) as the segmentation would see them (counter `c`).
fn crowd(xs: &[f32], phase: f32, c: u64) -> Mask {
    let (w, h) = GRID;
    let alpha = (0..w * h)
        .map(|i| {
            let p = Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            if xs.iter().enumerate().any(|(k, x)| person(p, *x, phase + k as f32 * 1.7)) {
                255
            } else {
                0
            }
        })
        .collect();
    Mask { width: w, height: h, alpha: Arc::new(alpha), counter: c }
}

/// Grid cells per projector pixel (at 1080 lines) for the test's mapping.
fn cells_per_px(size: [u32; 2]) -> f32 {
    cells_per_projector_px(&to_camera(), (size[0], size[1]), GRID) * size[1] as f32 / 1080.0
}

struct Scene {
    frame: MaskFrame,
    outline: ShadowOutlineInput,
    mask: PeopleMaskInput,
}

/// Two people walking for `frames` frames at 30 fps (`walk`: cells per frame), through the
/// people mask processing and the outline's moving parts.
fn scene(settings: ShadowOutline, frames: u32, walk: f32, size: [u32; 2]) -> Scene {
    let k = cells_per_px(size);
    let params = MaskParams { grow_cells: GROW_PX * k, feather_cells: FEATHER_PX * k };
    let mut mp = MaskProcessor::new();
    let mut op = OutlineProcessor::new();
    let op_params = OutlineParams {
        edge_cells: params.grow_cells,
        cells_per_px: k,
        thickness: settings.thickness,
        speed: settings.speed,
        sparks: settings.style == OutlineStyle::Sparks,
        echo: settings.style == OutlineStyle::Echo,
    };
    let mut now = 0.0;
    for i in 0..frames {
        now = f64::from(i) / 30.0;
        let x = i as f32 * walk;
        let m = crowd(&[75.0 + x, 235.0 + x * 0.3], 0.4 + i as f32 * walk * 0.25, u64::from(i) + 1);
        mp.update(now, Some(&m), params);
        op.update(now, mp.frame(), op_params);
    }
    let frame = mp.frame().clone();
    let proj_to_cam = cam_to_proj().inverse().unwrap().oriented_at(DVec2::splat(0.5));
    let proj_from_cam = cam_to_proj().oriented_at(DVec2::splat(0.5));
    let outline = ShadowOutlineInput {
        settings,
        field: frame.field.clone(),
        range_cells: FIELD_RANGE_CELLS,
        cam_from_proj: proj_to_cam.to_gpu(),
        proj_from_cam: proj_from_cam.to_gpu(),
        envelope: frame.envelope,
        edge_cells: params.grow_cells,
        cells_per_px: k,
        sparks: op.sparks(),
        echoes: op.echoes(now),
    };
    let mask =
        PeopleMaskInput { mask: frame.mask.clone(), cam_from_proj: proj_to_cam.to_gpu(), strength: frame.envelope };
    Scene { frame, outline, mask }
}

fn style(style: OutlineStyle) -> ShadowOutline {
    ShadowOutline { enabled: true, style, ..ShadowOutline::new(1) }
}

fn render(project: &Project, s: &Scene, with_mask: bool, time: f32) -> Option<(Vec<u8>, [u32; 2])> {
    render_with(project, Some(s), with_mask, time)
}

fn render_with(project: &Project, s: Option<&Scene>, with_mask: bool, time: f32) -> Option<(Vec<u8>, [u32; 2])> {
    let (_i, _a, device, queue) = snapshot::headless_device().ok()?;
    let mut engine = Engine::new(&device);
    engine.set_blocking_loads(true);
    let pid = project.projectors[0].id;
    let Some(s) = s else { return None };
    if s.outline.settings.enabled {
        engine.shadow_outlines.insert(pid, s.outline.clone());
    }
    if with_mask {
        engine.people_masks.insert(pid, s.mask.clone());
    }
    engine.render(&device, &queue, project, time, false);
    let out = engine.output(pid)?;
    Some((snapshot::read_rgba(&device, &queue, out).ok()?, out.size))
}

fn luma(rgba: &[u8], size: [u32; 2], x: u32, y: u32) -> u32 {
    let i = ((y * size[0] + x) * 4) as usize;
    u32::from(rgba[i]) + u32::from(rgba[i + 1]) + u32::from(rgba[i + 2])
}

/// How far projector pixel (x, y) is outside the Grow margin, in projector pixels at 1080
/// lines, from the CPU's own field (`None` off the camera picture).
fn outside_px(s: &Scene, size: [u32; 2], x: u32, y: u32) -> Option<f32> {
    let uv = DVec2::new((x as f64 + 0.5) / size[0] as f64, (y as f64 + 0.5) / size[1] as f64);
    let c = Homography(to_camera()).apply(uv)?.as_vec2();
    if !(0.0..1.0).contains(&c.x) || !(0.0..1.0).contains(&c.y) {
        return None;
    }
    let f = &s.frame.field;
    // Bilinear, as the GPU samples it.
    let (fx, fy) = (c.x * f.width as f32 - 0.5, c.y * f.height as f32 - 0.5);
    let (x0, y0) = (fx.floor().max(0.0) as u32, fy.floor().max(0.0) as u32);
    let (x1, y1) = ((x0 + 1).min(f.width - 1), (y0 + 1).min(f.height - 1));
    let (tx, ty) = ((fx - x0 as f32).clamp(0.0, 1.0), (fy - y0 as f32).clamp(0.0, 1.0));
    let v = |x: u32, y: u32| field_cells(f.alpha[(y * f.width + x) as usize]);
    let top = v(x0, y0) * (1.0 - tx) + v(x1, y0) * tx;
    let bottom = v(x0, y1) * (1.0 - tx) + v(x1, y1) * tx;
    let cells = top * (1.0 - ty) + bottom * ty;
    Some((cells - s.outline.edge_cells) / s.outline.cells_per_px)
}

/// The lit pixels (every 2nd row and column) and how far outside the margin each is.
fn lit(rgba: &[u8], size: [u32; 2], s: &Scene, above: u32) -> Vec<f32> {
    let mut out = Vec::new();
    for y in (0..size[1]).step_by(2) {
        for x in (0..size[0]).step_by(2) {
            if luma(rgba, size, x, y) > above {
                out.push(outside_px(s, size, x, y).unwrap_or(f32::MAX));
            }
        }
    }
    out
}

#[test]
fn the_outline_hugs_the_edge_outside_the_margin() {
    let black = project(Pattern::Solid, [0.0; 3], 1.0);
    let size = [black.projectors[0].width, black.projectors[0].height];
    // (style, how far out clearly visible light may reach, px at 1080 lines with the default
    // 8 px thickness; sparks stay where they were thrown and Echo trails behind people, so
    // both reach as far as people walked)
    for (st, reach) in [
        (OutlineStyle::Neon, 70.0),
        (OutlineStyle::Glow, 150.0),
        (OutlineStyle::Contours, 4.0 * 48.0 + 60.0),
        (OutlineStyle::Sparks, 600.0),
        (OutlineStyle::Echo, f32::MAX),
    ] {
        let s = scene(style(st), 45, 1.5, size);
        let Some((rgba, size)) = render(&black, &s, false, 1.0) else {
            eprintln!("no GPU available; skipping");
            return;
        };
        let px = lit(&rgba, size, &s, 150);
        assert!(px.len() > 400, "{st:?}: an outline is drawn ({} lit samples)", px.len());
        let inside = px.iter().filter(|o| **o < -2.0).count();
        assert_eq!(inside, 0, "{st:?}: nothing inside the Grow margin");
        let far = px.iter().filter(|o| **o > reach).count();
        assert!(far * 1000 <= px.len(), "{st:?}: {far} of {} lit samples further than {reach} px", px.len());
        if st == OutlineStyle::Neon {
            let bright = lit(&rgba, size, &s, 450);
            let on_edge = bright.iter().filter(|o| (-2.0..=8.0 + 6.0).contains(*o)).count();
            assert!(
                on_edge * 10 >= bright.len() * 9,
                "neon: the bright line is on the edge: {on_edge} of {}",
                bright.len()
            );
        }
    }
}

#[test]
fn with_the_mask_on_people_stay_dark_and_blackout_wins() {
    let white = project(Pattern::Solid, [1.0; 3], 1.0);
    let size = [white.projectors[0].width, white.projectors[0].height];
    for st in OutlineStyle::ALL {
        let s = scene(style(st), 45, 1.5, size);
        let Some((rgba, size)) = render(&white, &s, true, 1.0) else {
            eprintln!("no GPU available; skipping");
            return;
        };
        let mut alone = scene(style(st), 45, 1.5, size);
        alone.outline.settings.enabled = false;
        let (mask_only, _) = render(&white, &alone, true, 1.0).unwrap();
        let mut checked = 0;
        for y in (0..size[1]).step_by(3) {
            for x in (0..size[0]).step_by(3) {
                let Some(o) = outside_px(&s, size, x, y) else { continue };
                if o < -2.0 {
                    let added = luma(&rgba, size, x, y).saturating_sub(luma(&mask_only, size, x, y));
                    assert!(added < 9, "{st:?}: the outline lights ({x}, {y}), {o:.1} px inside the margin: +{added}");
                }
                if o < -36.0 {
                    assert!(luma(&rgba, size, x, y) < 9, "{st:?}: ({x}, {y}) on a body is lit");
                    checked += 1;
                }
            }
        }
        assert!(checked > 1000, "{st:?}: the people cover part of the image ({checked})");
    }
    // Fill washes the shadow with colour (the one setting that lights people).
    let filled = scene(ShadowOutline { fill: true, ..style(OutlineStyle::Glow) }, 30, 1.5, size);
    let (rgba, size) = render(&white, &filled, true, 1.0).unwrap();
    let body = (0..size[1])
        .step_by(4)
        .flat_map(|y| (0..size[0]).step_by(4).map(move |x| (x, y)))
        .find(|(x, y)| outside_px(&filled, size, *x, *y).is_some_and(|o| o < -20.0))
        .unwrap();
    assert!(luma(&rgba, size, body.0, body.1) > 40, "fill colours the shadow");
    // Blackout stays black; a faded-out envelope draws nothing.
    let mut dark = white.clone();
    dark.projectors[0].blackout = true;
    let s = scene(style(OutlineStyle::Neon), 30, 1.5, size);
    let (black, _) = render(&dark, &s, true, 1.0).unwrap();
    assert!(black.chunks(4).all(|p| p[..3] == [0, 0, 0]), "blackout overrides the outline");
    let mut faded = scene(style(OutlineStyle::Neon), 30, 1.5, size);
    faded.outline.envelope = 0.0;
    let (none, _) = render(&project(Pattern::Solid, [0.0; 3], 1.0), &faded, false, 1.0).unwrap();
    assert!(none.chunks(4).all(|p| p[..3] == [0, 0, 0]), "nothing at envelope 0");
}

#[test]
fn colour_from_the_picture_follows_the_content() {
    let red = project(Pattern::Solid, [0.25, 0.0, 0.0], 1.0);
    let size = [red.projectors[0].width, red.projectors[0].height];
    let s = scene(ShadowOutline { color: OutlineColor::Content, ..style(OutlineStyle::Glow) }, 30, 0.0, size);
    let Some((rgba, size)) = render(&red, &s, true, 1.0) else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let (mut line, mut bright) = (0, 0);
    for y in (0..size[1]).step_by(2) {
        for x in (0..size[0]).step_by(2) {
            if outside_px(&s, size, x, y).is_some_and(|o| (4.0..12.0).contains(&o)) {
                let i = ((y * size[0] + x) * 4) as usize;
                let (r, g) = (u32::from(rgba[i]), u32::from(rgba[i + 1]));
                assert!(r >= 3 * g, "a red picture gives a red outline: {:?}", &rgba[i..i + 3]);
                line += 1;
                bright += usize::from(r > 100);
            }
        }
    }
    assert!(bright * 3 >= line * 2, "the red outline is bright: {bright} of {line}");
    assert!(line > 100, "{line}");
}

#[test]
fn renders_every_style() {
    if std::env::var("LUMENCAST_PEOPLE_RENDERS").as_deref() != Ok("1") {
        return;
    }
    let show = project(Pattern::Plasma, [0.2, 0.3, 0.9], 0.35);
    let size = [show.projectors[0].width, show.projectors[0].height];
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/renders");
    std::fs::create_dir_all(&dir).unwrap();
    for st in OutlineStyle::ALL {
        let mut settings = style(st);
        if st == OutlineStyle::Neon {
            settings.color = OutlineColor::Fixed;
            settings.rgb = [0.05, 0.85, 1.0];
        }
        let s = scene(settings, 40, 1.2, size);
        let Some((rgba, size)) = render(&show, &s, true, 2.5) else {
            eprintln!("no GPU available; skipping");
            return;
        };
        let name = format!("shadow_outline_{}.png", st.word());
        snapshot::write_png(&dir.join(&name), size, &rgba).unwrap();
        println!("wrote {name}");
    }
}

#[test]
#[ignore = "measures the cost; run with --ignored --nocapture"]
fn cost_per_frame() {
    let show = project(Pattern::Plasma, [0.2, 0.3, 0.9], 0.45);
    let size = [show.projectors[0].width, show.projectors[0].height];
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else { return };
    let time = |outline: Option<&Scene>, mask: bool| {
        let mut engine = Engine::new(&device);
        if let Some(s) = outline {
            engine.shadow_outlines.insert(1, s.outline.clone());
            if mask {
                engine.people_masks.insert(1, s.mask.clone());
            }
        }
        let n = 120;
        for _ in 0..10 {
            engine.render(&device, &queue, &show, 0.0, false);
        }
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let t = Instant::now();
        for i in 0..n {
            engine.render(&device, &queue, &show, i as f32 / 60.0, false);
        }
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        t.elapsed().as_secs_f64() * 1000.0 / f64::from(n)
    };
    let base = time(None, false);
    println!("{}x{} plasma alone: {base:.3} ms/frame", size[0], size[1]);
    let masked = scene(style(OutlineStyle::Glow), 40, 2.0, size);
    println!("people mask only: +{:.3} ms", time(Some(&masked), true) - base - (time(Some(&masked), false) - base));
    for st in OutlineStyle::ALL {
        let mut settings = style(st);
        if st == OutlineStyle::Glow {
            settings.color = OutlineColor::Content;
        }
        let s = scene(settings, 40, 2.0, size);
        println!(
            "{st:?}{}: +{:.3} ms GPU",
            if st == OutlineStyle::Glow { " (from picture)" } else { "" },
            time(Some(&s), false) - base
        );
    }
    // CPU: the outline's moving parts per frame (sparks: the busiest), on top of the mask's own.
    let k = cells_per_px(size);
    let params = MaskParams { grow_cells: GROW_PX * k, feather_cells: FEATHER_PX * k };
    let mut mp = MaskProcessor::new();
    let mut op = OutlineProcessor::new();
    let op_params = OutlineParams {
        edge_cells: params.grow_cells,
        cells_per_px: k,
        thickness: 8.0,
        speed: 1.0,
        sparks: true,
        echo: true,
    };
    let (mut mask_ms, mut outline_ms) = (0.0, 0.0);
    for i in 0..120u32 {
        let m = crowd(&[95.0 + i as f32 * 2.0, 215.0], i as f32 * 0.36, u64::from(i) + 1);
        let t = Instant::now();
        mp.update(f64::from(i) / 30.0, Some(&m), params);
        mask_ms += t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        op.update(f64::from(i) / 30.0, mp.frame(), op_params);
        let _ = (op.sparks(), op.echoes(f64::from(i) / 30.0));
        outline_ms += t.elapsed().as_secs_f64() * 1000.0;
    }
    println!(
        "CPU per new mask: people mask {:.3} ms, outline sparks + echo {:.3} ms",
        mask_ms / 120.0,
        outline_ms / 120.0
    );
}
