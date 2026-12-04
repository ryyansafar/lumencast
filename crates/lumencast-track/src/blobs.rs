//! Connected components (two-pass union-find) of the cleaned mask, small-hole filling, and
//! conversion of components into normalized blobs.
//!
//! Holes are only searched inside the box of each component that could be big enough to
//! count: a hole is background enclosed by foreground, so it lies inside that box, and
//! labelling a few boxes is much cheaper than labelling the whole (mostly empty) background.

use glam::Vec2;

use crate::Rect;

/// Statistics of one connected component, in grid cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Component {
    pub area: u32,
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    pub sum_x: u64,
    pub sum_y: u64,
    /// Touches the edge of the labelled window.
    pub touches_border: bool,
}

impl Component {
    fn window(&self) -> Window {
        let (x0, y0) = (self.x0 as usize, self.y0 as usize);
        Window { x0, y0, w: self.x1 as usize + 1 - x0, h: self.y1 as usize + 1 - y0 }
    }
}

/// A component in normalized camera coordinates (0..1, x right, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Blob {
    pub centroid: Vec2,
    /// Bottom centre of the bounding box.
    pub feet: Vec2,
    pub bbox: Rect,
    /// Fraction of the frame covered.
    pub area: f32,
}

/// A rectangle of grid cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Window {
    pub x0: usize,
    pub y0: usize,
    pub w: usize,
    pub h: usize,
}

/// What [`Labeler::blobs`] keeps, in grid cells.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub min_cells: u32,
    pub max_hole: u32,
    pub max_blobs: usize,
}

/// At most this many components are searched for holes (the largest boxes come first in
/// practice: people; the rest is noise).
const MAX_HOLE_WINDOWS: usize = 64;

#[derive(Default)]
pub(crate) struct Labeler {
    /// Per window cell: 0 = not part of a component, k = `comps[k - 1]`.
    labels: Vec<u32>,
    parent: Vec<u32>,
    remap: Vec<u32>,
    comps: Vec<Component>,
    windows: Vec<Window>,
    /// The foreground components while hole labelling reuses `comps`.
    saved: Vec<Component>,
}

fn find(parent: &mut [u32], mut x: u32) -> u32 {
    while parent[x as usize] != x {
        let p = parent[x as usize];
        parent[x as usize] = parent[p as usize];
        x = p;
    }
    x
}

/// Adds neighbour label `n` (0 = none) to the label `l` being built for a cell, joining the
/// two sets under the smaller root (deterministic).
fn join(l: &mut u32, n: u32, parent: &mut [u32]) {
    if n == 0 {
        return;
    }
    if *l == 0 {
        *l = n;
        return;
    }
    let (ra, rb) = (find(parent, *l), find(parent, n));
    let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
    parent[hi as usize] = lo;
    *l = lo;
}

impl Labeler {
    /// Labels the cells of `win` (in a mask `stride` cells wide) where `(mask != 0) ==
    /// foreground`: 8-connected for foreground, 4 for background (the usual dual pair, so a
    /// diagonal gap does not leak a hole outside). Component coordinates are absolute.
    pub fn label(&mut self, mask: &[u8], stride: usize, win: Window, foreground: bool) -> &[Component] {
        let (w, h) = (win.w, win.h);
        self.labels.clear();
        self.labels.resize(w * h, 0);
        // Raster labelling never creates more than one provisional label per two cells:
        // reserving that for the largest window once means no frame ever reallocates.
        let most = w * h / 2 + 2;
        self.parent.clear();
        self.parent.reserve(most);
        self.remap.reserve(most);
        self.comps.reserve(most);
        self.parent.push(0);
        for y in 0..h {
            let row = &mask[(win.y0 + y) * stride + win.x0..][..w];
            for (x, &m) in row.iter().enumerate() {
                if (m != 0) != foreground {
                    continue;
                }
                let i = y * w + x;
                let mut l = 0;
                if x > 0 {
                    join(&mut l, self.labels[i - 1], &mut self.parent);
                }
                if y > 0 {
                    join(&mut l, self.labels[i - w], &mut self.parent);
                    if foreground && x > 0 {
                        join(&mut l, self.labels[i - w - 1], &mut self.parent);
                    }
                    if foreground && x + 1 < w {
                        join(&mut l, self.labels[i - w + 1], &mut self.parent);
                    }
                }
                if l == 0 {
                    l = self.parent.len() as u32;
                    self.parent.push(l);
                }
                self.labels[i] = l;
            }
        }
        self.resolve(win);
        &self.comps
    }

