//! Mask cleanup: small islands and holes, temporal smoothing, feathering, guided upsampling,
//! mirroring. Grids are `f32` alpha 0..1, row-major, top row first.

use crate::resize::{luma, resize};

/// Removes person islands smaller than `min_area` (fraction of the grid) and fills enclosed
/// background holes smaller than `max_hole`; a pixel is person from `threshold`. `0` turns either
/// off. 4-connected.
pub(crate) fn cleanup(
    alpha: &mut [f32],
    w: u32,
    h: u32,
    threshold: f32,
    min_area: f32,
    max_hole: f32,
    s: &mut Scratch,
) {
    let n = alpha.len();
    let (w, h) = (w as usize, h as usize);
    debug_assert_eq!(n, w * h);
    for (person, limit) in [(true, min_area), (false, max_hole)] {
        let limit = (limit * n as f32) as usize;
        if limit == 0 {
            continue;
        }
        s.seen.clear();
        s.seen.resize(n, false);
        for start in 0..n {
            if s.seen[start] || (alpha[start] >= threshold) != person {
                continue;
            }
            // Flood the component, remembering its pixels and whether it touches the border.
            s.pixels.clear();
            s.pixels.push(start as u32);
            s.seen[start] = true;
            let (mut i, mut border) = (0, false);
            while i < s.pixels.len() {
                let p = s.pixels[i] as usize;
                i += 1;
                let (x, y) = (p % w, p / w);
                border |= x == 0 || y == 0 || x == w - 1 || y == h - 1;
                let mut visit = |q: usize| {
                    if !s.seen[q] && (alpha[q] >= threshold) == person {
                        s.seen[q] = true;
                        s.pixels.push(q as u32);
                    }
                };
                if x > 0 {
                    visit(p - 1);
                }
                if x + 1 < w {
                    visit(p + 1);
                }
                if y > 0 {
                    visit(p - w);
                }
                if y + 1 < h {
                    visit(p + w);
                }
            }
            if s.pixels.len() < limit && (person || !border) {
                let v = if person { 0.0 } else { 1.0 };
                for &p in &s.pixels {
                    alpha[p as usize] = v;
                }
            }
        }
    }
}

/// Reused buffers.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    seen: Vec<bool>,
    pixels: Vec<u32>,
    a: Vec<f32>,
    b: Vec<f32>,
    c: Vec<f32>,
    d: Vec<f32>,
    rows: Vec<f32>,
}

/// Motion-aware exponential smoothing of a grid over time.
#[derive(Debug, Default)]
pub(crate) struct Temporal {
    prev: Vec<f32>,
}

impl Temporal {
    /// Smooths `alpha` in place against the previous frame and writes the change into `delta`;
    /// returns the mean absolute change. The first frame (or a new size) passes unchanged.
    pub fn apply(&mut self, alpha: &mut [f32], smoothing: f32, motion_threshold: f32, delta: &mut Vec<f32>) -> f32 {
        delta.clear();
        if self.prev.len() != alpha.len() {
            self.prev = alpha.to_vec();
            delta.resize(alpha.len(), 0.0);
            return 0.0;
        }
        let still = 1.0 - smoothing;
        let mut total = 0.0;
        for (a, p) in alpha.iter_mut().zip(&mut self.prev) {
            let d = *a - *p;
            let k = still + smoothing * (d.abs() / motion_threshold).min(1.0);
            let step = k * d;
            *p += step;
            *a = *p;
            delta.push(step);
            total += step.abs();
        }
        total / alpha.len().max(1) as f32
    }

    pub fn reset(&mut self) {
        self.prev.clear();
    }
}

/// Mean over a `(2r+1)²` window, the window cut at the edges (the mean of what is inside).
/// Sliding sums, row by row (cache-friendly), O(1) per pixel whatever the radius.
pub(crate) fn box_mean(src: &[f32], w: usize, h: usize, r: usize, tmp: &mut Vec<f32>, out: &mut Vec<f32>) {
    tmp.clear();
    tmp.resize(w * h, 0.0);
    for (row, o) in src.chunks_exact(w).zip(tmp.chunks_exact_mut(w)) {
        let (mut sum, mut lo, mut hi) = (0.0f32, 0, 0);
        for (x, o) in o.iter_mut().enumerate() {
            let (nlo, nhi) = (x.saturating_sub(r), (x + r + 1).min(w));
            while hi < nhi {
                sum += row[hi];
                hi += 1;
            }
            while lo < nlo {
                sum -= row[lo];
                lo += 1;
            }
            *o = sum / (hi - lo) as f32;
        }
    }
    out.clear();
    out.resize(w * h, 0.0);
    let mut acc = vec![0.0f32; w];
    let (mut lo, mut hi) = (0, 0);
    for (y, o) in out.chunks_exact_mut(w).enumerate() {
        let (nlo, nhi) = (y.saturating_sub(r), (y + r + 1).min(h));
        while hi < nhi {
            acc.iter_mut().zip(&tmp[hi * w..][..w]).for_each(|(a, v)| *a += v);
            hi += 1;
        }
        while lo < nlo {
            acc.iter_mut().zip(&tmp[lo * w..][..w]).for_each(|(a, v)| *a -= v);
            lo += 1;
        }
        let k = 1.0 / (hi - lo) as f32;
        o.iter_mut().zip(&acc).for_each(|(o, a)| *o = a * k);
    }
}

