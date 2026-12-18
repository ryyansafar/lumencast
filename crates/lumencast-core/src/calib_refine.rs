//! Levenberg–Marquardt refinement of a pinhole (pose, then optionally the focal length and the
//! principal point) from the linear start, with priors on the lens, and the solvers built on it.

use super::*;

/// The parameters the refinement moves: a rotation vector applied before the starting
/// rotation, the optical centre, the focal length and the principal point.
#[derive(Clone, Copy, Debug)]
struct Params([f64; 9]);

impl Params {
    fn new(centre: Vector3<f64>, lens: &Lens) -> Self {
        Self([0.0, 0.0, 0.0, centre.x, centre.y, centre.z, lens.f, lens.cx, lens.cy])
    }

    fn rotation(&self, start: &Matrix3<f64>) -> Matrix3<f64> {
        Rotation3::new(Vector3::new(self.0[0], self.0[1], self.0[2])).into_inner() * start
    }

    fn centre(&self) -> DVec3 {
        DVec3::new(self.0[3], self.0[4], self.0[5])
    }

    fn lens(&self) -> Lens {
        Lens { f: self.0[6], cx: self.0[7], cy: self.0[8] }
    }
}

struct Problem<'a> {
    matches: &'a [Match],
    prior: &'a LensPrior,
    start: Matrix3<f64>,
    unknowns: Unknowns,
}

impl Problem<'_> {
    fn free(&self) -> usize {
        match self.unknowns {
            Unknowns::PoseOnly => 6,
            Unknowns::Focal => 7,
            Unknowns::Lens => 9,
        }
    }

    /// Data residuals (pixels, two per match) followed by the prior residuals.
    fn residuals(&self, p: &Params, out: &mut Vec<f64>) {
        out.clear();
        let (r, c, lens) = (m3(&p.rotation(&self.start)), p.centre(), p.lens());
        for m in self.matches {
            match project_px(&lens, r, c, m.room) {
                Some(q) => out.extend([q.x - m.px.x, q.y - m.px.y]),
                // Behind the device: far off, so the solver never goes there.
                None => out.extend([1e4, 1e4]),
            }
        }
        let pr = self.prior;
        let w = pr.noise_px.max(1e-3);
        if self.unknowns != Unknowns::PoseOnly {
            // With points off one plane the data decides the focal length; the prior only keeps
            // it from wandering. On one plane it is what holds the focal length in place.
            let sigma = if self.unknowns == Unknowns::Lens { pr.f_rel_sigma.max(1.0) } else { pr.f_rel_sigma };
            out.push(w * (lens.f - pr.lens.f) / (sigma.max(1e-3) * pr.lens.f.abs().max(1.0)));
        }
        if self.unknowns == Unknowns::Lens {
            out.push(w * (lens.cx - pr.lens.cx) / pr.cx_sigma.max(1e-3));
            let (lo, hi) = pr.cy_range;
            let off = if lens.cy < lo {
                lens.cy - lo
            } else if lens.cy > hi {
                lens.cy - hi
            } else {
                0.0
            };
            out.push(w * off / pr.cy_sigma.max(1e-3));
        }
    }

    fn cost(&self, p: &Params, buf: &mut Vec<f64>) -> f64 {
        self.residuals(p, buf);
        buf.iter().map(|r| r * r).sum()
    }

    /// The Jacobian of the residuals over the free parameters (central differences).
    fn jacobian(&self, p: &Params) -> DMatrix<f64> {
        let k = self.free();
        let (mut plus, mut minus) = (Vec::new(), Vec::new());
        self.residuals(p, &mut plus);
        let mut jac = DMatrix::zeros(plus.len(), k);
        for j in 0..k {
            let h = 1e-6 * p.0[j].abs().max(1.0);
            let (mut a, mut b) = (*p, *p);
            a.0[j] += h;
            b.0[j] -= h;
            self.residuals(&a, &mut plus);
            self.residuals(&b, &mut minus);
            for i in 0..plus.len() {
                jac[(i, j)] = (plus[i] - minus[i]) / (2.0 * h);
            }
        }
        jac
    }

    /// How well the data pins down the optical centre (metres, RMS over x, y, z) and the focal
    /// length (fraction), one standard deviation, from the covariance at the solution with the
    /// noise estimated from the residuals.
    fn uncertainty(&self, p: &Params) -> (f64, f64) {
        let k = self.free();
        let mut r = Vec::new();
        self.residuals(p, &mut r);
        let data = 2 * self.matches.len();
        let noise2 = if data > k {
            r[..data].iter().map(|x| x * x).sum::<f64>() / (data - k) as f64
        } else {
            self.prior.noise_px.powi(2)
        };
        let jac = self.jacobian(p);
        let Some(cov) = (jac.transpose() * &jac).try_inverse() else { return (f64::INFINITY, f64::INFINITY) };
        let cov = cov * noise2.max(1e-12);
        let position = (cov[(3, 3)] + cov[(4, 4)] + cov[(5, 5)]).max(0.0).sqrt();
        let focal = if k > 6 { cov[(6, 6)].max(0.0).sqrt() / p.0[6].abs().max(1e-9) } else { 0.0 };
        (position, focal)
    }

    /// Levenberg–Marquardt with a central-difference Jacobian. Returns the final cost.
    fn refine(&self, p: &mut Params) -> f64 {
        let k = self.free();
        let mut r = Vec::new();
        let mut cost = self.cost(p, &mut r);
        let mut lambda = 1e-3;
        let mut plus = Vec::new();
        for _ in 0..MAX_ITERATIONS {
            let jac = self.jacobian(p);
            let rv = nalgebra::DVector::from_column_slice(&r);
            let jt = jac.transpose();
            let a = &jt * &jac;
            let g = &jt * rv;
            let mut improved = false;
            while lambda < 1e12 {
                let mut damped = a.clone();
                for i in 0..k {
                    damped[(i, i)] += lambda * a[(i, i)].max(1e-12);
                }
                let Some(step) = damped.cholesky().map(|c| c.solve(&(-&g))) else {
                    lambda *= 10.0;
                    continue;
                };
                let mut next = *p;
                for j in 0..k {
                    next.0[j] += step[j];
                }
                let next_cost = self.cost(&next, &mut plus);
                if next_cost.is_finite() && next_cost < cost {
                    let small = step.iter().enumerate().all(|(j, s)| s.abs() <= 1e-12 * p.0[j].abs().max(1.0));
                    let gain = (cost - next_cost) / cost.max(1e-300);
                    *p = next;
                    std::mem::swap(&mut r, &mut plus);
                    cost = next_cost;
                    lambda = (lambda / 10.0).max(1e-12);
                    improved = !(small || gain < 1e-14);
                    break;
                }
                lambda *= 10.0;
            }
            if !improved {
                break;
            }
        }
        cost
    }
}

