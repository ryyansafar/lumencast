//! Calibration maths: from point correspondences to a lens and a pose (cameras and projectors
//! alike: a projector is a camera that sends light out).
//!
//! Only generic point correspondences, single global homographies and PnP are used. There is
//! no structured light and no local homography around image features anywhere (see the patent
//! note in design/INTERACTIVE_SPACE.md).
//!
//! * [`dlt`]: the 3×4 projection matrix from 6 or more room points that are not all on one
//!   plane (normalised direct linear transform), and [`decompose`] to split it into a lens and
//!   a pose (RQ decomposition).
//! * [`solve_pinhole`]: the lens and pose refined with Levenberg–Marquardt. Pixels are always
//!   square; the principal point and the focal length get soft priors, so a few points never
//!   produce a wild lens, and points that are all on one plane still give a pose.
//! * [`homography`]: a plane-to-plane homography from 4 or more points (least squares).
//! * [`fit_plane`] and [`coplanarity`].
//!
//! Units: room points in metres, image points in pixels (x right, y down); maths in f64.
//! Rotations are device → room, like [`crate::space::Pose`]: the columns are the device's
//! x (right), y (down) and z (viewing direction) axes in the room.

use std::fmt;

use glam::{DMat3, DVec2, DVec3};
use nalgebra::{DMatrix, Matrix3, Rotation3, Vector3};

/// The fewest points the lens-and-pose solver accepts.
pub const MIN_POINTS: usize = 6;
/// Points whose spread off their best plane is below this fraction of their spread along it
/// count as one plane: the lens cannot be measured from them.
pub const COPLANAR_RATIO: f64 = 0.02;
/// Points spread less than this fraction across their main direction count as one line.
const COLLINEAR_RATIO: f64 = 1e-3;
const MAX_ITERATIONS: usize = 200;

/// One room point (metres) and where it appears in the image (pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    pub room: DVec3,
    pub px: DVec2,
}

/// A pinhole lens with square pixels, in pixels: focal length and principal point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub f: f64,
    pub cx: f64,
    pub cy: f64,
}

/// What is known about a lens before solving: a starting guess and how sure it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensPrior {
    pub lens: Lens,
    /// The focal length is known to about this fraction (0.25: ±25 %).
    pub f_rel_sigma: f64,
    /// The principal point's x is known to about this many pixels.
    pub cx_sigma: f64,
    /// The principal point's y may lie anywhere in this range (pixels) without a penalty
    /// (projectors: from the image centre down to just below the bottom edge, lens shift).
    pub cy_range: (f64, f64),
    /// How fast the penalty grows outside `cy_range` (pixels).
    pub cy_sigma: f64,
    /// The expected measurement noise in pixels; the priors count as much as one point
    /// measured this well.
    pub noise_px: f64,
}

impl LensPrior {
    /// A camera (webcam) of `size` pixels with this horizontal field of view: centred
    /// principal point, focal length to ±30 %.
    pub fn camera(size: (u32, u32), hfov_degrees: f64) -> Self {
        let (w, h) = (size.0.max(1) as f64, size.1.max(1) as f64);
        let f = 0.5 * w / (hfov_degrees.to_radians() * 0.5).tan();
        Self {
            lens: Lens { f, cx: w * 0.5, cy: h * 0.5 },
            f_rel_sigma: 0.3,
            cx_sigma: 0.04 * w,
            cy_range: (h * 0.5, h * 0.5),
            cy_sigma: 0.04 * h,
            noise_px: 1.0,
        }
    }

    /// A projector of `size` pixels with this throw ratio (distance / image width) and
    /// vertical lens shift in image heights (0.5: the bottom edge on the lens axis).
    pub fn projector(size: (u32, u32), throw_ratio: f64, lens_shift_v: f64) -> Self {
        let (w, h) = (size.0.max(1) as f64, size.1.max(1) as f64);
        Self {
            lens: Lens { f: throw_ratio * w, cx: w * 0.5, cy: h * (0.5 + lens_shift_v) },
            f_rel_sigma: 0.25,
            cx_sigma: 0.05 * w,
            cy_range: (h * 0.4, h * 1.15),
            cy_sigma: 0.05 * h,
            noise_px: 4.0,
        }
    }
}

/// What the solver estimates besides the pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknowns {
    /// Focal length and principal point (needs points off one plane).
    Lens,
    /// The focal length only; the principal point stays at the prior.
    Focal,
    /// Nothing: the prior lens is taken as it is.
    PoseOnly,
}