/// Feathers a grid in place: two box blurs of radius `r` (close to a Gaussian).
pub(crate) fn feather(grid: &mut Vec<f32>, w: u32, h: u32, r: u32, s: &mut Scratch) {
    if r == 0 {
        return;
    }
    let (w, h, r) = (w as usize, h as usize, r as usize);
    for _ in 0..2 {
        box_mean(grid, w, h, r, &mut s.a, &mut s.b);
        std::mem::swap(grid, &mut s.b);
    }
}

/// Fast guided filter (He & Sun, 2015), the low-resolution half: fits
/// `alpha ≈ a * brightness + b` in `(2r+1)²` windows of the grid and leaves the window-averaged
/// `a` and `b` in `s.c` and `s.d`; [`enlarge`] applies them to the full-resolution brightness, so
/// edges follow the camera picture.
pub(crate) fn guided_coefficients(
    alpha: &[f32],
    guide: &[f32],
    (lw, lh): (u32, u32),
    radius: u32,
    eps: f32,
    s: &mut Scratch,
) {
    let (w, h, r) = (lw as usize, lh as usize, radius as usize);
    let mut mean_i = Vec::new();
    let mut mean_p = Vec::new();
    let mut mean_ip = Vec::new();
    let mut mean_ii = Vec::new();
    box_mean(guide, w, h, r, &mut s.a, &mut mean_i);
    box_mean(alpha, w, h, r, &mut s.a, &mut mean_p);
    s.c.clear();
    s.c.extend(guide.iter().zip(alpha).map(|(i, p)| i * p));
    box_mean(&s.c, w, h, r, &mut s.a, &mut mean_ip);
    s.c.clear();
    s.c.extend(guide.iter().map(|i| i * i));
    box_mean(&s.c, w, h, r, &mut s.a, &mut mean_ii);
    s.c.clear();
    s.d.clear();
    for k in 0..w * h {
        let a = (mean_ip[k] - mean_i[k] * mean_p[k]) / (mean_ii[k] - mean_i[k] * mean_i[k] + eps);
        s.c.push(a);
        s.d.push(mean_p[k] - a * mean_i[k]);
    }
    box_mean(&s.c, w, h, r, &mut s.a, &mut mean_i);
    box_mean(&s.d, w, h, r, &mut s.a, &mut mean_p);
    s.c = mean_i;
    s.d = mean_p;
}

/// Bilinear sample positions along one axis when enlarging `from` to `to`: (first, second,
/// weight of the second) per output pixel, pixel centres aligned.
fn lerp_taps(from: u32, to: u32) -> Vec<(u32, u32, f32)> {
    let scale = from as f32 / to as f32;
    let last = from.saturating_sub(1) as f32;
    (0..to)
        .map(|i| {
            let c = ((i as f32 + 0.5) * scale - 0.5).clamp(0.0, last);
            let f = c.floor();
            (f as u32, (f as u32 + 1).min(last as u32), c - f)
        })
        .collect()
}

