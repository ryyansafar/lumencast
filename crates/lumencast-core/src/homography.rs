//! Planar perspective homography (3x3, projective) from four point correspondences.
//!
//! Points are row vectors `(x, y, 1)`; `H * p` followed by the perspective divide maps a
//! source point to a destination point. All math is done in f64 on the CPU; the GPU only
//! receives the final f32 matrix.

use glam::{DMat3, DVec2, DVec3, Mat3, Mat4};

/// Content texture corners in TL, TR, BR, BL order (y down, like texture coordinates).
pub const UNIT_SQUARE: [DVec2; 4] =
    [DVec2::new(0.0, 0.0), DVec2::new(1.0, 0.0), DVec2::new(1.0, 1.0), DVec2::new(0.0, 1.0)];

const EPS: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography(pub DMat3);

impl Homography {
    pub const IDENTITY: Self = Self(DMat3::IDENTITY);

    /// Solves the 8x8 DLT system (with h22 = 1) mapping `src[i]` to `dst[i]`.
    /// Returns `None` if either quad has three collinear corners (no valid homography).
    pub fn from_points(src: &[DVec2; 4], dst: &[DVec2; 4]) -> Option<Self> {
        if is_degenerate(src) || is_degenerate(dst) {
            return None;
        }
        let mut a = [[0.0f64; 9]; 8];
        for (i, (s, d)) in src.iter().zip(dst).enumerate() {
            a[2 * i] = [s.x, s.y, 1.0, 0.0, 0.0, 0.0, -d.x * s.x, -d.x * s.y, d.x];
            a[2 * i + 1] = [0.0, 0.0, 0.0, s.x, s.y, 1.0, -d.y * s.x, -d.y * s.y, d.y];
        }
        let h = solve8(a)?;
        Some(Self(DMat3::from_cols(
            DVec3::new(h[0], h[3], h[6]),
            DVec3::new(h[1], h[4], h[7]),
            DVec3::new(h[2], h[5], 1.0),
        )))
    }

    /// Maps a point, including the perspective divide. `None` on the line at infinity.
    pub fn apply(&self, p: DVec2) -> Option<DVec2> {
        let q = self.0 * p.extend(1.0);
        (q.z.abs() > EPS).then(|| q.truncate() / q.z)
    }

    pub fn inverse(&self) -> Option<Self> {
        (self.0.determinant().abs() > EPS).then(|| Self(self.0.inverse()))
    }

    /// A homography is only defined up to scale; flip the sign so that the homogeneous
    /// `w` is positive at `p`. The shader then rejects `w <= 0` (points "behind" the quad).
    pub fn oriented_at(self, p: DVec2) -> Self {
        if (self.0 * p.extend(1.0)).z < 0.0 {
            Self(self.0 * -1.0)
        } else {
            self
        }
    }

    /// Column-major mat4 for a WGSL uniform (mat3x3 has awkward padding, mat4 does not).
    pub fn to_gpu(self) -> [[f32; 4]; 4] {
        let m = Mat3::from_cols_array(&self.0.to_cols_array().map(|v| v as f32));
        Mat4::from_mat3(m).to_cols_array_2d()
    }
}

fn is_degenerate(p: &[DVec2; 4]) -> bool {
    const TRIPLES: [[usize; 3]; 4] = [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]];
    TRIPLES.iter().any(|&[a, b, c]| (p[b] - p[a]).perp_dot(p[c] - p[a]).abs() < 1e-9)
}