/// A solved lens and pose.
#[derive(Clone, Debug, PartialEq)]
pub struct Solution {
    pub lens: Lens,
    /// Device → room rotation (columns: the device's x right, y down, z forward in the room).
    pub rotation: DMat3,
    /// The optical centre in room metres.
    pub position: DVec3,
    /// Reprojection error of each match, in pixels.
    pub residuals_px: Vec<f64>,
    pub rms_px: f64,
    /// What was actually estimated (see [`solve_auto`]).
    pub unknowns: Unknowns,
    /// How well the points pin down the optical centre: one standard deviation, metres.
    pub position_sigma_m: f64,
    /// How well they pin down the focal length: one standard deviation, as a fraction.
    pub focal_sigma_rel: f64,
}

impl Solution {
    /// Where a room point appears in the image (pixels), if in front of the device.
    pub fn project(&self, room: DVec3) -> Option<DVec2> {
        project_px(&self.lens, self.rotation.transpose(), self.position, room)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalibError {
    TooFewPoints {
        have: usize,
        need: usize,
    },
    /// Every room point is on one plane, so the lens itself cannot be measured.
    Coplanar,
    /// The room points (or the image points) lie on one line.
    Collinear,
    /// A point is not a finite number.
    NotFinite,
    /// The points do not fit any camera in front of them.
    Degenerate(String),
}

impl fmt::Display for CalibError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalibError::TooFewPoints { have, need } => write!(f, "{have} points measured; at least {need} are needed"),
            CalibError::Coplanar => write!(
                f,
                "all points are on one plane, so the lens cannot be measured; add points off that plane \
                 (on the floor or a side wall) or keep the lens from the projector's throw ratio"
            ),
            CalibError::Collinear => write!(f, "the points lie on one line; spread them out"),
            CalibError::NotFinite => write!(f, "a point is not a number"),
            CalibError::Degenerate(why) => write!(f, "no camera fits these points ({why})"),
        }
    }
}

impl std::error::Error for CalibError {}

fn v3(p: DVec3) -> Vector3<f64> {
    Vector3::new(p.x, p.y, p.z)
}

fn d3(v: &Vector3<f64>) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

fn m3(m: &Matrix3<f64>) -> DMat3 {
    let col = |c: usize| DVec3::new(m[(0, c)], m[(1, c)], m[(2, c)]);
    DMat3::from_cols(col(0), col(1), col(2))
}

fn n3(m: DMat3) -> Matrix3<f64> {
    Matrix3::from_columns(&[v3(m.x_axis), v3(m.y_axis), v3(m.z_axis)])
}

/// Pixel position of a room point for a lens, a room → device rotation and an optical centre.
fn project_px(lens: &Lens, world_to_cam: DMat3, centre: DVec3, room: DVec3) -> Option<DVec2> {
    let c = world_to_cam * (room - centre);
    (c.z > 1e-9).then(|| DVec2::new(lens.f * c.x / c.z + lens.cx, lens.f * c.y / c.z + lens.cy))
}

/// The centroid and the principal axes of a point set: eigenvalues of the scatter matrix in
/// decreasing order with their unit eigenvectors.
fn principal_axes(points: &[DVec3]) -> (DVec3, [f64; 3], [DVec3; 3]) {
    let n = points.len().max(1) as f64;
    let c = points.iter().copied().sum::<DVec3>() / n;
    let mut s = Matrix3::zeros();
    for p in points {
        let d = v3(*p - c);
        s += d * d.transpose();
    }
    let eig = nalgebra::SymmetricEigen::new(s / n);
    let mut order = [0usize, 1, 2];
    order.sort_by(|a, b| eig.eigenvalues[*b].total_cmp(&eig.eigenvalues[*a]));
    let values = order.map(|i| eig.eigenvalues[i].max(0.0));
    let e = &eig.eigenvectors;
    let vectors = order.map(|i| DVec3::new(e[(0, i)], e[(1, i)], e[(2, i)]).normalize_or(DVec3::Z));
    (c, values, vectors)
}

/// How flat and how thin a point set is: (spread off its best plane, spread off its best
/// line), each as a fraction of the spread along its main direction. 0 is perfectly flat or
/// straight.
pub fn coplanarity(points: &[DVec3]) -> (f64, f64) {
    let (_, l, _) = principal_axes(points);
    if l[0] <= 1e-18 {
        return (0.0, 0.0);
    }
    ((l[2] / l[0]).sqrt(), (l[1] / l[0]).sqrt())
}

/// A plane `dot(normal, p) = d` with the points' RMS distance from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: DVec3,
    pub d: f64,
    pub rms: f64,
}

impl Plane {
    pub fn distance(&self, p: DVec3) -> f64 {
        self.normal.dot(p) - self.d
    }

