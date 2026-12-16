//! The people effects on the GPU, fed with synthetic people (the simulation's mannequins seen by
//! a virtual camera): every Silhouette style, Follow spot, Footsteps and Drawable wall render
//! deterministic, non-black pictures that follow the people. With `LUMENCAST_PEOPLE_RENDERS=1`
//! the pictures are written to `design/renders/` for a look.

use glam::Vec2;
use lumencast_core::people::{CameraPeople, Keypoint, PeopleFrame, Person2D, KEYPOINTS, LEFT_WRIST, RIGHT_WRIST};
use lumencast_core::people_setup::{SimMotion, VirtualCamera};
use lumencast_core::people_sim::{virtual_view, Crowd};
use lumencast_core::{Command, Project, Shape};
use lumencast_render::{snapshot, wgpu, Engine};

const FULL: [Vec2; 4] = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
const FPS: f32 = 30.0;

fn project(lines: &[&str]) -> Project {
    let mut p = Project::default();
    p.projectors[0].width = 960;
    p.projectors[0].height = 540;
    p.projectors[0].surfaces[0].shape = Shape::Quad { corners: FULL };
    for line in lines {
        Command::parse(line).and_then(|c| c.apply(&mut p)).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    p
}

/// What the default virtual camera sees of `n` people doing `motion` at time `t`.
fn crowd_frame(motion: SimMotion, n: u32, t: f32, counter: u64) -> PeopleFrame {
    let crowd = Crowd { people: n, motion, width: 4.0 };
    let mut view = virtual_view(&VirtualCamera::default(), &crowd.at(t), counter);
    view.key = None;
    PeopleFrame { time: f64::from(t), cameras: vec![view], ..Default::default() }
}

struct Run {
    rgba: Vec<u8>,
    size: [u32; 2],
}

/// Renders `seconds` of `p` with people from `people(t, frame)` and returns the last picture.
fn run(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    p: &Project,
    seconds: f32,
    people: impl Fn(f32, u64) -> PeopleFrame,
) -> Run {
    let mut engine = Engine::new(device);
    engine.set_blocking_loads(true);
    let frames = (seconds * FPS) as u64;
    for i in 0..=frames {
        let t = i as f32 / FPS;
        engine.live.people = people(t, i + 1);
        engine.render(device, queue, p, t, false);
    }
    let out = engine.output(p.projectors[0].id).unwrap();
    Run { rgba: snapshot::read_rgba(device, queue, out).unwrap(), size: out.size }
}

fn lit_fraction(rgba: &[u8]) -> f32 {
    rgba.chunks(4).filter(|p| p[0].max(p[1]).max(p[2]) > 24).count() as f32 / (rgba.len() / 4) as f32
}

fn colourfulness(rgba: &[u8]) -> f32 {
    let lit: Vec<&[u8]> = rgba.chunks(4).filter(|p| p[0].max(p[1]).max(p[2]) > 40).collect();
    lit.iter().map(|p| f32::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]))).sum::<f32>()
        / lit.len().max(1) as f32
}

fn save(run: &Run, name: &str) {
    if std::env::var("LUMENCAST_PEOPLE_RENDERS").as_deref() != Ok("1") {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/renders");
    std::fs::create_dir_all(&dir).unwrap();
    let img = image::RgbaImage::from_raw(run.size[0], run.size[1], run.rgba.clone()).unwrap();
    img.save(dir.join(name)).unwrap();
    println!("wrote design/renders/{name}");
}

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    match snapshot::headless_device() {
        Ok((_i, _a, d, q)) => Some((d, q)),
        Err(_) => {
            eprintln!("no GPU available; skipping");
            None
        }
    }
}

