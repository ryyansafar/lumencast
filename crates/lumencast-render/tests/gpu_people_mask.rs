//! "Don't light people" on the GPU: a camera-space mask warped onto the projector image by a
//! homography must land on the expected projector pixels, darken only there (Black or Dim),
//! leave blackout black and stay under the guides. Skips without a GPU.

use std::sync::Arc;

use glam::{DVec2, Vec2};
use lumencast_core::people::Mask;
use lumencast_core::{Homography, Pattern, Project};
use lumencast_render::guides::{Guide, GuideSet};
use lumencast_render::people_mask::PeopleMaskInput;
use lumencast_render::{snapshot, Engine};

/// A white projector image.
fn white_project() -> Project {
    let mut p = Project::default();
    let s = &mut p.projectors[0].surfaces[0];
    s.source.pattern = Pattern::Solid;
    s.source.color_a = [1.0, 1.0, 1.0];
    s.shape = lumencast_core::Shape::Quad {
        corners: [Vec2::new(-0.1, -0.1), Vec2::new(1.1, -0.1), Vec2::new(1.1, 1.1), Vec2::new(-0.1, 1.1)],
    };
    p
}

/// Camera picture → projector image: a perspective view (the camera beside the lens, a bit
/// rotated), as the alignment would measure it.
fn cam_to_proj() -> Homography {
    let cam = [DVec2::new(0.1, 0.1), DVec2::new(0.9, 0.12), DVec2::new(0.88, 0.9), DVec2::new(0.12, 0.85)];
    let proj = [DVec2::new(0.0, 0.0), DVec2::new(1.0, 0.0), DVec2::new(1.0, 1.0), DVec2::new(0.0, 1.0)];
    Homography::from_points(&cam, &proj).unwrap()
}

/// A 320 x 180 camera mask with a hard rectangle of "person".
const RECT: [f32; 4] = [0.40, 0.25, 0.55, 0.75];

fn camera_mask() -> Mask {
    let (w, h) = (320u32, 180u32);
    let alpha = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let (u, v) = (x / w as f32, y / h as f32);
            if (RECT[0]..RECT[2]).contains(&u) && (RECT[1]..RECT[3]).contains(&v) {
                255
            } else {
                0
            }
        })
        .collect();
    Mask { width: w, height: h, alpha: Arc::new(alpha), counter: 1 }
}

fn input(strength: f32) -> PeopleMaskInput {
    let proj_to_cam = cam_to_proj().inverse().unwrap().oriented_at(DVec2::splat(0.5));
    PeopleMaskInput { mask: camera_mask(), cam_from_proj: proj_to_cam.to_gpu(), strength }
}

fn render(project: &Project, mask: Option<PeopleMaskInput>, guides: bool) -> Option<(Vec<u8>, [u32; 2])> {
    let (_i, _a, device, queue) = snapshot::headless_device().ok()?;
    let mut engine = Engine::new(&device);
    let pid = project.projectors[0].id;
    if let Some(m) = mask {
        engine.people_masks.insert(pid, m);
    }
    if guides {
        let ring =
            Guide::Ring { at: Vec2::new(0.5, 0.5), radius: 6.0, width: 6.0, color: [255, 255, 255, 255], halo: false };
        engine.guides.insert(pid, GuideSet { guides: vec![ring], scale: 1.0 });
    }
    engine.render(&device, &queue, project, 0.0, false);
    let out = engine.output(pid)?;
    Some((snapshot::read_rgba(&device, &queue, out).ok()?, out.size))
}

fn grey(rgba: &[u8], size: [u32; 2], x: u32, y: u32) -> u8 {
    rgba[((y.min(size[1] - 1) * size[0] + x.min(size[0] - 1)) * 4) as usize]
}

#[test]
fn the_camera_mask_lands_on_the_expected_projector_pixels() {
    let Some((rgba, size)) = render(&white_project(), Some(input(1.0)), false) else {
        eprintln!("no GPU available; skipping");
        return;
    };
    if let Ok(dir) = std::env::var("LUMENCAST_SNAPSHOT_DIR") {
        let _ = snapshot::write_png(&std::path::Path::new(&dir).join("people_mask_warp.png"), size, &rgba);
    }
    let h = cam_to_proj();
    let px = |uv: DVec2| DVec2::new(uv.x * size[0] as f64, uv.y * size[1] as f64);
    let centre = px(h.apply(DVec2::new(0.475, 0.5)).unwrap());
    assert_eq!(grey(&rgba, size, centre.x as u32, centre.y as u32), 0, "the person is black");
    assert_eq!(grey(&rgba, size, 40, 40), 255, "the rest is untouched");
    // Along rows through the person, the dark span starts and ends where the homography puts the
    // rectangle's left and right edges, within 3 projector pixels.
    let inv = h.inverse().unwrap();
    let mut checked = 0;
    for v in [0.35, 0.5, 0.65] {
        let y = px(h.apply(DVec2::new(0.475, v)).unwrap()).y as u32;
        let row: Vec<u8> = (0..size[0]).map(|x| grey(&rgba, size, x, y)).collect();
        let first = row.iter().position(|g| *g < 128).expect("a dark span") as f64;
        let last = row.iter().rposition(|g| *g < 128).unwrap() as f64;
        // The expected edges: where the row's camera points cross the rectangle's sides.
        let cam_u =
            |x: f64| inv.apply(DVec2::new((x + 0.5) / size[0] as f64, (y as f64 + 0.5) / size[1] as f64)).unwrap().x;
        let expect_first = (0..size[0]).find(|x| cam_u(*x as f64) >= RECT[0] as f64).unwrap() as f64;
        let expect_last = (0..size[0]).rev().find(|x| cam_u(*x as f64) < RECT[2] as f64).unwrap() as f64;
        assert!((first - expect_first).abs() <= 3.0, "row {y}: dark from {first}, expected {expect_first}");
        assert!((last - expect_last).abs() <= 3.0, "row {y}: dark to {last}, expected {expect_last}");
        checked += 1;
    }
    assert_eq!(checked, 3);
}

#[test]
fn dim_mode_blackout_and_guides() {
    let project = white_project();
    let Some((rgba, size)) = render(&project, Some(input(0.5)), true) else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let h = cam_to_proj();
    let c = h.apply(DVec2::new(0.475, 0.65)).unwrap();
    let (x, y) = ((c.x * size[0] as f64) as u32, (c.y * size[1] as f64) as u32);
    // Half the light (linear) is about 188 in sRGB.
    let g = grey(&rgba, size, x, y);
    assert!((180..=196).contains(&g), "dimmed to half the light: {g}");
    // The guide ring at the image centre is drawn after the mask: still white there.
    let ring = grey(&rgba, size, size[0] / 2 + 6, size[1] / 2);
    let under = grey(&rgba, size, size[0] / 2 + 30, size[1] / 2);
    assert!(under < 200, "the ring sits on the masked area: {under}");
    assert!(ring > 240, "guides stay visible over the mask: {ring}");
    // A faded-out mask changes nothing.
    let (plain, _) = render(&project, Some(input(0.0)), false).unwrap();
    assert!(plain.chunks(4).all(|p| p[0] == 255), "strength 0 leaves the image alone");
    // Blackout stays black.
    let mut dark = project.clone();
    dark.projectors[0].blackout = true;
    let (black, _) = render(&dark, Some(input(1.0)), false).unwrap();
    assert!(black.chunks(4).all(|p| p[0] == 0), "blackout overrides everything");
}
