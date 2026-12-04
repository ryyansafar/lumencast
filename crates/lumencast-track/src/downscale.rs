//! Box-filtered greyscale downscaling of RGBA8 frames to the working grid.
//!
//! Every grid cell is the exact mean luma of the source pixels it covers (Rec.601 weights in
//! integer maths). Source rows are summed column-wise into one accumulator row (a loop LLVM
//! vectorises), and each band of rows is then reduced horizontally once. A source smaller than
//! the grid also works: cells then repeat source pixels.

/// Rec.601 luma weights in 1/256 (they sum to 256).
const WR: u32 = 77;
const WG: u32 = 150;
const WB: u32 = 29;

pub(crate) struct Downscaler {
    grid: (usize, usize),
    src: (usize, usize),
    /// Source column range `[start, end)` covered by each grid column.
    cols: Vec<(usize, usize)>,
    /// Source row range `[start, end)` covered by each grid row.
    rows: Vec<(usize, usize)>,
    /// Per source column: sum of `256 * luma` over the rows of the current band.
    acc: Vec<u32>,
}

impl Downscaler {
    pub fn new(grid_w: usize, grid_h: usize) -> Self {
        Self { grid: (grid_w, grid_h), src: (0, 0), cols: Vec::new(), rows: Vec::new(), acc: Vec::new() }
    }

    /// Writes the `grid_w * grid_h` luma grid (0..255 floats) of a `w * h` RGBA8 frame to `out`.
    /// `rgba` must hold at least `w * h * 4` bytes (checked by the caller).
    pub fn run(&mut self, rgba: &[u8], w: usize, h: usize, out: &mut [f32]) {
        if self.src != (w, h) {
            self.src = (w, h);
            self.cols = spans(w, self.grid.0);
            self.rows = spans(h, self.grid.1);
            self.acc = vec![0; w];
        }
        let gw = self.grid.0;
        for (out_row, &(y0, y1)) in out.chunks_exact_mut(gw).zip(&self.rows) {
            let first = &rgba[y0 * w * 4..(y0 + 1) * w * 4];
            for (a, p) in self.acc.iter_mut().zip(first.as_chunks::<4>().0) {
                *a = luma256(p);
            }
            for y in y0 + 1..y1 {
                let row = &rgba[y * w * 4..(y + 1) * w * 4];
                for (a, p) in self.acc.iter_mut().zip(row.as_chunks::<4>().0) {
                    *a += luma256(p);
                }
            }
            let band = (y1 - y0) as f32 * 256.0;
            for (o, &(x0, x1)) in out_row.iter_mut().zip(&self.cols) {
                let sum: u64 = self.acc[x0..x1].iter().map(|&v| u64::from(v)).sum();
                *o = sum as f32 / ((x1 - x0) as f32 * band);
            }
        }
    }
}

#[inline(always)]
fn luma256(p: &[u8; 4]) -> u32 {
    WR * u32::from(p[0]) + WG * u32::from(p[1]) + WB * u32::from(p[2])
}

/// Splits `n_src` source pixels into `n_dst` contiguous, non-empty ranges.
fn spans(n_src: usize, n_dst: usize) -> Vec<(usize, usize)> {
    (0..n_dst)
        .map(|i| {
            let a = i * n_src / n_dst;
            (a, ((i + 1) * n_src / n_dst).max(a + 1))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
        (0..w * h).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect()
    }

    #[test]
    fn spans_cover_the_source_exactly_when_shrinking() {
        let s = spans(1920, 320);
        assert_eq!(s[0], (0, 6));
        assert_eq!(s[319], (1914, 1920));
        assert!(s.windows(2).all(|w| w[0].1 == w[1].0));
        let odd = spans(1001, 320);
        assert_eq!(odd.iter().map(|(a, b)| b - a).sum::<usize>(), 1001);
    }

    #[test]
    fn spans_are_never_empty_when_growing() {
        assert!(spans(100, 320).iter().all(|(a, b)| b > a && *b <= 100));
    }

    #[test]
    fn solid_colour_gives_its_luma() {
        let mut d = Downscaler::new(32, 18);
        let mut out = vec![0.0; 32 * 18];
        d.run(&solid(193, 101, [255, 255, 255]), 193, 101, &mut out);
        assert!(out.iter().all(|&v| (v - 255.0).abs() < 1e-3), "{:?}", &out[..4]);
        d.run(&solid(64, 36, [0, 255, 0]), 64, 36, &mut out);
        assert!(out.iter().all(|&v| (v - 150.0 * 255.0 / 256.0).abs() < 1e-3));
    }

    #[test]
    fn box_filter_averages_each_cell() {
        // 4x2 source, 2x1 grid: left cell averages 0 and 200 luma columns.
        let mut src = solid(4, 2, [0, 0, 0]);
        for y in 0..2 {
            for c in 0..3 {
                src[(y * 4 + 1) * 4 + c] = 200;
            }
        }
        let mut d = Downscaler::new(2, 1);
        let mut out = vec![0.0; 2];
        d.run(&src, 4, 2, &mut out);
        assert!((out[0] - 100.0).abs() < 1e-3 && out[1].abs() < 1e-3, "{out:?}");
    }
}
