//! Mask clean-up on the working grid: 3x3 majority, dilate, erode and box blur, all built on
//! one separable box sum: shifted row slices added together (which LLVM vectorises), then
//! running sums of whole rows. Windows are clipped at the frame edge: erosion does not eat
//! blobs that touch the border and blur does not darken it.

/// Largest supported radius (the config allows at most 16).
const MAX_R: usize = 16;

pub(crate) struct Morph {
    w: usize,
    h: usize,
    /// One source row with `MAX_R` zeros on both sides.
    pad: Vec<u32>,
    /// Horizontal window sums.
    rows: Vec<u32>,
    /// Full window sums.
    sums: Vec<u32>,
    /// Running sum of `rows` lines for the vertical pass.
    acc: Vec<u32>,
    /// Cells in the clipped horizontal window at each x, for the current radius.
    nx: Vec<u32>,
    inv_nx: Vec<f32>,
    /// Blur ping-pong buffer.
    tmp: Vec<u8>,
}

/// Pixels in a `2r + 1` window centred on `i` of a line of `n`, clipped to the line.
fn clipped(i: usize, r: usize, n: usize) -> u32 {
    ((i + r).min(n - 1) - i.saturating_sub(r) + 1) as u32
}

impl Morph {
    pub fn new(w: usize, h: usize) -> Self {
        let n = w * h;
        Self {
            w,
            h,
            pad: vec![0; w + 2 * MAX_R],
            rows: vec![0; n],
            sums: vec![0; n],
            acc: vec![0; w],
            nx: vec![0; w],
            inv_nx: vec![0.0; w],
            tmp: vec![0; n],
        }
    }

    /// `sums[i]` = sum of `src` over the clipped `(2r + 1)^2` window around cell `i`; also
    /// fills `nx` / `inv_nx` for radius `r`.
    fn box_sum(&mut self, src: &[u8], r: usize) {
        let (w, h) = (self.w, self.h);
        let r = r.min(MAX_R);
        for (x, (n, inv)) in self.nx.iter_mut().zip(&mut self.inv_nx).enumerate() {
            *n = clipped(x, r, w);
            *inv = 1.0 / *n as f32;
        }
        for (line, out) in src.chunks_exact(w).zip(self.rows.chunks_exact_mut(w)) {
            for (p, &v) in self.pad[MAX_R..MAX_R + w].iter_mut().zip(line) {
                *p = u32::from(v);
            }
            let first = MAX_R - r;
            out.copy_from_slice(&self.pad[first..first + w]);
            for k in first + 1..=MAX_R + r {
                out.iter_mut().zip(&self.pad[k..k + w]).for_each(|(o, &p)| *o += p);
            }
        }
        self.acc.fill(0);
        for line in self.rows.chunks_exact(w).take(r.min(h - 1) + 1) {
            self.acc.iter_mut().zip(line).for_each(|(a, &v)| *a += v);
        }
        for y in 0..h {
            self.sums[y * w..(y + 1) * w].copy_from_slice(&self.acc);
            if y + r + 1 < h {
                let add = &self.rows[(y + r + 1) * w..(y + r + 2) * w];
                self.acc.iter_mut().zip(add).for_each(|(a, &v)| *a += v);
            }
            if y >= r {
                let sub = &self.rows[(y - r) * w..(y - r + 1) * w];
                self.acc.iter_mut().zip(sub).for_each(|(a, &v)| *a -= v);
            }
        }
    }

    /// Writes `keep(sum, window_cells)` as 255 / 0 into `mask` after summing it with radius `r`.
    fn binary_op(&mut self, mask: &mut [u8], r: usize, keep: impl Fn(u32, u32) -> bool) {
        self.box_sum(mask, r);
        let (w, h) = (self.w, self.h);
        for (y, (m_row, s_row)) in mask.chunks_exact_mut(w).zip(self.sums.chunks_exact(w)).enumerate() {
            let ny = clipped(y, r, h);
            for ((m, &s), &nx) in m_row.iter_mut().zip(s_row).zip(&self.nx) {
                *m = if keep(s, nx * ny) { 255 } else { 0 };
            }
        }
    }

