//! The Drawable wall's on-wall palette on the GPU: every swatch can be seen on a black wall (each
//! has a thin contrasting frame, the picked one a bold white one), and with "Don't light people"
//! on the same projector the strip stays above the people mask (a hand reaching for a swatch
//! never erases it) while the paint stays under it. Skips without a GPU. With
//! `LUMENCAST_PEOPLE_RENDERS=1` the pictures are written to `design/renders/`.

use std::sync::Arc;

use glam::{DMat3, Vec2};
use lumencast_core::effects::{default_palette, PALETTE_BAND};
use lumencast_core::people::{CameraPeople, Keypoint, Mask, PeopleFrame, Person2D, KEYPOINTS, LEFT_WRIST, RIGHT_WRIST};
use lumencast_core::{Command, Homography, Project, Shape};
use lumencast_render::people_mask::PeopleMaskInput;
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

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    match snapshot::headless_device() {
        Ok((_i, _a, d, q)) => Some((d, q)),
        Err(_) => {
            eprintln!("no GPU available; skipping");
            None
        }
    }
}

/// One right hand at `at(t)` (picture coordinates), or nobody when `None`.
fn hand(t: f32, at: Option<Vec2>) -> PeopleFrame {
    let Some(at) = at else { return PeopleFrame { time: f64::from(t), ..Default::default() } };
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

/// A person standing over the left part of the wall, down to the floor (camera = projector
/// image here), as the people mask hands it over: full strength.
const BODY: [f32; 4] = [0.18, 0.3, 0.42, 1.0];

fn body_mask() -> PeopleMaskInput {
    let (w, h) = (320u32, 180u32);
    let alpha = (0..w * h)
        .map(|i| {
            let (u, v) = (((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
            if (BODY[0]..BODY[2]).contains(&u) && (BODY[1]..BODY[3]).contains(&v) {
                255
            } else {
                0
            }
        })
        .collect();
    let mask = Mask { width: w, height: h, alpha: Arc::new(alpha), counter: 1 };
    PeopleMaskInput { mask, cam_from_proj: Homography(DMat3::IDENTITY).to_gpu(), strength: 1.0 }
}

struct Run {
    rgba: Vec<u8>,
    size: [u32; 2],
}

impl Run {
    fn px(&self, uv: Vec2) -> [u8; 3] {
        let x = ((uv.x * self.size[0] as f32) as u32).min(self.size[0] - 1);
        let y = ((uv.y * self.size[1] as f32) as u32).min(self.size[1] - 1);
        let i = ((y * self.size[0] + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }

    fn save(&self, name: &str) {
        if std::env::var("LUMENCAST_PEOPLE_RENDERS").as_deref() != Ok("1") {
            return;
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/renders");
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::RgbaImage::from_raw(self.size[0], self.size[1], self.rgba.clone()).unwrap();
        img.save(dir.join(name)).unwrap();
        println!("wrote design/renders/{name}");
    }
}

/// Renders `seconds` of `p` with the hand at `at(t)` and, if given, the people mask.
fn run(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    p: &Project,
    seconds: f32,
    at: impl Fn(f32) -> Option<Vec2>,
    mask: Option<PeopleMaskInput>,
) -> Run {
    let mut engine = Engine::new(device);
    engine.set_blocking_loads(true);
    let pid = p.projectors[0].id;
    if let Some(m) = mask {
        engine.people_masks.insert(pid, m);
    }
    for i in 0..=(seconds * FPS) as u64 {
        let t = i as f32 / FPS;
        engine.live.people = hand(t, at(t));
        engine.render(device, queue, p, t, false);
    }
    let out = engine.output(pid).unwrap();
    Run { rgba: snapshot::read_rgba(device, queue, out).unwrap(), size: out.size }
}

fn max_ch(px: [u8; 3]) -> u8 {
    px[0].max(px[1]).max(px[2])
}

/// Swatch `i` of `n` in the bottom strip, at `fx` across it (0..1) and `fv` down it (0..1).
fn in_swatch(i: usize, n: usize, fx: f32, fv: f32) -> Vec2 {
    Vec2::new((i as f32 + fx) / n as f32, 1.0 - PALETTE_BAND + PALETTE_BAND * fv)
}

#[test]
fn every_palette_swatch_shows_on_a_black_wall_and_the_picked_one_stands_out() {
    let Some((device, queue)) = device() else { return };
    let p = project(&["source 1 drawing", "fx 1 mirror off", "fx 1 cursor off", "fx 1 palette on"]);
    let n = default_palette().len();
    let red = default_palette().iter().position(|c| c[0] > 0.8 && c[1] < 0.3 && c[2] < 0.3).unwrap();
    let black = default_palette().iter().position(|c| c.iter().all(|v| *v < 0.1)).expect("a black swatch");
    // Nobody there: the strip on an otherwise black wall.
    let r = run(&device, &queue, &p, 0.3, |_| None, None);
    r.save("palette_on_black.png");
    for i in 0..n {
        let frame = r.px(in_swatch(i, n, 0.08, 0.5));
        let top_rim = r.px(in_swatch(i, n, 0.5, 0.04));
        assert!(max_ch(frame) > 60 && max_ch(top_rim) > 60, "swatch {i} has a visible frame: {frame:?} {top_rim:?}");
        assert!(max_ch(frame) < 230, "a thin frame is not the picked one's white: swatch {i} {frame:?}");
    }
    let middle = r.px(in_swatch(black, n, 0.5, 0.5));
    assert!(max_ch(middle) < 60, "the black swatch is black inside: {middle:?}");
    assert!(max_ch(r.px(in_swatch(black, n, 0.08, 0.5))) > 150, "with a light frame around it");
    // Swatches are told apart: the gap between neighbours is black.
    for i in 1..n {
        assert!(max_ch(r.px(Vec2::new(i as f32 / n as f32, 1.0 - PALETTE_BAND * 0.5))) < 30, "gap before swatch {i}");
    }
    // A hand hovering over the red swatch picks it: a bold white frame, unlike the others.
    let picked = run(&device, &queue, &p, 0.6, |_| Some(in_swatch(red, n, 0.5, 0.5)), None);
    picked.save("palette_picked.png");
    let bold = picked.px(in_swatch(red, n, 0.5, 0.15));
    assert!(bold.iter().all(|c| *c > 245), "the picked swatch is framed in white: {bold:?}");
    let unpicked = r.px(in_swatch(red, n, 0.5, 0.15));
    assert!(unpicked[1] < 120, "not picked, the same spot is red: {unpicked:?}");
}

#[test]
fn the_palette_stays_above_the_people_mask_and_the_paint_stays_under_it() {
    let Some((device, queue)) = device() else { return };
    let p = project(&["source 1 drawing", "fx 1 brush 0.08", "fx 1 mirror off", "fx 1 cursor off", "fx 1 palette on"]);
    // A hand paints in the middle of where the body stands.
    let paint_at = Vec2::new(0.3, 0.55);
    let without = run(&device, &queue, &p, 1.0, |_| Some(paint_at), None);
    without.save("palette_mask_off.png");
    assert!(max_ch(without.px(paint_at)) > 120, "the paint shows without the mask");
    let with = run(&device, &queue, &p, 1.0, |_| Some(paint_at), Some(body_mask()));
    with.save("palette_mask_on.png");
    assert!(max_ch(with.px(paint_at)) < 6, "the paint on the body is not lit: {:?}", with.px(paint_at));
    // The strip where the body stands is drawn just as without the mask.
    let (w, _) = (with.size[0], with.size[1]);
    let row = 1.0 - PALETTE_BAND * 0.5;
    let xs: Vec<f32> =
        (0..w).map(|x| (x as f32 + 0.5) / w as f32).filter(|x| (BODY[0] + 0.01..BODY[2] - 0.01).contains(x)).collect();
    let same = xs.iter().filter(|x| {
        let (a, b) = (with.px(Vec2::new(**x, row)), without.px(Vec2::new(**x, row)));
        a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 3)
    });
    assert_eq!(same.count(), xs.len(), "every strip pixel over the body is unchanged by the mask");
    let lit = xs.iter().filter(|x| max_ch(with.px(Vec2::new(**x, row))) > 40).count();
    assert!(lit * 10 >= xs.len() * 6, "and the swatches there are lit: {lit} of {}", xs.len());
    // Just above the strip, still on the body: dark.
    let above = Vec2::new(0.3, 1.0 - PALETTE_BAND - 0.03);
    assert!(max_ch(with.px(above)) < 6, "only the strip is above the mask: {:?}", with.px(above));
}