#[test]
fn every_silhouette_style_lights_up_the_people_and_nothing_else() {
    let Some((device, queue)) = device() else { return };
    let styles = [
        ("liquid", vec![]),
        ("echoes", vec!["silhouette 1 palette rainbow"]),
        ("neon", vec!["silhouette 1 lines 3"]),
        ("ripples", vec!["silhouette 1 palette ocean"]),
        ("reveal", vec!["pattern 1 plasma", "source 1 silhouette reveal", "silhouette 1 echo on"]),
        ("particles", vec!["silhouette 1 palette lava", "silhouette 1 outline on"]),
    ];
    for (style, extra) in styles {
        let mut lines = vec![format!("source 1 silhouette {style}")];
        lines.extend(extra.iter().map(|s| s.to_string()));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let p = project(&refs);
        let people = |t: f32, i: u64| crowd_frame(SimMotion::Walk, 2, t, i);
        let a = run(&device, &queue, &p, 2.0, people);
        save(&a, &format!("silhouette_{style}.png"));
        let lit = lit_fraction(&a.rgba);
        assert!(lit > 0.01, "{style}: something lights up ({lit})");
        if style != "ripples" {
            assert!(lit < 0.6, "{style}: the room stays dark around the people ({lit})");
        }
        assert!(colourfulness(&a.rgba) > 30.0, "{style}: colour, not grey ({})", colourfulness(&a.rgba));
        let b = run(&device, &queue, &p, 2.0, people);
        assert_eq!(a.rgba, b.rgba, "{style}: the same people give the same picture");
        let nobody = run(&device, &queue, &p, 0.5, |t, _| PeopleFrame { time: f64::from(t), ..Default::default() });
        assert!(lit_fraction(&nobody.rgba) < 0.01, "{style}: nobody, no light");
    }
}

#[test]
fn follow_spots_and_footsteps_follow_the_walkers() {
    let Some((device, queue)) = device() else { return };
    let p = project(&["source 1 follow-spot", "fx 1 size 0.6"]);
    let spots = run(&device, &queue, &p, 0.5, |t, i| crowd_frame(SimMotion::Stand, 3, t, i));
    save(&spots, "follow_spot.png");
    let lit = lit_fraction(&spots.rgba);
    assert!((0.02..0.6).contains(&lit), "three soft spots: {lit}");

    let p = project(&[
        "source 1 footsteps",
        "fx 1 spacing 0.45",
        "fx 1 size 0.3",
        "color 1 1 0.4 0.1",
        "color2 1 1 0.2 0.8",
    ]);
    let steps = run(&device, &queue, &p, 3.0, |t, i| crowd_frame(SimMotion::Walk, 2, t, i));
    save(&steps, "footsteps.png");
    assert!(lit_fraction(&steps.rgba) > 0.003, "prints were left: {}", lit_fraction(&steps.rgba));
    let still = run(&device, &queue, &p, 3.0, |t, i| crowd_frame(SimMotion::Stand, 2, t, i));
    assert!(lit_fraction(&still.rgba) < lit_fraction(&steps.rgba) * 0.5, "standing still leaves (almost) no prints");
}

/// One person whose right wrist holds still at `hold` for half a second, then draws a circle.
fn painter(t: f32, _counter: u64) -> PeopleFrame {
    let mut k = [Keypoint::default(); KEYPOINTS];
    let hold = Vec2::new(0.35, 0.4);
    let at = if t < 0.5 { hold } else { hold + Vec2::new((t - 0.5).cos() - 1.0, (t - 0.5).sin()) * 0.15 };
    k[RIGHT_WRIST] = Keypoint::new(at.x, at.y, 0.9);
    k[LEFT_WRIST] = Keypoint::new(0.9, 0.9, 0.0);
    let person = Person2D {
        id: 1,
        centroid: Vec2::new(0.5, 0.5),
        feet: Vec2::new(0.5, 0.95),
        bbox: [Vec2::new(0.4, 0.1), Vec2::new(0.6, 0.95)],
        keypoints: Some(k),
        confidence: 0.9,
        ..Default::default()
    };
    let cam = CameraPeople { aspect: 16.0 / 9.0, people: vec![person], mask: None, ..Default::default() };
    PeopleFrame { time: f64::from(t), cameras: vec![cam], ..Default::default() }
}