/// Enlarges a grid bilinearly into 0..255 alpha. With `guided` (`b` and the camera picture
/// it was fitted to), `a` and `b` are the guided filter's coefficients from
/// [`guided_coefficients`] and the result is `a * brightness + b` per camera pixel.
pub(crate) fn enlarge(
    a: &[f32],
    guided: Option<(&[f32], &[u8])>,
    from: (u32, u32),
    to: (u32, u32),
    s: &mut Scratch,
    out: &mut Vec<u8>,
) {
    let (xs, ys) = (lerp_taps(from.0, to.0), lerp_taps(from.1, to.1));
    let lw = from.0 as usize;
    out.clear();
    out.reserve(to.0 as usize * to.1 as usize);
    s.rows.resize(lw * 2, 0.0);
    let (row_a, row_b) = s.rows.split_at_mut(lw);
    for (y, &(y0, y1, fy)) in ys.iter().enumerate() {
        let (r0, r1) = (y0 as usize * lw, y1 as usize * lw);
        for x in 0..lw {
            row_a[x] = a[r0 + x] + (a[r1 + x] - a[r0 + x]) * fy;
        }
        match guided {
            None => out.extend(xs.iter().map(|&(x0, x1, fx)| {
                let v = row_a[x0 as usize] + (row_a[x1 as usize] - row_a[x0 as usize]) * fx;
                (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8
            })),
            Some((b, rgba)) => {
                for x in 0..lw {
                    row_b[x] = b[r0 + x] + (b[r1 + x] - b[r0 + x]) * fy;
                }
                let line = &rgba[y * to.0 as usize * 4..][..to.0 as usize * 4];
                out.extend(xs.iter().zip(line.as_chunks::<4>().0).map(|(&(x0, x1, fx), px)| {
                    let (x0, x1) = (x0 as usize, x1 as usize);
                    let va = row_a[x0] + (row_a[x1] - row_a[x0]) * fx;
                    let vb = row_b[x0] + (row_b[x1] - row_b[x0]) * fx;
                    let i = luma(f32::from(px[0]), f32::from(px[1]), f32::from(px[2])) * (1.0 / 255.0);
                    ((va * i + vb) * 255.0 + 0.5).clamp(0.0, 255.0) as u8
                }));
            }
        }
    }
}

/// [`guided_coefficients`] then [`enlarge`]: `alpha` (with `guide`, its picture's brightness at
/// the same size) enlarged to the camera picture `rgba` of size `to`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn guided_enlarge(
    alpha: &[f32],
    guide: &[f32],
    from: (u32, u32),
    rgba: &[u8],
    to: (u32, u32),
    radius: u32,
    eps: f32,
    s: &mut Scratch,
    out: &mut Vec<u8>,
) {
    guided_coefficients(alpha, guide, from, radius, eps, s);
    let (a, b) = (std::mem::take(&mut s.c), std::mem::take(&mut s.d));
    enlarge(&a, Some((&b, rgba)), from, to, s, out);
    (s.c, s.d) = (a, b);
}

/// Area-average shrink (or copy) into 0..255 alpha.
pub(crate) fn shrink(src: &[f32], from: (u32, u32), to: (u32, u32), s: &mut Scratch, out: &mut Vec<u8>) {
    let mut grid = std::mem::take(&mut s.c);
    resize(src, from.0, from.1, to.0, to.1, &mut s.rows, &mut grid);
    quantize(&grid, out);
    s.c = grid;
}

/// 0..1 → 0..255.
pub(crate) fn quantize(src: &[f32], out: &mut Vec<u8>) {
    out.clear();
    out.extend(src.iter().map(|a| (a * 255.0 + 0.5).clamp(0.0, 255.0) as u8));
}