    /// The point of the plane closest to `p`.
    pub fn project(&self, p: DVec3) -> DVec3 {
        p - self.normal * self.distance(p)
    }
}

/// The least-squares plane through 3 or more points (`None` if they lie on one line).
pub fn fit_plane(points: &[DVec3]) -> Option<Plane> {
    if points.len() < 3 || points.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let (c, l, v) = principal_axes(points);
    if l[0] <= 1e-18 || (l[1] / l[0]).sqrt() < COLLINEAR_RATIO {
        return None;
    }
    let normal = v[2];
    Some(Plane { normal, d: normal.dot(c), rms: l[2].sqrt() })
}

/// A similarity that moves points to their centroid and scales them to an average distance of
/// `target` (Hartley normalisation). Returns (scale, centroid).
fn normaliser<const N: usize>(points: impl Iterator<Item = [f64; N]> + Clone, target: f64) -> (f64, [f64; N]) {
    let n = points.clone().count().max(1) as f64;
    let mut c = [0.0; N];
    for p in points.clone() {
        for i in 0..N {
            c[i] += p[i] / n;
        }
    }
    let mean = points.map(|p| (0..N).map(|i| (p[i] - c[i]).powi(2)).sum::<f64>().sqrt()).sum::<f64>() / n;
    (if mean > 1e-15 { target / mean } else { 1.0 }, c)
}

/// The unit vector `x` minimising `|A x|` (the right singular vector of the smallest singular
/// value). Rows are padded with zeros when there are fewer rows than columns.
fn null_vector(mut a: DMatrix<f64>) -> Option<Vec<f64>> {
    let cols = a.ncols();
    if a.nrows() < cols {
        let rows = a.nrows();
        a = a.resize_vertically(cols, 0.0);
        debug_assert!(rows < cols);
    }
    let svd = a.svd(false, true);
    let v_t = svd.v_t?;
    let i =
        (0..svd.singular_values.len()).min_by(|x, y| svd.singular_values[*x].total_cmp(&svd.singular_values[*y]))?;
    let v: Vec<f64> = v_t.row(i).iter().copied().collect();
    v.iter().all(|x| x.is_finite()).then_some(v)
}

fn check_points(matches: &[Match], need: usize) -> Result<(), CalibError> {
    if matches.len() < need {
        return Err(CalibError::TooFewPoints { have: matches.len(), need });
    }
    if matches.iter().any(|m| !m.room.is_finite() || !m.px.is_finite()) {
        return Err(CalibError::NotFinite);
    }
    let room: Vec<DVec3> = matches.iter().map(|m| m.room).collect();
    let image: Vec<DVec3> = matches.iter().map(|m| m.px.extend(0.0)).collect();
    if coplanarity(&room).1 < COLLINEAR_RATIO || coplanarity(&image).1 < COLLINEAR_RATIO {
        return Err(CalibError::Collinear);
    }
    Ok(())
}

/// The 3×4 projection matrix `P` with `px ~ P · (room, 1)` from 6 or more matches whose room
/// points are not all on one plane (normalised DLT). Rows of the result are rows of `P`.
pub fn dlt(matches: &[Match]) -> Result<[[f64; 4]; 3], CalibError> {
    check_points(matches, MIN_POINTS)?;
    let room: Vec<DVec3> = matches.iter().map(|m| m.room).collect();
    if coplanarity(&room).0 < COPLANAR_RATIO {
        return Err(CalibError::Coplanar);
    }
    let (s2, c2) = normaliser(matches.iter().map(|m| [m.px.x, m.px.y]), std::f64::consts::SQRT_2);
    let (s3, c3) = normaliser(matches.iter().map(|m| m.room.to_array()), 3f64.sqrt());
    let mut a = DMatrix::zeros(2 * matches.len(), 12);
    for (i, m) in matches.iter().enumerate() {
        let x = [(m.room.x - c3[0]) * s3, (m.room.y - c3[1]) * s3, (m.room.z - c3[2]) * s3, 1.0];
        let (u, v) = ((m.px.x - c2[0]) * s2, (m.px.y - c2[1]) * s2);
        for k in 0..4 {
            a[(2 * i, k)] = x[k];
            a[(2 * i, 8 + k)] = -u * x[k];
            a[(2 * i + 1, 4 + k)] = x[k];
            a[(2 * i + 1, 8 + k)] = -v * x[k];
        }
    }
    let h = null_vector(a).ok_or_else(|| CalibError::Degenerate("the linear solve failed".into()))?;
    let pn = nalgebra::Matrix3x4::from_row_slice(&h);
    // Undo the normalisations: P = T2⁻¹ · Pn · T3.
    let t2_inv = Matrix3::new(1.0 / s2, 0.0, c2[0], 0.0, 1.0 / s2, c2[1], 0.0, 0.0, 1.0);
    let mut t3 = nalgebra::Matrix4::identity() * s3;
    t3[(3, 3)] = 1.0;
    for k in 0..3 {
        t3[(k, 3)] = -s3 * c3[k];
    }
    let p = t2_inv * pn * t3;
    Ok(std::array::from_fn(|r| std::array::from_fn(|c| p[(r, c)])))
}