    /// Second pass: compact labels in raster order and gather component statistics.
    fn resolve(&mut self, win: Window) {
        self.remap.clear();
        self.remap.resize(self.parent.len(), 0);
        self.comps.clear();
        for (i, label) in self.labels.iter_mut().enumerate() {
            if *label == 0 {
                continue;
            }
            let root = find(&mut self.parent, *label) as usize;
            if self.remap[root] == 0 {
                self.comps.push(Component {
                    area: 0,
                    x0: u32::MAX,
                    y0: u32::MAX,
                    x1: 0,
                    y1: 0,
                    sum_x: 0,
                    sum_y: 0,
                    touches_border: false,
                });
                self.remap[root] = self.comps.len() as u32;
            }
            *label = self.remap[root];
            let c = &mut self.comps[*label as usize - 1];
            let (lx, ly) = (i % win.w, i / win.w);
            let (x, y) = ((win.x0 + lx) as u32, (win.y0 + ly) as u32);
            c.area += 1;
            c.x0 = c.x0.min(x);
            c.y0 = c.y0.min(y);
            c.x1 = c.x1.max(x);
            c.y1 = c.y1.max(y);
            c.sum_x += u64::from(x);
            c.sum_y += u64::from(y);
            c.touches_border |= lx == 0 || ly == 0 || lx + 1 == win.w || ly + 1 == win.h;
        }
    }

    /// Sets background regions of `win` that do not touch its edge and have at most
    /// `max_area` cells to 255, except ignored cells. Returns how many cells were filled.
    pub fn fill_holes(&mut self, mask: &mut [u8], ignore: &[u8], stride: usize, win: Window, max_area: u32) -> u32 {
        self.label(mask, stride, win, false);
        let mut filled = 0;
        for (ly, labels) in self.labels.chunks_exact(win.w).enumerate() {
            let start = (win.y0 + ly) * stride + win.x0;
            let cells = mask[start..start + win.w].iter_mut().zip(&ignore[start..start + win.w]);
            for ((m, &ign), &l) in cells.zip(labels) {
                if l != 0 && ign == 0 {
                    let c = &self.comps[l as usize - 1];
                    if !c.touches_border && c.area <= max_area {
                        *m = 255;
                        filled += 1;
                    }
                }
            }
        }
        filled
    }