/// Flips each row of a `w`-wide grid.
pub(crate) fn mirror<T>(grid: &mut [T], w: usize) {
    for row in grid.chunks_exact_mut(w.max(1)) {
        row.reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(w: usize, rows: &[&str]) -> Vec<f32> {
        let v: Vec<f32> = rows.iter().flat_map(|r| r.chars().map(|c| if c == '#' { 1.0 } else { 0.0 })).collect();
        assert_eq!(v.len(), w * rows.len());
        v
    }

    #[test]
    fn removes_specks_and_fills_enclosed_holes_only() {
        let rows = [
            "#.......", //
            "...####.", //
            "...#..#.", //
            "...####.", //
            "........", //
        ];
        let mut a = grid(8, &rows);
        let mut s = Scratch::default();
        // Islands under 2/40 go (the corner speck), holes under 3/40 are filled.
        cleanup(&mut a, 8, 5, 0.5, 2.0 / 40.0, 3.0 / 40.0, &mut s);
        let want = grid(8, &["........", "...####.", "...####.", "...####.", "........"]);
        assert_eq!(a, want);
        // A background region touching the border is never a hole; off means off.
        let mut b = grid(8, &["###.####", "#......#", "########"]);
        let before = b.clone();
        cleanup(&mut b, 8, 3, 0.5, 0.0, 0.9, &mut s);
        assert_eq!(b, before);
        cleanup(&mut b, 8, 3, 0.5, 0.0, 0.0, &mut s);
        assert_eq!(b, before);
    }

    #[test]
    fn smoothing_damps_flicker_but_follows_motion() {
        let mut t = Temporal::default();
        let mut delta = Vec::new();
        let mut a = vec![0.0, 0.0];
        assert_eq!(t.apply(&mut a, 0.6, 0.25, &mut delta), 0.0, "the first frame passes");
        // A small change (flicker) is damped; a big one (a limb moving in) passes at once.
        let mut a = vec![0.1, 1.0];
        let energy = t.apply(&mut a, 0.6, 0.25, &mut delta);
        assert!(a[0] > 0.0 && a[0] < 0.08, "{a:?}");
        assert_eq!(a[1], 1.0);
        assert_eq!(delta, a, "the change from zero");
        assert!((energy - (a[0] + a[1]) / 2.0).abs() < 1e-6);
        // Off: the new value as is.
        let mut b = vec![0.5, 0.5];
        t.apply(&mut b, 0.0, 0.25, &mut delta);
        assert_eq!(b, vec![0.5, 0.5]);
        t.reset();
        let mut c = vec![0.9, 0.9];
        t.apply(&mut c, 0.9, 0.25, &mut delta);
        assert_eq!(c, vec![0.9, 0.9], "after a reset the next frame passes");
    }

    #[test]
    fn box_mean_and_feather_keep_the_average() {
        let mut g = grid(6, &["......", "..##..", "..##..", "......"]);
        let (mut tmp, mut out) = (Vec::new(), Vec::new());
        box_mean(&g, 6, 4, 1, &mut tmp, &mut out);
        assert!((out[6 + 2] - 4.0 / 9.0).abs() < 1e-6);
        assert!((out[0] - 0.0).abs() < 1e-6);
        let mut s = Scratch::default();
        feather(&mut g, 6, 4, 1, &mut s);
        assert!(g.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(g[0] > 0.0 && g[6 + 2] < 1.0, "edges are soft now");
        assert!((g[6 + 2] - g[6 + 3]).abs() < 1e-6 && (g[6] - g[6 + 5]).abs() < 1e-6, "symmetric: {g:?}");
    }

    #[test]
    fn guided_upsampling_snaps_to_picture_edges() {
        // A bright square whose edges fall inside low-res pixels: the low-res mask is right but
        // soft at the edges; the full-res picture has the sharp square.
        let (lw, lh, w, h) = (32u32, 32u32, 128u32, 128u32);
        let inside = |x: u32, y: u32| (34..94).contains(&x) && (38..90).contains(&y);
        let truth: Vec<f32> = (0..w * h).map(|i| if inside(i % w, i / w) { 1.0 } else { 0.0 }).collect();
        let rgba: Vec<u8> =
            truth.iter().flat_map(|&t| [(t * 255.0) as u8, (t * 255.0) as u8, (t * 255.0) as u8, 255]).collect();
        let (mut rows, mut guide) = (Vec::new(), Vec::new());
        resize(&truth, w, h, lw, lh, &mut rows, &mut guide);
        let alpha = guide.clone();
        let mut s = Scratch::default();
        let (mut guided, mut plain) = (Vec::new(), Vec::new());
        guided_coefficients(&alpha, &guide, (lw, lh), 2, 1e-3, &mut s);
        let (ca, cb) = (s.c.clone(), s.d.clone());
        enlarge(&ca, Some((&cb, &rgba)), (lw, lh), (w, h), &mut s, &mut guided);
        enlarge(&alpha, None, (lw, lh), (w, h), &mut s, &mut plain);
        let err = |v: &[u8]| -> f32 { v.iter().zip(&truth).map(|(&a, t)| (f32::from(a) / 255.0 - t).abs()).sum() };
        assert!(err(&guided) < 0.25 * err(&plain), "guided {} vs bilinear {}", err(&guided), err(&plain));
        assert_eq!((guided.len(), plain.len()), (128 * 128, 128 * 128));
    }

    #[test]
    fn enlarging_is_bilinear_with_aligned_centres_and_shrinking_averages() {
        let mut s = Scratch::default();
        let mut out = Vec::new();
        enlarge(&[0.0, 1.0], None, (2, 1), (4, 2), &mut s, &mut out);
        assert_eq!(out, vec![0, 64, 191, 255, 0, 64, 191, 255]);
        shrink(&[0.0, 1.0, 1.0, 1.0], (2, 2), (1, 1), &mut s, &mut out);
        assert_eq!(out, vec![191]);
        quantize(&[-1.0, 0.5, 2.0], &mut out);
        assert_eq!(out, vec![0, 128, 255]);
    }

    #[test]
    fn mirrors_rows() {
        let mut g = vec![1, 2, 3, 4, 5, 6];
        mirror(&mut g, 3);
        assert_eq!(g, vec![3, 2, 1, 6, 5, 4]);
    }
}