/// RQ decomposition of a 3×3 matrix: `m = k · r` with `k` upper triangular (positive diagonal)
/// and `r` orthogonal.
fn rq(m: Matrix3<f64>) -> (Matrix3<f64>, Matrix3<f64>) {
    let flip = Matrix3::new(0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0);
    let qr = (flip * m).transpose().qr();
    let mut k = flip * qr.r().transpose() * flip;
    let mut r = flip * qr.q().transpose();
    for i in 0..3 {
        if k[(i, i)] < 0.0 {
            for row in 0..3 {
                k[(row, i)] = -k[(row, i)];
            }
            for col in 0..3 {
                r[(i, col)] = -r[(i, col)];
            }
        }
    }
    (k, r)
}

/// The lens, device → room rotation and optical centre of a projection matrix (square pixels:
/// the two focal lengths are averaged and any skew dropped).
pub fn decompose(p: &[[f64; 4]; 3]) -> Result<(Lens, DMat3, DVec3), CalibError> {
    let mut pm = nalgebra::Matrix3x4::from_fn(|r, c| p[r][c]);
    let mut m: Matrix3<f64> = pm.fixed_view::<3, 3>(0, 0).into();
    if m.determinant() < 0.0 {
        pm = -pm;
        m = -m;
    }
    if m.determinant().abs() < 1e-18 {
        return Err(CalibError::Degenerate("the projection matrix is singular".into()));
    }
    let (k, r) = rq(m);
    let t = k.try_inverse().ok_or_else(|| CalibError::Degenerate("the lens matrix is singular".into()))?
        * Vector3::new(pm[(0, 3)], pm[(1, 3)], pm[(2, 3)]);
    let k = k / k[(2, 2)];
    let lens = Lens { f: 0.5 * (k[(0, 0)] + k[(1, 1)]), cx: k[(0, 2)], cy: k[(1, 2)] };
    let centre = -(r.transpose() * t);
    Ok((lens, m3(&r.transpose()), d3(&centre)))
}

/// Normalised image coordinates of a pixel for a lens.
fn normalised(lens: &Lens, px: DVec2) -> DVec2 {
    DVec2::new((px.x - lens.cx) / lens.f, (px.y - lens.cy) / lens.f)
}

/// The nearest rotation to `m` (orthogonal, determinant +1).
fn nearest_rotation(m: Matrix3<f64>) -> Matrix3<f64> {
    let svd = m.svd(true, true);
    let (u, v_t) = (svd.u.unwrap_or_else(Matrix3::identity), svd.v_t.unwrap_or_else(Matrix3::identity));
    let mut r = u * v_t;
    if r.determinant() < 0.0 {
        let mut d = Matrix3::identity();
        d[(2, 2)] = -1.0;
        r = u * d * v_t;
    }
    r
}

/// With exactly four points, true if three of them are (nearly) on one line: no homography.
fn three_on_a_line(p: &[DVec2]) -> bool {
    if p.len() != 4 {
        return false;
    }
    let lo = p.iter().copied().fold(DVec2::splat(f64::MAX), DVec2::min);
    let hi = p.iter().copied().fold(DVec2::splat(f64::MIN), DVec2::max);
    let tiny = 1e-6 * (hi - lo).max_element().powi(2);
    [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]]
        .iter()
        .any(|&[a, b, c]| (p[b] - p[a]).perp_dot(p[c] - p[a]).abs() < tiny)
}