    /// 3x3 majority vote (the median of a binary mask): removes speckles and smooths edges.
    pub fn majority3(&mut self, mask: &mut [u8]) {
        self.binary_op(mask, 1, |s, n| s * 2 > 255 * n);
    }

    pub fn dilate(&mut self, mask: &mut [u8], r: usize) {
        if r > 0 {
            self.binary_op(mask, r, |s, _| s > 0);
        }
    }

    pub fn erode(&mut self, mask: &mut [u8], r: usize) {
        if r > 0 {
            self.binary_op(mask, r, |s, n| s == 255 * n);
        }
    }

    /// Soft silhouette: two box blurs of radius `r` (close to a Gaussian), 0..255.
    pub fn blur(&mut self, src: &[u8], out: &mut [u8], r: usize) {
        out.copy_from_slice(src);
        if r == 0 {
            return;
        }
        let (w, h) = (self.w, self.h);
        for _ in 0..2 {
            self.box_sum(out, r);
            for (y, (t_row, s_row)) in self.tmp.chunks_exact_mut(w).zip(self.sums.chunks_exact(w)).enumerate() {
                let inv_ny = 1.0 / clipped(y, r, h) as f32;
                for ((t, &s), &inv) in t_row.iter_mut().zip(s_row).zip(&self.inv_nx) {
                    *t = (s as f32 * inv * inv_ny + 0.5) as u8;
                }
            }
            out.copy_from_slice(&self.tmp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(w: usize, cells: &[(usize, usize)]) -> Vec<u8> {
        let mut m = vec![0; w * w];
        for &(x, y) in cells {
            m[y * w + x] = 255;
        }
        m
    }

    fn count(m: &[u8]) -> usize {
        m.iter().filter(|&&v| v != 0).count()
    }

    #[test]
    fn majority_removes_a_speckle_and_keeps_a_block() {
        let mut cells = vec![(1, 1)];
        cells.extend((4..8).flat_map(|x| (4..8).map(move |y| (x, y))));
        let mut m = mask(10, &cells);
        Morph::new(10, 10).majority3(&mut m);
        assert_eq!(m[11], 0);
        assert_eq!(count(&m), 16 - 4, "the block loses only its corners");
    }

    #[test]
    fn dilate_then_erode_restores_a_block_and_fills_a_gap() {
        let cells: Vec<_> = (2..8).flat_map(|x| (2..8).map(move |y| (x, y))).filter(|&(x, _)| x != 5).collect();
        let mut m = mask(10, &cells);
        let mut morph = Morph::new(10, 10);
        morph.dilate(&mut m, 1);
        assert_eq!(count(&m), 64);
        morph.erode(&mut m, 1);
        assert_eq!(count(&m), 36, "closing joins the two halves");
    }

    #[test]
    fn erosion_keeps_blobs_on_the_border() {
        let cells: Vec<_> = (0..3).flat_map(|x| (0..3).map(move |y| (x, y))).collect();
        let mut m = mask(10, &cells);
        Morph::new(10, 10).erode(&mut m, 1);
        assert_eq!(m[0], 255);
        assert_eq!(count(&m), 4);
    }

    #[test]
    fn blur_spreads_and_keeps_flat_areas() {
        let mut m = vec![255u8; 100];
        let mut out = vec![0; 100];
        let mut morph = Morph::new(10, 10);
        morph.blur(&m, &mut out, 2);
        assert!(out.iter().all(|&v| v == 255));
        m = mask(10, &[(5, 5)]);
        morph.blur(&m, &mut out, 1);
        assert!(out[55] > 0 && out[55] < 255 && out[44] > 0 && out[0] == 0);
    }
}