fn max_ch(px: &[u8]) -> u8 {
    px[0].max(px[1]).max(px[2])
}

/// Where the picture is brightest (the middle of a held dab).
fn brightest(run: &Run) -> (i32, i32) {
    let (w, h) = (run.size[0], run.size[1]);
    let mut best = (0i32, 0i32, 0u8);
    for y in 0..h {
        for x in 0..w {
            let v = max_ch(&run.rgba[((y * w + x) * 4) as usize..][..3]);
            if v > best.2 {
                best = (x as i32, y as i32, v);
            }
        }
    }
    (best.0, best.1)
}

/// Mean brightness of the pixels whose distance from `(cx, cy)` is in `r0..=r1`.
fn ring_mean(run: &Run, cx: i32, cy: i32, r0: f32, r1: f32) -> f32 {
    let (w, h) = (run.size[0] as i32, run.size[1] as i32);
    let (mut s, mut n) = (0.0f32, 0u32);
    for y in (cy - r1 as i32)..=(cy + r1 as i32) {
        for x in (cx - r1 as i32)..=(cx + r1 as i32) {
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let d = (((x - cx).pow(2) + (y - cy).pow(2)) as f32).sqrt();
            if d >= r0 && d <= r1 {
                s += f32::from(max_ch(&run.rgba[((y * w + x) * 4) as usize..][..3]));
                n += 1;
            }
        }
    }
    s / n.max(1) as f32
}

/// Total ink laid down (sum of the brightest channel over every pixel).
fn ink(rgba: &[u8]) -> f64 {
    rgba.chunks(4).map(|p| f64::from(max_ch(&p[..3]))).sum()
}