/// A plane-to-plane homography `dst ~ H · (src, 1)` from 4 or more point pairs (normalised DLT,
/// least squares). `None` when three of the points are on one line or the solve fails.
pub fn homography(src: &[DVec2], dst: &[DVec2]) -> Option<DMat3> {
    if src.len() < 4 || src.len() != dst.len() || src.iter().chain(dst).any(|p| !p.is_finite()) {
        return None;
    }
    let flat = |p: &[DVec2]| -> Vec<DVec3> { p.iter().map(|q| q.extend(0.0)).collect() };
    if coplanarity(&flat(src)).1 < COLLINEAR_RATIO || coplanarity(&flat(dst)).1 < COLLINEAR_RATIO {
        return None;
    }
    if three_on_a_line(src) || three_on_a_line(dst) {
        return None;
    }
    let (ss, cs) = normaliser(src.iter().map(|p| [p.x, p.y]), std::f64::consts::SQRT_2);
    let (sd, cd) = normaliser(dst.iter().map(|p| [p.x, p.y]), std::f64::consts::SQRT_2);
    let mut a = DMatrix::zeros(2 * src.len(), 9);
    for (i, (s, d)) in src.iter().zip(dst).enumerate() {
        let x = [(s.x - cs[0]) * ss, (s.y - cs[1]) * ss, 1.0];
        let (u, v) = ((d.x - cd[0]) * sd, (d.y - cd[1]) * sd);
        for k in 0..3 {
            a[(2 * i, k)] = x[k];
            a[(2 * i, 6 + k)] = -u * x[k];
            a[(2 * i + 1, 3 + k)] = x[k];
            a[(2 * i + 1, 6 + k)] = -v * x[k];
        }
    }
    let h = null_vector(a)?;
    let hn = Matrix3::from_row_slice(&h);
    let ts = Matrix3::new(ss, 0.0, -ss * cs[0], 0.0, ss, -ss * cs[1], 0.0, 0.0, 1.0);
    let td_inv = Matrix3::new(1.0 / sd, 0.0, cd[0], 0.0, 1.0 / sd, cd[1], 0.0, 0.0, 1.0);
    let mut hm = td_inv * hn * ts;
    if hm[(2, 2)].abs() > 1e-15 {
        hm /= hm[(2, 2)];
    }
    let out = m3(&hm);
    out.is_finite().then_some(out)
}

/// A pose (room → device rotation and optical centre) for a known lens: planar homography
/// decomposition for points on one plane (4 or more), linear DLT on normalised coordinates
/// otherwise (6 or more).
fn pose_for_lens(matches: &[Match], lens: &Lens, coplanar: bool) -> Option<(Matrix3<f64>, Vector3<f64>)> {
    let image: Vec<DVec2> = matches.iter().map(|m| normalised(lens, m.px)).collect();
    if coplanar {
        let room: Vec<DVec3> = matches.iter().map(|m| m.room).collect();
        let (o, _, axes) = principal_axes(&room);
        let (e1, e2) = (axes[0], axes[1]);
        let n = e1.cross(e2).normalize();
        let plane: Vec<DVec2> = room.iter().map(|p| DVec2::new((*p - o).dot(e1), (*p - o).dot(e2))).collect();
        let h = n3(homography(&plane, &image)?);
        let (h1, h2, h3) = (h.column(0).into_owned(), h.column(1).into_owned(), h.column(2).into_owned());
        let s = 0.5 * (h1.norm() + h2.norm());
        if s < 1e-15 {
            return None;
        }
        let sign = if h3.z < 0.0 { -1.0 } else { 1.0 };
        let (r1, r2, t) = (h1 * sign / s, h2 * sign / s, h3 * sign / s);
        let rp = nearest_rotation(Matrix3::from_columns(&[r1, r2, r1.cross(&r2)]));
        let e = Matrix3::from_columns(&[v3(e1), v3(e2), v3(n)]);
        let r_wc = rp * e.transpose();
        let t_wc = t - r_wc * v3(o);
        return Some((r_wc, -(r_wc.transpose() * t_wc)));
    }
    let normalised: Vec<Match> = matches.iter().zip(&image).map(|(m, x)| Match { room: m.room, px: *x }).collect();
    let p = dlt(&normalised).ok()?;
    let pm = nalgebra::Matrix3x4::from_fn(|r, c| p[r][c]);
    let mut m: Matrix3<f64> = pm.fixed_view::<3, 3>(0, 0).into();
    let mut t = Vector3::new(pm[(0, 3)], pm[(1, 3)], pm[(2, 3)]);
    if m.determinant() < 0.0 {
        m = -m;
        t = -t;
    }
    let scale = m.determinant().cbrt();
    if scale.abs() < 1e-15 {
        return None;
    }
    let r_wc = nearest_rotation(m / scale);
    let t_wc = t / scale;
    Some((r_wc, -(r_wc.transpose() * t_wc)))
}

#[path = "calib_refine.rs"]
mod refine;

pub use refine::{rotation_error_degrees, solve_auto, solve_pinhole, solve_plane};

#[cfg(test)]
#[path = "calib_tests.rs"]
mod tests;