/// Gauss-Jordan elimination with partial pivoting on an 8x9 augmented matrix.
fn solve8(mut a: [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let pivot = (col..8).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < EPS {
            return None;
        }
        a.swap(col, pivot);
        let pivot_row = a[col];
        for (r, row) in a.iter_mut().enumerate() {
            let f = row[col] / pivot_row[col];
            if r == col || f == 0.0 {
                continue;
            }
            for (x, p) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                *x -= f * p;
            }
        }
    }
    Some(std::array::from_fn(|i| a[i][8] / a[i][i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 1e-9;

    fn approx(a: DVec2, b: DVec2) -> bool {
        (a - b).length() < TOL
    }

    fn quad() -> [DVec2; 4] {
        [DVec2::new(0.21, 0.08), DVec2::new(0.83, 0.17), DVec2::new(0.95, 0.88), DVec2::new(0.04, 0.97)]
    }

    #[test]
    fn identity_when_src_equals_dst() {
        let h = Homography::from_points(&UNIT_SQUARE, &UNIT_SQUARE).unwrap();
        assert!(h.0.abs_diff_eq(Homography::IDENTITY.0, TOL), "{h:?}");
    }

    #[test]
    fn known_affine_mapping() {
        // unit square -> scale 2, translate (3, 4)
        let dst = UNIT_SQUARE.map(|p| p * 2.0 + DVec2::new(3.0, 4.0));
        let h = Homography::from_points(&UNIT_SQUARE, &dst).unwrap();
        let expected =
            DMat3::from_cols(DVec3::new(2.0, 0.0, 0.0), DVec3::new(0.0, 2.0, 0.0), DVec3::new(3.0, 4.0, 1.0));
        assert!(h.0.abs_diff_eq(expected, TOL), "{h:?}");
        assert!(approx(h.apply(DVec2::splat(0.5)).unwrap(), DVec2::new(4.0, 5.0)));
    }

    #[test]
    fn known_perspective_mapping_is_not_affine() {
        // Square -> symmetric trapezoid. A projective map sends the square's centre to the
        // intersection of the trapezoid's diagonals, (0.5, 2/3); an affine split would give 0.5.
        let dst = [DVec2::new(0.0, 0.0), DVec2::new(1.0, 0.0), DVec2::new(0.75, 1.0), DVec2::new(0.25, 1.0)];
        let h = Homography::from_points(&UNIT_SQUARE, &dst).unwrap();
        let c = h.apply(DVec2::splat(0.5)).unwrap();
        assert!(approx(c, DVec2::new(0.5, 2.0 / 3.0)), "{c:?}");
    }

    #[test]
    fn maps_all_four_corners_exactly() {
        let dst = quad();
        let h = Homography::from_points(&UNIT_SQUARE, &dst).unwrap();
        for (s, d) in UNIT_SQUARE.iter().zip(&dst) {
            assert!(approx(h.apply(*s).unwrap(), *d));
        }
    }

    #[test]
    fn round_trip_through_inverse() {
        let h = Homography::from_points(&UNIT_SQUARE, &quad()).unwrap();
        let inv = h.inverse().unwrap();
        for i in 0..=10 {
            for j in 0..=10 {
                let p = DVec2::new(i as f64 / 10.0, j as f64 / 10.0);
                let back = inv.apply(h.apply(p).unwrap()).unwrap();
                assert!(approx(p, back), "{p:?} -> {back:?}");
            }
        }
    }

    #[test]
    fn reversed_solve_matches_inverse() {
        let forward = Homography::from_points(&UNIT_SQUARE, &quad()).unwrap();
        let backward = Homography::from_points(&quad(), &UNIT_SQUARE).unwrap();
        let p = DVec2::new(0.5, 0.4);
        assert!(approx(backward.apply(p).unwrap(), forward.inverse().unwrap().apply(p).unwrap()));
    }

    #[test]
    fn degenerate_quad_is_rejected() {
        let collinear = [DVec2::new(0.0, 0.0), DVec2::new(0.5, 0.5), DVec2::new(1.0, 1.0), DVec2::new(0.0, 1.0)];
        assert!(Homography::from_points(&UNIT_SQUARE, &collinear).is_none());
        assert!(Homography::from_points(&collinear, &UNIT_SQUARE).is_none());
    }

    #[test]
    fn orientation_makes_w_positive() {
        let h = Homography(DMat3::IDENTITY * -1.0).oriented_at(DVec2::splat(0.5));
        assert!((h.0 * DVec3::new(0.5, 0.5, 1.0)).z > 0.0);
    }

    #[test]
    fn gpu_matrix_matches_cpu_mapping() {
        let h = Homography::from_points(&quad(), &UNIT_SQUARE).unwrap();
        let m = Mat4::from_cols_array_2d(&h.to_gpu());
        let p = DVec2::new(0.6, 0.5);
        let q = m * glam::Vec4::new(p.x as f32, p.y as f32, 1.0, 0.0);
        let gpu = DVec2::new((q.x / q.z) as f64, (q.y / q.z) as f64);
        assert!((gpu - h.apply(p).unwrap()).length() < 1e-5);
    }
}