/// Saves a raw RGBA buffer to `design/renders/` when `LUMENCAST_PEOPLE_RENDERS=1`.
fn save_rgba(name: &str, w: u32, h: u32, rgba: Vec<u8>) {
    if std::env::var("LUMENCAST_PEOPLE_RENDERS").as_deref() != Ok("1") {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/renders");
    std::fs::create_dir_all(&dir).unwrap();
    image::RgbaImage::from_raw(w, h, rgba).unwrap().save(dir.join(name)).unwrap();
    println!("wrote design/renders/{name}");
}

/// Two equal-size pictures side by side, with a thin divider.
fn side_by_side(a: &Run, b: &Run) -> (u32, u32, Vec<u8>) {
    let (w, h) = (a.size[0], a.size[1]);
    let gap = 6u32;
    let out_w = w * 2 + gap;
    let mut out = vec![0u8; (out_w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let src = ((y * w + x) * 4) as usize;
            let da = ((y * out_w + x) * 4) as usize;
            out[da..da + 4].copy_from_slice(&a.rgba[src..src + 4]);
            let db = ((y * out_w + x + w + gap) * 4) as usize;
            out[db..db + 4].copy_from_slice(&b.rgba[src..src + 4]);
        }
    }
    (out_w, h, out)
}

/// One right hand held still at `at` (picture coordinates).
fn hold_hand(at: Vec2) -> impl Fn(f32, u64) -> PeopleFrame {
    move |t: f32, _| {
        let mut k = [Keypoint::default(); KEYPOINTS];
        k[RIGHT_WRIST] = Keypoint::new(at.x, at.y, 0.9);
        k[LEFT_WRIST] = Keypoint::new(0.95, 0.95, 0.0);
        let person = Person2D {
            id: 1,
            centroid: at,
            feet: Vec2::new(at.x, 0.95),
            bbox: [Vec2::new(at.x - 0.1, 0.1), Vec2::new(at.x + 0.1, 0.95)],
            keypoints: Some(k),
            confidence: 0.9,
            ..Default::default()
        };
        let cam = CameraPeople { aspect: 16.0 / 9.0, people: vec![person], mask: None, ..Default::default() };
        PeopleFrame { time: f64::from(t), cameras: vec![cam], ..Default::default() }
    }
}

/// Two hands that each pick a palette swatch along the bottom, then paint a short tag above it.
fn palette_painter(t: f32, _: u64) -> PeopleFrame {
    let mut k = [Keypoint::default(); KEYPOINTS];
    let right = if t < 0.4 {
        Vec2::new(0.25, 0.95)
    } else if t < 0.8 {
        Vec2::new(0.42, 0.45)
    } else {
        let s = t - 0.8;
        Vec2::new(0.42 + s * 0.14, 0.45 - (s * 5.0).sin() * 0.08)
    };
    let left = if t < 0.4 {
        Vec2::new(0.75, 0.95)
    } else if t < 0.8 {
        Vec2::new(0.6, 0.6)
    } else {
        let s = t - 0.8;
        Vec2::new(0.6 - s * 0.12, 0.6 + s * 0.06)
    };
    k[RIGHT_WRIST] = Keypoint::new(right.x, right.y, 0.9);
    k[LEFT_WRIST] = Keypoint::new(left.x, left.y, 0.9);
    let person = Person2D {
        id: 1,
        centroid: Vec2::new(0.5, 0.5),
        feet: Vec2::new(0.5, 0.95),
        bbox: [Vec2::new(0.2, 0.1), Vec2::new(0.8, 0.95)],
        keypoints: Some(k),
        confidence: 0.9,
        ..Default::default()
    };
    let cam = CameraPeople { aspect: 16.0 / 9.0, people: vec![person], mask: None, ..Default::default() };
    PeopleFrame { time: f64::from(t), cameras: vec![cam], ..Default::default() }
}

#[test]
fn spray_is_denser_in_the_centre_builds_up_and_differs_from_the_marker() {
    let Some((device, queue)) = device() else { return };
    let spray = project(&[
        "source 1 drawing",
        "fx 1 brush 0.08",
        "fx 1 mirror off",
        "fx 1 cursor off",
        "fx 1 brush-style spray",
    ]);
    let at = Vec2::new(0.5, 0.5);
    let long = run(&device, &queue, &spray, 1.8, hold_hand(at));
    save(&long, "spray_buildup.png");
    assert!(lit_fraction(&long.rgba) > 0.003, "spray painted: {}", lit_fraction(&long.rgba));
    let (cx, cy) = brightest(&long);
    let centre = ring_mean(&long, cx, cy, 0.0, 5.0);
    let edge = ring_mean(&long, cx, cy, 16.0, 26.0);
    assert!(centre > edge * 1.3, "a spray dab is denser in the centre than at the edge: {centre} vs {edge}");

    // Holding the can longer lays down more paint (one pass is already bold, so the rim and
    // overspray keep filling in as you hold it).
    let short = run(&device, &queue, &spray, 0.5, hold_hand(at));
    assert!(
        ink(&long.rgba) > ink(&short.rgba) * 1.1,
        "spray builds up over time: {} vs {}",
        ink(&long.rgba),
        ink(&short.rgba)
    );

    // Deterministic, and not the same picture as the marker.
    let again = run(&device, &queue, &spray, 1.8, hold_hand(at));
    assert_eq!(long.rgba, again.rgba, "the same spray gives the same picture");
    let marker = project(&["source 1 drawing", "fx 1 brush 0.08", "fx 1 mirror off", "fx 1 cursor off"]);
    let mk = run(&device, &queue, &marker, 1.8, hold_hand(at));
    assert_ne!(mk.rgba, long.rgba, "spray is not the plain marker");
    let (mx, my) = brightest(&mk);
    let (mk_core, spray_core) = (ring_mean(&mk, mx, my, 0.0, 5.0), ring_mean(&long, cx, cy, 0.0, 5.0));
    assert!(mk_core > 180.0 && spray_core > 180.0, "both saturate the core: {mk_core} / {spray_core}");
    assert!((mk_core - spray_core).abs() < 30.0, "spray reaches the same core colour as the marker");
    assert!(
        ring_mean(&long, cx, cy, 16.0, 26.0) > ring_mean(&mk, mx, my, 16.0, 26.0),
        "the spray cone spreads softer and wider than the marker edge"
    );

    // A look render: the same hand-drawn stroke as Marker (left) and Spray (right).
    let marker_stroke = run(&device, &queue, &marker, 3.0, painter);
    let spray_stroke = run(&device, &queue, &spray, 3.0, painter);
    let (sw, sh, buf) = side_by_side(&marker_stroke, &spray_stroke);
    save_rgba("spray_marker_vs_spray.png", sw, sh, buf);
}

#[test]
fn the_on_wall_palette_renders_and_two_hands_paint_in_different_colours() {
    let Some((device, queue)) = device() else { return };
    let p = project(&[
        "source 1 drawing",
        "fx 1 brush 0.06",
        "fx 1 mirror off",
        "fx 1 cursor off",
        "fx 1 brush-style spray",
        "fx 1 palette on",
    ]);
    let r = run(&device, &queue, &p, 2.3, palette_painter);
    save(&r, "spray_palette.png");
    let (w, h) = (r.size[0], r.size[1]);
    let band_row = ((h as f32 * 0.95) as u32).min(h - 1);
    let band_lit = (0..w).filter(|&x| max_ch(&r.rgba[((band_row * w + x) * 4) as usize..][..3]) > 40).count();
    assert!(band_lit as f32 / w as f32 > 0.7, "the palette strip fills the bottom: {band_lit}/{w}");
    let mut red = 0;
    let mut blue = 0;
    for y in 0..(h as f32 * 0.82) as u32 {
        for x in 0..w {
            let px = &r.rgba[((y * w + x) * 4) as usize..][..3];
            if max_ch(px) < 50 {
                continue;
            }
            let (rr, gg, bb) = (i16::from(px[0]), i16::from(px[1]), i16::from(px[2]));
            if rr > bb + 40 && rr > gg + 40 {
                red += 1;
            } else if bb > rr + 40 && bb > gg + 20 {
                blue += 1;
            }
        }
    }
    assert!(red > 30 && blue > 30, "two hands painted two colours above the strip: red {red}, blue {blue}");
    // The painted tags stay in the middle of the wall, not flooding it.
    assert!(lit_fraction(&r.rgba) < 0.5, "the wall is not flooded: {}", lit_fraction(&r.rgba));
}

/// How far down the lit paint reaches (the largest y with a lit pixel), 0..1.
fn lowest_paint(run: &Run) -> f32 {
    let (w, h) = (run.size[0], run.size[1]);
    for y in (0..h).rev() {
        if (0..w).any(|x| max_ch(&run.rgba[((y * w + x) * 4) as usize..][..3]) > 40) {
            return y as f32 / h as f32;
        }
    }
    0.0
}

#[test]
fn drips_let_heavy_spray_run_downward() {
    let Some((device, queue)) = device() else { return };
    let at = Vec2::new(0.5, 0.35);
    let dry = project(&[
        "source 1 drawing",
        "fx 1 brush 0.1",
        "fx 1 mirror off",
        "fx 1 cursor off",
        "fx 1 brush-style spray",
    ]);
    let wet = project(&[
        "source 1 drawing",
        "fx 1 brush 0.1",
        "fx 1 mirror off",
        "fx 1 cursor off",
        "fx 1 brush-style spray",
        "fx 1 drips on",
    ]);
    let no_drip = run(&device, &queue, &dry, 1.4, hold_hand(at));
    let drip = run(&device, &queue, &wet, 1.4, hold_hand(at));
    save(&drip, "spray_drips.png");
    assert!(
        lowest_paint(&drip) > lowest_paint(&no_drip) + 0.02,
        "drips reach further down than a dry dab: {} vs {}",
        lowest_paint(&drip),
        lowest_paint(&no_drip)
    );
}

#[test]
fn a_hand_held_still_paints_on_the_drawable_wall_and_clear_wipes_it() {
    let Some((device, queue)) = device() else { return };
    let p = project(&["source 1 drawing", "fx 1 brush 0.08", "fx 1 mirror off"]);
    let drawn = run(&device, &queue, &p, 3.0, painter);
    save(&drawn, "drawable_wall.png");
    let lit = lit_fraction(&drawn.rgba);
    assert!(lit > 0.005, "a stroke was painted: {lit}");

    let mut engine = Engine::new(&device);
    for i in 0..60u64 {
        let t = i as f32 / FPS;
        engine.live.people = painter(t, i);
        engine.render(&device, &queue, &p, t, false);
    }
    let id = p.projectors[0].surfaces[0].id;
    assert!(!engine.compositor.drawing_strokes(id).is_empty());
    assert!(engine.compositor.clear_drawing(id));
    engine.live.people = PeopleFrame::default();
    engine.render(&device, &queue, &p, 2.1, false);
    let out = snapshot::read_rgba(&device, &queue, engine.output(p.projectors[0].id).unwrap()).unwrap();
    assert!(lit_fraction(&out) < 0.001, "cleared");
}

#[test]
fn people_effects_take_little_gpu_time() {
    let Some((device, queue)) = device() else { return };
    let mut p = project(&["source 1 silhouette ripples", "silhouette 1 echo on", "silhouette 1 outline on"]);
    p.projectors[0].width = 1920;
    p.projectors[0].height = 1080;
    let mut engine = Engine::new(&device);
    let mut times = Vec::new();
    for i in 0..40u64 {
        let t = i as f32 / FPS;
        engine.live.people = crowd_frame(SimMotion::Walk, 3, t, i + 1);
        let start = std::time::Instant::now();
        engine.render(&device, &queue, &p, t, false);
        device.poll(wgpu::PollType::wait_indefinitely()).ok();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let median = times[times.len() / 2];
    println!(
        "1080p Silhouette (ripples + echo + outline), whole frame incl. readback-free submit: median {median:.2} ms"
    );
    assert!(median < 40.0, "{median} ms");
}

#[test]
fn a_head_coupled_scene_follows_the_primary_viewer() {
    let Some((device, queue)) = device() else { return };
    let mut p = project(&["source 1 scene room", "follow-viewer 1 on"]);
    p.space.wall_size = Some(Vec2::new(4.0, 2.25));
    let with_head = |x: f32| {
        move |t: f32, _: u64| {
            let person = lumencast_core::people::RoomPerson {
                id: 7,
                feet: glam::Vec3::new(x, 0.0, 3.0),
                head: Some(glam::Vec3::new(x, 1.7, 3.0)),
                confidence: 1.0,
                ..Default::default()
            };
            PeopleFrame { time: f64::from(t), room: vec![person], primary_viewer: Some(7), ..Default::default() }
        }
    };
    let left = run(&device, &queue, &p, 0.5, with_head(0.5));
    let right = run(&device, &queue, &p, 0.5, with_head(3.5));
    save(&left, "scene_follow_left.png");
    save(&right, "scene_follow_right.png");
    assert_ne!(left.rgba, right.rgba, "the illusion moves with the viewer");
    let nobody = run(&device, &queue, &p, 0.5, |t, _| PeopleFrame { time: f64::from(t), ..Default::default() });
    let mut fixed = p.clone();
    Command::parse("follow-viewer 1 off").and_then(|c| c.apply(&mut fixed)).unwrap();
    let fixed = run(&device, &queue, &fixed, 0.5, |t, _| PeopleFrame { time: f64::from(t), ..Default::default() });
    assert_eq!(nobody.rgba, fixed.rgba, "nobody tracked: the fixed viewer");
}

/// A camera mask with one rectangle of "person" at `rect` (camera picture, 0..1).
fn rect_frame(rect: [f32; 4], counter: u64) -> PeopleFrame {
    let (w, h) = (256u32, 144u32);
    let alpha = (0..w * h)
        .map(|i| {
            let (u, v) = (((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
            if (rect[0]..rect[2]).contains(&u) && (rect[1]..rect[3]).contains(&v) {
                255
            } else {
                0
            }
        })
        .collect();
    let mask = lumencast_core::people::Mask { width: w, height: h, alpha: std::sync::Arc::new(alpha), counter };
    let cam =
        CameraPeople { key: None, label: "Webcam".into(), aspect: 16.0 / 9.0, mask: Some(mask), ..Default::default() };
    PeopleFrame { cameras: vec![cam], ..Default::default() }
}

/// With the webcam aligned to the projector, a Silhouette lands where the alignment puts the
/// person on the projector image (not mirrored, cropped or stretched like the plain picture).
#[test]
fn an_aligned_silhouette_lands_where_the_alignment_says() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    // Camera picture → projector image: the projection fills the middle of the webcam picture.
    let pairs = [(0.2, 0.15, 0.0, 0.0), (0.8, 0.18, 1.0, 0.0), (0.82, 0.85, 1.0, 1.0), (0.18, 0.8, 0.0, 1.0)];
    let mut lines: Vec<String> = vec!["source 1 silhouette liquid".into(), "silhouette 1 echo off".into()];
    lines.extend(pairs.iter().map(|(a, b, c, d)| format!("align-camera 1 default point {a} {b} {c} {d}")));
    lines.push("align-camera 1 default solve".into());
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let p = project(&refs);
    let rect = [0.3, 0.3, 0.42, 0.7];
    let r = run(&device, &queue, &p, 1.0, |_, i| rect_frame(rect, i));
    save(&r, "silhouette_aligned.png");
    let a = lumencast_core::people_mask::alignment_for(&p.space, 1, None).unwrap().matrix().unwrap();
    let to_proj =
        |u: f32, v: f32| lumencast_core::people_mask::apply(&a, glam::DVec2::new(u as f64, v as f64)).unwrap();
    let lit_at = |uv: glam::DVec2| {
        let (x, y) = ((uv.x * r.size[0] as f64) as u32, (uv.y * r.size[1] as f64) as u32);
        let i = ((y.min(r.size[1] - 1) * r.size[0] + x.min(r.size[0] - 1)) * 4) as usize;
        r.rgba[i].max(r.rgba[i + 1]).max(r.rgba[i + 2]) > 24
    };
    let inside = [(0.33, 0.4), (0.36, 0.5), (0.39, 0.6)].iter().filter(|(u, v)| lit_at(to_proj(*u, *v))).count();
    assert_eq!(inside, 3, "the silhouette is where the alignment puts the person");
    // Where the plain (mirrored) picture mapping would have put it: dark.
    let mirrored =
        [(0.33, 0.4), (0.36, 0.5), (0.39, 0.6)].iter().filter(|(u, v)| lit_at(glam::DVec2::new(1.0 - *u, *v))).count();
    assert_eq!(mirrored, 0, "not at the mirrored picture position");
    assert!(lit_fraction(&r.rgba) < 0.2, "only the person lights up");
}

/// A person whose right forearm points up-right with its tip at `tip` (camera picture), seen by
/// camera `key`.
fn pointing(key: &str, tip: Vec2) -> CameraPeople {
    use lumencast_core::people::RIGHT_ELBOW;
    let mut k = [Keypoint::default(); KEYPOINTS];
    // Forearm 0.1 tall; the tip is 0.7 of it past the wrist.
    let wrist = tip - Vec2::new(0.0, -0.07);
    k[RIGHT_ELBOW] = Keypoint::new(wrist.x, wrist.y + 0.1, 0.9);
    k[RIGHT_WRIST] = Keypoint::new(wrist.x, wrist.y, 0.9);
    let person = Person2D {
        id: 1,
        bbox: [Vec2::new(0.3, 0.1), Vec2::new(0.7, 0.95)],
        keypoints: Some(k),
        confidence: 0.9,
        ..Default::default()
    };
    CameraPeople { key: Some(key.into()), aspect: 16.0 / 9.0, people: vec![person], ..Default::default() }
}

fn lit_near(run: &Run, at: Vec2, radius: f32) -> f32 {
    let (w, h) = (run.size[0] as f32, run.size[1] as f32);
    let mut lit = 0;
    let mut all = 0;
    for y in 0..run.size[1] {
        for x in 0..run.size[0] {
            let d = Vec2::new(x as f32 / w - at.x, (y as f32 / h - at.y) * h / w).length();
            if d < radius {
                all += 1;
                let p = &run.rgba[((y * run.size[0] + x) * 4) as usize..][..3];
                lit += usize::from(p.iter().any(|v| *v > 60));
            }
        }
    }
    lit as f32 / all.max(1) as f32
}

#[test]
fn the_drawing_camera_paints_where_the_hand_is_on_the_wall_from_a_steep_angle() {
    use glam::DVec2;
    use lumencast_core::homography::{Homography, UNIT_SQUARE};
    use lumencast_core::people_mask::{AlignPoint, CameraAlignment};
    let Some((device, queue)) = device() else { return };
    // The camera is far to the left: projector image → camera picture is a steep trapezoid.
    let cam = [DVec2::new(0.10, 0.40), DVec2::new(0.90, 0.10), DVec2::new(0.92, 0.90), DVec2::new(0.12, 0.60)];
    let to_camera = Homography::from_points(&UNIT_SQUARE, &cam).unwrap();
    let mut p = project(&["source 1 drawing", "fx 1 brush 0.06", "fx 1 draw-camera Wall cam", "fx 1 cursor off"]);
    let mut a = CameraAlignment::new(1, Some("Wall cam".into()));
    a.points = UNIT_SQUARE
        .iter()
        .zip(cam)
        .map(|(pr, c)| AlignPoint { camera: c.as_vec2(), projector: pr.as_vec2() })
        .collect();
    a.solve((960, 540)).unwrap();
    p.space.alignments.push(a);
    let target = Vec2::new(0.7, 0.3);
    let tip = to_camera.apply(target.as_dvec2()).unwrap().as_vec2();
    // Another camera sees someone holding still where the wall camera's picture would put the
    // middle of the wall: they must not paint.
    let elsewhere = Vec2::new(0.3, 0.7);
    let frame = |t: f32, _: u64| PeopleFrame {
        time: f64::from(t),
        cameras: vec![pointing("Wall cam", tip), pointing("Other cam", elsewhere)],
        ..Default::default()
    };
    let drawn = run(&device, &queue, &p, 1.0, frame);
    save(&drawn, "drawing_camera.png");
    assert!(lit_near(&drawn, target, 0.02) > 0.8, "painted at the hand: {}", lit_near(&drawn, target, 0.02));
    let elsewhere_on_wall = to_camera.inverse().unwrap().apply(elsewhere.as_dvec2()).unwrap().as_vec2();
    for spot in [elsewhere, elsewhere_on_wall, Vec2::new(0.2, 0.2)] {
        assert!(lit_near(&drawn, spot, 0.03) < 0.01, "nothing painted at {spot}");
    }
    assert!(lit_fraction(&drawn.rgba) < 0.02, "one dot only: {}", lit_fraction(&drawn.rgba));
    // With the cursor on, a hovering hand shows a magenta ring and paints nothing.
    let p = project(&["source 1 drawing", "fx 1 draw-camera Wall cam"]);
    let hover = run(&device, &queue, &p, 0.2, |t, _| PeopleFrame {
        time: f64::from(t),
        cameras: vec![pointing("Wall cam", Vec2::new(0.5, 0.5))],
        ..Default::default()
    });
    save(&hover, "drawing_cursor.png");
    // The cursor takes the colour furthest from both paint colours, never mistaken for paint.
    use lumencast_render::people_draw::{cursor_colour, CURSOR_COLOURS};
    let src = &p.projectors[0].surfaces[0].source;
    let want = CURSOR_COLOURS[cursor_colour(src.color_a, src.color_b)].map(|c| c * 255.0);
    let near = |px: &[u8]| (0..3).all(|i| (f32::from(px[i]) - want[i]).abs() < 50.0);
    let ring = hover.rgba.chunks(4).filter(|px| near(px)).count();
    assert!(ring > 50, "a cursor ring: {ring} px");
}