    /// Labels the foreground of the `w * h` mask, fills small holes in components whose box
    /// could hold `min_cells`, and writes the blobs of at least `min_cells` cells, largest first
    /// (ties in raster order), at most `max_blobs`, to `out`.
    pub fn blobs(&mut self, mask: &mut [u8], ignore: &[u8], w: usize, h: usize, lim: Limits, out: &mut Vec<Blob>) {
        let full = Window { x0: 0, y0: 0, w, h };
        self.label(mask, w, full, true);
        if lim.max_hole > 0 {
            let candidates = self.comps.iter().map(Component::window).filter(|b| (b.w * b.h) as u32 >= lim.min_cells);
            self.windows.clear();
            self.windows.extend(candidates.take(MAX_HOLE_WINDOWS));
            self.saved.clear();
            self.saved.extend_from_slice(&self.comps);
            let mut filled = 0;
            for i in 0..self.windows.len() {
                filled += self.fill_holes(mask, ignore, w, self.windows[i], lim.max_hole);
            }
            if filled > 0 {
                self.label(mask, w, full, true);
            } else {
                self.comps.clear();
                self.comps.extend_from_slice(&self.saved);
            }
        }
        self.comps.retain(|c| c.area >= lim.min_cells.max(1));
        self.comps.sort_unstable_by(|a, b| b.area.cmp(&a.area).then((a.y0, a.x0).cmp(&(b.y0, b.x0))));
        let (fw, fh) = (w as f32, h as f32);
        out.clear();
        out.extend(self.comps.iter().take(lim.max_blobs).map(|c| {
            let n = c.area as f64;
            let centroid = Vec2::new(
                ((c.sum_x as f64 / n + 0.5) / w as f64) as f32,
                ((c.sum_y as f64 / n + 0.5) / h as f64) as f32,
            );
            let bbox = Rect {
                min: Vec2::new(c.x0 as f32 / fw, c.y0 as f32 / fh),
                max: Vec2::new((c.x1 + 1) as f32 / fw, (c.y1 + 1) as f32 / fh),
            };
            Blob { centroid, feet: Vec2::new(bbox.center().x, bbox.max.y), bbox, area: c.area as f32 / (fw * fh) }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(w: usize, h: usize, rects: &[(usize, usize, usize, usize)]) -> Vec<u8> {
        let mut m = vec![0; w * h];
        for &(x0, y0, x1, y1) in rects {
            for y in y0..y1 {
                m[y * w + x0..y * w + x1].fill(255);
            }
        }
        m
    }

    const LIMITS: Limits = Limits { min_cells: 5, max_hole: 4, max_blobs: 8 };

    #[test]
    fn labels_separate_and_diagonal_components() {
        // U shape (one component through union), a separate block, a diagonal pair (8-connected).
        let mut m = mask(20, 10, &[(1, 1, 3, 6), (5, 1, 7, 6), (1, 5, 7, 7), (10, 2, 13, 4)]);
        m[8 * 20 + 15] = 255;
        m[9 * 20 + 16] = 255;
        let mut l = Labeler::default();
        let comps = l.label(&m, 20, Window { x0: 0, y0: 0, w: 20, h: 10 }, true).to_vec();
        assert_eq!(comps.len(), 3);
        assert_eq!(comps[0].area, 2 * 5 * 2 + 2 * 6 - 4);
        assert_eq!((comps[0].x0, comps[0].y0, comps[0].x1, comps[0].y1), (1, 1, 6, 6));
        assert!(!comps[0].touches_border && comps[2].touches_border);
        // The same U labelled in a window keeps absolute coordinates.
        let sub = l.label(&m, 20, Window { x0: 1, y0: 1, w: 6, h: 6 }, true).to_vec();
        assert_eq!(sub.len(), 1);
        assert_eq!((sub[0].x0, sub[0].y1, sub[0].area), (1, 6, 28));
        assert!(sub[0].touches_border);
    }

    #[test]
    fn fills_small_enclosed_holes_only() {
        let mut m = mask(20, 10, &[(1, 1, 8, 8)]);
        m[4 * 20 + 4] = 0; // a one-cell hole
        m[2 * 20 + 6] = 0; // another, but ignored
        let mut ignore = vec![0; 200];
        ignore[2 * 20 + 6] = 1;
        let mut out = Vec::new();
        let mut l = Labeler::default();
        l.blobs(&mut m, &ignore, 20, 10, LIMITS, &mut out);
        assert_eq!((m[4 * 20 + 4], m[2 * 20 + 6]), (255, 0));
        assert!((out[0].area - 48.0 / 200.0).abs() < 1e-6, "the filled hole counts: {:?}", out[0]);
        let mut ring = mask(20, 10, &[(1, 1, 8, 8)]);
        for y in 2..7 {
            ring[y * 20 + 2..y * 20 + 7].fill(0); // a 25-cell hole
        }
        let before = ring.clone();
        l.blobs(&mut ring, &ignore, 20, 10, LIMITS, &mut out);
        assert_eq!(ring, before);
    }

    #[test]
    fn blobs_are_normalized_filtered_and_sorted() {
        let mut m = mask(10, 10, &[(0, 0, 2, 2), (4, 4, 8, 10), (0, 5, 3, 7)]);
        let mut out = Vec::new();
        Labeler::default().blobs(&mut m, &[0; 100], 10, 10, LIMITS, &mut out);
        assert_eq!(out.len(), 2);
        let b = out[0];
        assert!((b.centroid - Vec2::new(0.6, 0.7)).length() < 1e-6, "{b:?}");
        assert_eq!(b.feet, Vec2::new(0.6, 1.0));
        assert!((b.area - 0.24).abs() < 1e-6);
        assert!((out[1].area - 0.06).abs() < 1e-6);
    }
}
