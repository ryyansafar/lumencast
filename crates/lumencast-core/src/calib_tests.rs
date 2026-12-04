//! Synthetic cameras and projectors: known lenses and poses, room points seen through them with
//! noise, and the solver has to find the lens and pose again.

use super::*;

/// A small deterministic random generator (xorshift64*), so the tests never flake.
struct Rng(u64);

impl Rng {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Standard normal (Box–Muller).
    fn gauss(&mut self) -> f64 {
        let (a, b) = (self.uniform().max(1e-12), self.uniform());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
}

/// A device at `eye` looking at `target` with room-up up in the picture (device → room).
fn look_at(eye: DVec3, target: DVec3) -> DMat3 {
    let f = (target - eye).normalize();
    let r = f.cross(DVec3::Y).normalize();
    DMat3::from_cols(r, f.cross(r).normalize(), f)
}

/// A known device: lens, rotation and position, with an image of `size` pixels.
#[derive(Clone)]
struct Device {
    lens: Lens,
    rotation: DMat3,
    position: DVec3,
    size: (f64, f64),
}

impl Device {
    fn project(&self, p: DVec3) -> Option<DVec2> {
        project_px(&self.lens, self.rotation.transpose(), self.position, p)
    }

    fn sees(&self, p: DVec3, margin: f64) -> bool {
        self.project(p)
            .is_some_and(|q| q.x > margin && q.y > margin && q.x < self.size.0 - margin && q.y < self.size.1 - margin)
    }