/// Solves the pose and the `unknowns` of the lens from 6 or more matches, starting from the
/// prior lens (and, when the lens is wanted, from the DLT as well), refined with
/// Levenberg–Marquardt; the best fit wins. Asking for the lens with every room point on one
/// plane is refused with [`CalibError::Coplanar`] (use [`solve_auto`]).
pub fn solve_pinhole(matches: &[Match], prior: &LensPrior, unknowns: Unknowns) -> Result<Solution, CalibError> {
    check_points(matches, MIN_POINTS)?;
    let room: Vec<DVec3> = matches.iter().map(|m| m.room).collect();
    let coplanar = coplanarity(&room).0 < COPLANAR_RATIO;
    if coplanar && unknowns == Unknowns::Lens {
        return Err(CalibError::Coplanar);
    }
    let mut starts: Vec<(Matrix3<f64>, Vector3<f64>, Lens)> = Vec::new();
    if let Some((r, c)) = pose_for_lens(matches, &prior.lens, coplanar) {
        starts.push((r, c, prior.lens));
    }
    if unknowns == Unknowns::Lens {
        if let Some((lens, rot, centre)) = dlt(matches).ok().and_then(|p| decompose(&p).ok()) {
            let plausible = lens.f.is_finite() && lens.f > 0.05 * prior.lens.f && lens.f < 20.0 * prior.lens.f;
            if plausible {
                starts.push((n3(rot).transpose(), v3(centre), lens));
            }
        }
    }
    let mut best: Option<(f64, Params, Matrix3<f64>)> = None;
    for (start, centre, lens) in starts {
        let problem = Problem { matches, prior, start, unknowns };
        let mut p = Params::new(centre, &lens);
        if unknowns != Unknowns::Lens {
            // The prior's principal point (and, for PoseOnly, its focal length) stay fixed.
            p.0[7] = prior.lens.cx;
            p.0[8] = prior.lens.cy;
            if unknowns == Unknowns::PoseOnly {
                p.0[6] = prior.lens.f;
            }
        }
        let cost = problem.refine(&mut p);
        if cost.is_finite() && best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, p, problem.start));
        }
    }
    let (_, p, start) = best.ok_or_else(|| CalibError::Degenerate("no starting pose".into()))?;
    finish(&Problem { matches, prior, start, unknowns }, &p)
}