    /// Matches for `n` visible candidates of each list, spread out over the picture (farthest
    /// point first, like the dot layout), with `noise` px of noise.
    fn matches(&self, lists: &[(&[DVec3], usize)], noise: f64, rng: &mut Rng) -> Vec<Match> {
        let mut out: Vec<Match> = Vec::new();
        for (points, n) in lists {
            let mut seen: Vec<(DVec3, DVec2)> =
                points.iter().copied().filter(|p| self.sees(*p, 20.0)).map(|p| (p, self.project(p).unwrap())).collect();
            assert!(seen.len() >= *n, "only {} of {} candidate points are visible", seen.len(), n);
            let mut chosen: Vec<DVec2> = out.iter().map(|m| m.px).collect();
            for _ in 0..*n {
                let far = |q: DVec2| chosen.iter().map(|c| c.distance(q)).fold(f64::MAX, f64::min);
                let i = (0..seen.len()).max_by(|a, b| far(seen[*a].1).total_cmp(&far(seen[*b].1))).unwrap();
                let (room, px) = seen.swap_remove(i);
                chosen.push(px);
                out.push(Match { room, px: px + DVec2::new(rng.gauss(), rng.gauss()) * noise });
            }
        }
        out
    }
}

/// A grid of points on the wall (z = 0).
fn wall_grid() -> Vec<DVec3> {
    let mut v = Vec::new();
    for i in 0..13 {
        for j in 0..9 {
            v.push(DVec3::new(-1.0 + i as f64 * 0.42, 0.1 + j as f64 * 0.32, 0.0));
        }
    }
    v
}

/// A grid of points on the floor (y = 0) in front of the wall.
fn floor_grid() -> Vec<DVec3> {
    let mut v = Vec::new();
    for i in 0..13 {
        for j in 0..9 {
            v.push(DVec3::new(-1.0 + i as f64 * 0.42, 0.0, 0.2 + j as f64 * 0.35));
        }
    }
    v
}

/// A projector 1920 × 1080, throw ratio 1.2 and lens shift 0.3, 4 m from the wall, tilted down
/// so its image covers the bottom of the wall and the floor in front of it.
fn projector() -> Device {
    let (w, h) = (1920.0, 1080.0);
    let lens = Lens { f: 1.2 * w, cx: w * 0.5, cy: h * (0.5 + 0.3) };
    let position = DVec3::new(1.4, 1.9, 4.0);
    Device { lens, rotation: look_at(position, DVec3::new(1.5, 0.4, 0.3)), position, size: (w, h) }
}

/// The same projector higher up, tilted down further: its image covers the bottom of the wall
/// and the floor out to about 2 m, the layout the wizard asks for (dots off the wall).
fn floor_projector() -> Device {
    let (w, h) = (1920.0, 1080.0);
    let lens = Lens { f: 0.9 * w, cx: w * 0.5, cy: h * (0.5 + 0.2) };
    let position = DVec3::new(1.4, 2.3, 4.0);
    Device { lens, rotation: look_at(position, DVec3::new(1.3, 0.0, 1.4)), position, size: (w, h) }
}

/// A dense grid on the wall and the floor (an automatic sequence of projected dots).
fn dense_grid() -> Vec<DVec3> {
    let mut v = Vec::new();
    for i in 0..40 {
        for j in 0..20 {
            v.push(DVec3::new(-1.0 + i as f64 * 0.13, 0.05 + j as f64 * 0.14, 0.0));
            v.push(DVec3::new(-1.0 + i as f64 * 0.13, 0.0, 0.1 + j as f64 * 0.16));
        }
    }
    v
}

/// A 1280 × 720 webcam with a 70° field of view, high up, looking down at the wall and floor.
fn webcam() -> Device {
    let (w, h) = (1280.0, 720.0);
    let f = 0.5 * w / 35f64.to_radians().tan();
    let lens = Lens { f, cx: w * 0.5 + 9.0, cy: h * 0.5 - 6.0 };
    let position = DVec3::new(1.5, 2.0, 5.0);
    Device { lens, rotation: look_at(position, DVec3::new(1.5, 0.6, 0.5)), position, size: (w, h) }
}

fn errors(device: &Device, s: &Solution) -> (f64, f64, f64) {
    (
        s.position.distance(device.position),
        rotation_error_degrees(s.rotation, device.rotation),
        (s.lens.f - device.lens.f).abs() / device.lens.f,
    )
}

#[test]
fn dlt_recovers_an_exact_projector() {
    let p = projector();
    let m = p.matches(&[(&wall_grid(), 8), (&floor_grid(), 4)], 0.0, &mut Rng(7));
    let (lens, rot, pos) = decompose(&dlt(&m).unwrap()).unwrap();
    assert!((lens.f - p.lens.f).abs() < 1e-6 * p.lens.f, "{lens:?}");
    assert!((lens.cx - p.lens.cx).abs() < 1e-5 && (lens.cy - p.lens.cy).abs() < 1e-5, "{lens:?}");
    assert!(pos.distance(p.position) < 1e-8, "{pos:?}");
    assert!(rotation_error_degrees(rot, p.rotation) < 1e-6);
}

/// Where light from the solved projector lands on the wall or floor, against where it really
/// lands, for the pixels that reach each of `targets` (metres).
fn landing_error(device: &Device, s: &Solution, targets: &[DVec3]) -> f64 {
    let mut worst = 0.0f64;
    for q in targets.iter().filter(|q| device.sees(**q, 20.0)) {
        let px = device.project(*q).unwrap();
        let dir = s.rotation * DVec3::new((px.x - s.lens.cx) / s.lens.f, (px.y - s.lens.cy) / s.lens.f, 1.0);
        let n = if q.z.abs() < 1e-9 { DVec3::Z } else { DVec3::Y };
        let hit = s.position + dir * (-n.dot(s.position) / n.dot(dir));
        worst = worst.max(hit.distance(*q));
    }
    worst
}

/// 12 dots on the wall and the floor with 0.5 px of noise, the lens unknown (its prior 10 % off
/// in throw ratio, the lens shift wrong), over 25 noise draws. Where the light lands is right to
/// a few millimetres and the rotation to a fraction of a degree. The projector's distance trades
/// off against its focal length (12 dots, 4 m away), so its position is known to centimetres;
/// the solver says how well (`position_sigma_m`).
#[test]
fn projector_lens_and_pose_from_noisy_dots() {
    let p = floor_projector();
    let prior = LensPrior { noise_px: 0.5, ..LensPrior::projector((1920, 1080), 1.0, 0.1) };
    let targets: Vec<DVec3> = wall_grid().into_iter().chain(floor_grid()).collect();
    let (mut pos, mut rot, mut f, mut rms, mut land, mut sigma) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for seed in 1..=25 {
        let m = p.matches(&[(&wall_grid(), 6), (&floor_grid(), 6)], 0.5, &mut Rng(seed * 7919));
        let s = solve_pinhole(&m, &prior, Unknowns::Lens).unwrap();
        let e = errors(&p, &s);
        assert!(
            e.0 < 4.0 * s.position_sigma_m + 0.005,
            "the reported uncertainty covers the error: {e:?} vs {}",
            s.position_sigma_m
        );
        (pos, rot, f) = (pos.max(e.0), rot.max(e.1), f.max(e.2));
        (rms, sigma) = (rms.max(s.rms_px), sigma.max(s.position_sigma_m));
        land = land.max(landing_error(&p, &s, &targets));
        assert_eq!(s.residuals_px.len(), 12);
    }
    println!(
        "projector, 12 dots, lens free, 0.5 px: light lands within {:.1} mm; rotation {:.3}°; \
         focal {:.2} %; position {:.0} mm (largest reported sigma {:.0} mm); rms {:.2} px",
        land * 1000.0,
        rot,
        f * 100.0,
        pos * 1000.0,
        sigma * 1000.0,
        rms
    );
    assert!(land < 0.01, "light lands {land} m off");
    assert!(rot < 0.5, "rotation off by {rot}°");
    assert!(f < 0.02 && pos < 0.05 && rms < 1.0, "{f} {pos} {rms}");
}

/// The 1 cm / 0.5° target with a free lens: a camera finding 200 projected dots on the wall and
/// floor by itself (method b), 0.5 px of noise, 25 draws.
#[test]
fn camera_lens_and_pose_from_many_projected_dots() {
    let c = webcam();
    let prior = LensPrior { noise_px: 0.5, ..LensPrior::camera((1280, 720), 60.0) };
    let (mut pos, mut rot, mut f) = (0.0f64, 0.0f64, 0.0f64);
    for seed in 1..=25 {
        let m = c.matches(&[(&dense_grid(), 200)], 0.5, &mut Rng(seed * 104_729));
        let e = errors(&c, &solve_pinhole(&m, &prior, Unknowns::Lens).unwrap());
        (pos, rot, f) = (pos.max(e.0), rot.max(e.1), f.max(e.2));
    }
    println!(
        "webcam, 200 dots, lens free, 0.5 px: position {:.1} mm, rotation {:.3}°, focal {:.2} %",
        pos * 1000.0,
        rot,
        f * 100.0
    );
    assert!(pos < 0.01 && rot < 0.5 && f < 0.005, "{pos} m, {rot}°, {f}");
}

/// The 1 cm / 0.5° target with a known lens (PnP): 16 matches for a webcam, 12 dots for a
/// projector whose throw ratio and lens shift are known.
#[test]
fn pose_with_a_known_lens_from_noisy_points() {
    let cases = [
        (webcam(), LensPrior::camera((1280, 720), 70.0), [(wall_grid(), 8), (floor_grid(), 8)]),
        (projector(), LensPrior::projector((1920, 1080), 1.2, 0.3), [(wall_grid(), 8), (floor_grid(), 4)]),
    ];
    for (device, prior, lists) in cases {
        let prior = LensPrior { lens: device.lens, noise_px: 0.5, ..prior };
        let lists: Vec<(&[DVec3], usize)> = lists.iter().map(|(v, n)| (v.as_slice(), *n)).collect();
        let (mut worst, mut rot, mut sum) = (0.0f64, 0.0f64, 0.0f64);
        for seed in 1..=25 {
            let m = device.matches(&lists, 0.5, &mut Rng(seed * 31_337));
            let e = errors(&device, &solve_pinhole(&m, &prior, Unknowns::PoseOnly).unwrap());
            (worst, rot, sum) = (worst.max(e.0), rot.max(e.1), sum + e.0 * e.0);
        }
        let rms = (sum / 25.0).sqrt();
        println!(
            "{} points, lens known, 0.5 px: position rms {:.1} mm, worst {:.1} mm; rotation {:.3}°",
            lists.iter().map(|l| l.1).sum::<usize>(),
            rms * 1000.0,
            worst * 1000.0,
            rot
        );
        assert!(rms < 0.01 && worst < 0.015 && rot < 0.5, "{rms} {worst} {rot}");
    }
}

#[test]
fn camera_pose_and_focal_length_from_twelve_matches() {
    let c = webcam();
    let prior = LensPrior { noise_px: 0.5, ..LensPrior::camera((1280, 720), 60.0) };
    let (mut pos, mut rot) = (0.0f64, 0.0f64);
    for seed in 1..=25 {
        let m = c.matches(&[(&wall_grid(), 6), (&floor_grid(), 6)], 0.5, &mut Rng(seed * 104_729));
        let e = errors(&c, &solve_pinhole(&m, &prior, Unknowns::Lens).unwrap());
        assert!(e.2 < 0.02, "focal length off by {:.2} %", e.2 * 100.0);
        (pos, rot) = (pos.max(e.0), rot.max(e.1));
    }
    assert!(pos < 0.05 && rot < 0.5, "{pos} m, {rot}°");
}

#[test]
fn points_on_one_plane_give_the_pose_but_not_the_lens() {
    let p = projector();
    let m = p.matches(&[(&wall_grid(), 10)], 0.5, &mut Rng(3));
    let prior = LensPrior::projector((1920, 1080), 1.2, 0.3);
    assert_eq!(dlt(&m), Err(CalibError::Coplanar));
    assert_eq!(solve_pinhole(&m, &prior, Unknowns::Lens), Err(CalibError::Coplanar));
    // With the lens known from the throw ratio, the pose still comes out.
    let s = solve_auto(&m, &prior).unwrap();
    assert_eq!(s.unknowns, Unknowns::Focal);
    let (pos, rot, _) = errors(&p, &s);
    assert!(pos < 0.03 && rot < 0.5, "{pos} m, {rot}°");
    assert!(s.rms_px < 1.5, "{}", s.rms_px);
}

#[test]
fn an_oblique_view_of_the_floor_gives_the_focal_length_from_four_marks() {
    // A laptop on a table, its webcam looking down across the floor.
    let (w, h) = (1280.0, 720.0);
    let position = DVec3::new(0.4, 0.9, 3.6);
    let truth = Device {
        lens: Lens { f: 0.5 * w / 35f64.to_radians().tan(), cx: w * 0.5, cy: h * 0.5 },
        rotation: look_at(position, DVec3::new(1.6, 0.0, 1.2)),
        position,
        size: (w, h),
    };
    let marks =
        [DVec3::new(1.0, 0.0, 0.8), DVec3::new(2.4, 0.0, 0.9), DVec3::new(2.2, 0.0, 2.2), DVec3::new(0.9, 0.0, 2.0)];
    let m: Vec<Match> = marks.iter().map(|p| Match { room: *p, px: truth.project(*p).unwrap() }).collect();
    let prior = LensPrior::camera((1280, 720), 55.0);
    let s = solve_plane(&m, &prior).unwrap();
    let (pos, rot, f) = errors(&truth, &s);
    assert!(f < 0.02 && pos < 0.02 && rot < 0.5, "focal {f}, {pos} m, {rot}°");
}

#[test]
fn too_few_or_degenerate_points_are_refused() {
    let c = webcam();
    let prior = LensPrior::camera((1280, 720), 70.0);
    let m = c.matches(&[(&wall_grid(), 3), (&floor_grid(), 2)], 0.0, &mut Rng(1));
    assert_eq!(solve_auto(&m, &prior), Err(CalibError::TooFewPoints { have: 5, need: 6 }));
    assert_eq!(dlt(&m), Err(CalibError::TooFewPoints { have: 5, need: 6 }));
    let line: Vec<Match> = (0..8)
        .map(|i| DVec3::new(0.2 * i as f64, 1.0, 0.0))
        .map(|room| Match { room, px: c.project(room).unwrap() })
        .collect();
    assert_eq!(solve_auto(&line, &prior), Err(CalibError::Collinear));
    let mut bad = c.matches(&[(&wall_grid(), 4), (&floor_grid(), 4)], 0.0, &mut Rng(1));
    bad[2].room.x = f64::NAN;
    assert_eq!(solve_auto(&bad, &prior), Err(CalibError::NotFinite));
}

#[test]
fn n_point_homographies_fit_exact_and_noisy_points() {
    let h = DMat3::from_cols(DVec3::new(1.2, 0.1, 0.0004), DVec3::new(-0.2, 0.9, 0.0002), DVec3::new(30.0, 12.0, 1.0));
    let apply = |m: DMat3, p: DVec2| {
        let q = m * p.extend(1.0);
        q.truncate() / q.z
    };
    let src: Vec<DVec2> = (0..12).map(|i| DVec2::new((i % 4) as f64 * 210.0, (i / 4) as f64 * 160.0)).collect();
    let dst: Vec<DVec2> = src.iter().map(|p| apply(h, *p)).collect();
    let got = homography(&src, &dst).unwrap();
    for p in [DVec2::new(37.0, 81.0), DVec2::new(600.0, 300.0)] {
        assert!(apply(got, p).distance(apply(h, p)) < 1e-6);
    }
    let mut rng = Rng(5);
    let noisy: Vec<DVec2> = dst.iter().map(|p| *p + DVec2::new(rng.gauss(), rng.gauss()) * 0.5).collect();
    let fit = homography(&src, &noisy).unwrap();
    assert!(apply(fit, DVec2::new(300.0, 200.0)).distance(apply(h, DVec2::new(300.0, 200.0))) < 1.0);
    let line = [DVec2::ZERO, DVec2::X, DVec2::X * 2.0, DVec2::Y];
    assert!(homography(&line, &dst[..4]).is_none(), "three on a line");
}

#[test]
fn planes_fit_points_and_report_their_scatter() {
    let pts: Vec<DVec3> = (0..20).map(|i| DVec3::new((i % 5) as f64, 0.5 * (i / 5) as f64, 2.0)).collect();
    let plane = fit_plane(&pts).unwrap();
    assert!((plane.normal.z.abs() - 1.0).abs() < 1e-9 && (plane.d.abs() - 2.0).abs() < 1e-9 && plane.rms < 1e-9);
    assert!((plane.project(DVec3::new(1.0, 1.0, 5.0)).z - 2.0).abs() < 1e-9);
    let line: Vec<DVec3> = (0..5).map(|i| DVec3::X * i as f64).collect();
    assert!(fit_plane(&line).is_none());
    assert!(coplanarity(&pts).0 < 1e-9 && coplanarity(&line).1 < 1e-9);
}