/// The solution at the refined parameters: residuals, RMS and uncertainty.
fn finish(problem: &Problem, p: &Params) -> Result<Solution, CalibError> {
    let world_to_cam = m3(&p.rotation(&problem.start));
    let (lens, position) = (p.lens(), p.centre());
    if !(lens.f.is_finite() && lens.f > 0.0 && position.is_finite()) {
        return Err(CalibError::Degenerate("the focal length came out negative".into()));
    }
    let mut residuals_px = Vec::with_capacity(problem.matches.len());
    for m in problem.matches {
        match project_px(&lens, world_to_cam, position, m.room) {
            Some(q) => residuals_px.push(q.distance(m.px)),
            None => return Err(CalibError::Degenerate("a point ends up behind the device".into())),
        }
    }
    let rms_px = (residuals_px.iter().map(|r| r * r).sum::<f64>() / residuals_px.len() as f64).sqrt();
    let (position_sigma_m, focal_sigma_rel) = problem.uncertainty(p);
    Ok(Solution {
        lens,
        rotation: world_to_cam.transpose(),
        position,
        residuals_px,
        rms_px,
        unknowns: problem.unknowns,
        position_sigma_m,
        focal_sigma_rel,
    })
}

/// Like [`solve_pinhole`], choosing what to estimate: the whole lens when the room points are
/// not all on one plane, else only the focal length (the principal point stays at the prior).
pub fn solve_auto(matches: &[Match], prior: &LensPrior) -> Result<Solution, CalibError> {
    let room: Vec<DVec3> = matches.iter().map(|m| m.room).collect();
    // Only run the coplanarity eigensolve on finite points — a NaN/inf match would otherwise reach
    // nalgebra's `SymmetricEigen` before `solve_pinhole`'s own `check_points` rejects it. Non-finite
    // input falls through to the full-lens solve, where `check_points` returns a clean error.
    let coplanar =
        matches.len() >= MIN_POINTS && room.iter().all(|p| p.is_finite()) && coplanarity(&room).0 < COPLANAR_RATIO;
    let unknowns = if coplanar { Unknowns::Focal } else { Unknowns::Lens };
    solve_pinhole(matches, prior, unknowns)
}

/// A pose (and focal length) from points on one plane, from as few as 4 (the floor marks of a
/// quick camera calibration): the principal point stays at the prior.
pub fn solve_plane(matches: &[Match], prior: &LensPrior) -> Result<Solution, CalibError> {
    check_points(matches, 4)?;
    if matches.len() >= MIN_POINTS {
        return solve_pinhole(matches, prior, Unknowns::Focal);
    }
    let (start, centre) = pose_for_lens(matches, &prior.lens, true)
        .ok_or_else(|| CalibError::Degenerate("the plane's homography failed".into()))?;
    let problem = Problem { matches, prior, start, unknowns: Unknowns::Focal };
    let mut p = Params::new(centre, &prior.lens);
    problem.refine(&mut p);
    finish(&problem, &p)
}

/// The angle between two rotations, in degrees.
pub fn rotation_error_degrees(a: DMat3, b: DMat3) -> f64 {
    let r = a * b.transpose();
    let c = ((r.x_axis.x + r.y_axis.y + r.z_axis.z - 1.0) * 0.5).clamp(-1.0, 1.0);
    c.acos().to_degrees()
}
