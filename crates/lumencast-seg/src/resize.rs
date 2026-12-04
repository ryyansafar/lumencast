//! Picture → model input (stretched or letterboxed), and resizing masks.
//!
//! Coordinates are continuous pixel coordinates: pixel `i` covers `i..i + 1`.

use crate::Fit;

/// Where the picture sits in the model input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Picture size in pixels.
    pub src: (u32, u32),
    /// Model input size in pixels.
    pub dst: (u32, u32),
    /// The picture's area in the model input: x, y, width, height in model pixels. The whole
    /// input when stretched.
    pub rect: (u32, u32, u32, u32),
}

impl Placement {
    pub fn new(src: (u32, u32), dst: (u32, u32), fit: Fit) -> Self {
        let rect = match fit {
            Fit::Stretch => (0, 0, dst.0, dst.1),
            Fit::Letterbox => {
                let (sw, sh) = (src.0.max(1) as f32, src.1.max(1) as f32);
                let scale = (dst.0 as f32 / sw).min(dst.1 as f32 / sh);
                let w = ((sw * scale).round() as u32).clamp(1, dst.0);
                let h = ((sh * scale).round() as u32).clamp(1, dst.1);
                ((dst.0 - w) / 2, (dst.1 - h) / 2, w, h)
            }
        };
        Self { src, dst, rect }
    }
}

/// Separable resampling weights for one axis: bilinear when enlarging, the average over each
/// output pixel's footprint when shrinking (so a 720p picture shrunk to 256 does not alias).
#[derive(Clone, Debug, Default)]
pub(crate) struct Taps {
    spans: Vec<(u32, u32)>,
    index: Vec<u32>,
    weight: Vec<f32>,
}

impl Taps {
    pub fn new(src_len: u32, dst_len: u32) -> Self {
        let mut t = Taps::default();
        let scale = dst_len as f32 / src_len.max(1) as f32;
        let last = src_len.saturating_sub(1) as i64;
        for i in 0..dst_len {
            let start = t.index.len() as u32;
            let mut total = 0.0;
            let mut push = |s: i64, w: f32| {
                if w > 1e-6 {
                    t.index.push(s.clamp(0, last) as u32);
                    t.weight.push(w);
                    total += w;
                }
            };
            if scale < 1.0 {
                let (lo, hi) = (i as f32 / scale, (i + 1) as f32 / scale);
                for s in lo.floor() as i64..hi.ceil() as i64 {
                    push(s, hi.min(s as f32 + 1.0) - lo.max(s as f32));
                }
            } else {
                let c = (i as f32 + 0.5) / scale - 0.5;
                let s = c.floor();
                push(s as i64, 1.0 - (c - s));
                push(s as i64 + 1, c - s);
            }
            if total <= 0.0 {
                let c = (i as f32 + 0.5) / scale - 0.5;
                t.index.push(c.round().clamp(0.0, last as f32) as u32);
                t.weight.push(1.0);
                total = 1.0;
            }
            for w in &mut t.weight[start as usize..] {
                *w /= total;
            }
            t.spans.push((start, t.index.len() as u32 - start));
        }
        t
    }

    pub fn get(&self, i: usize) -> (&[u32], &[f32]) {
        let (s, n) = self.spans[i];
        let r = s as usize..(s + n) as usize;
        (&self.index[r.clone()], &self.weight[r])
    }
}

/// Turns RGBA8 pictures into `[3, H, W]` planes of R, G, B in 0..1, black outside the
/// picture, reusing every buffer while the picture size stays the same.
#[derive(Debug)]
pub(crate) struct Resampler {
    dst: (u32, u32),
    fit: Fit,
    placement: Option<Placement>,
    xs: Taps,
    ys: Taps,
    rows: Vec<f32>,
    pub planes: Vec<f32>,
}

impl Resampler {
    pub fn new(dst: (u32, u32), fit: Fit) -> Self {
        let planes = vec![0.0; dst.0 as usize * dst.1 as usize * 3];
        Self { dst, fit, placement: None, xs: Taps::default(), ys: Taps::default(), rows: Vec::new(), planes }
    }

    /// Fills [`Resampler::planes`]; the caller checks that `rgba` holds `width * height * 4`
    /// bytes.
    pub fn fill(&mut self, rgba: &[u8], width: u32, height: u32) -> Placement {
        let p = match self.placement {
            Some(p) if p.src == (width, height) => p,
            _ => {
                let p = Placement::new((width, height), self.dst, self.fit);
                self.xs = Taps::new(width, p.rect.2);
                self.ys = Taps::new(height, p.rect.3);
                self.planes.fill(0.0);
                self.placement = Some(p);
                p
            }
        };
        let (ox, oy, iw, ih) = (p.rect.0 as usize, p.rect.1 as usize, p.rect.2 as usize, p.rect.3 as usize);
        let src_w = width as usize;
        self.rows.resize(iw * 3 * height as usize, 0.0);
        for (y, out) in self.rows.chunks_exact_mut(iw * 3).enumerate() {
            let row = &rgba[y * src_w * 4..(y + 1) * src_w * 4];
            for (x, px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                let (idx, wts) = self.xs.get(x);
                let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
                for (&i, &w) in idx.iter().zip(wts) {
                    let s = &row[i as usize * 4..i as usize * 4 + 3];
                    r += f32::from(s[0]) * w;
                    g += f32::from(s[1]) * w;
                    b += f32::from(s[2]) * w;
                }
                *px = [r, g, b];
            }
        }
        let dw = self.dst.0 as usize;
        let plane = dw * self.dst.1 as usize;
        const K: f32 = 1.0 / 255.0;
        for y in 0..ih {
            let (idx, wts) = self.ys.get(y);
            for x in 0..iw {
                let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
                for (&i, &w) in idx.iter().zip(wts) {
                    let s = &self.rows[(i as usize * iw + x) * 3..][..3];
                    r += s[0] * w;
                    g += s[1] * w;
                    b += s[2] * w;
                }
                let at = (oy + y) * dw + ox + x;
                self.planes[at] = r * K;
                self.planes[plane + at] = g * K;
                self.planes[2 * plane + at] = b * K;
            }
        }
        p
    }

    /// Black planes and no remembered picture (for a blank warm-up input).
    pub fn clear(&mut self) {
        self.planes.fill(0.0);
        self.placement = None;
    }

    /// Brightness (0..1) of the picture area, `rect.2 x rect.3`, into `out`.
    pub fn luma(&self, p: &Placement, out: &mut Vec<f32>) {
        let (ox, oy, iw, ih) = (p.rect.0 as usize, p.rect.1 as usize, p.rect.2 as usize, p.rect.3 as usize);
        let dw = self.dst.0 as usize;
        let plane = dw * self.dst.1 as usize;
        out.clear();
        for y in oy..oy + ih {
            for x in ox..ox + iw {
                let at = y * dw + x;
                out.push(luma(self.planes[at], self.planes[plane + at], self.planes[2 * plane + at]));
            }
        }
    }
}

pub(crate) fn luma(r: f32, g: f32, b: f32) -> f32 {
    0.299 * r + 0.587 * g + 0.114 * b
}

/// Copies the `rect` area of a `width`-wide grid.
pub(crate) fn crop(src: &[f32], width: u32, rect: (u32, u32, u32, u32), out: &mut Vec<f32>) {
    out.clear();
    let (x, y, w, h) = (rect.0 as usize, rect.1 as usize, rect.2 as usize, rect.3 as usize);
    for row in y..y + h {
        out.extend_from_slice(&src[row * width as usize + x..][..w]);
    }
}

/// Bilinear (enlarging) or area-average (shrinking) resize of a one-channel grid.
pub(crate) fn resize(src: &[f32], sw: u32, sh: u32, dw: u32, dh: u32, rows: &mut Vec<f32>, out: &mut Vec<f32>) {
    out.clear();
    if (sw, sh) == (dw, dh) {
        out.extend_from_slice(src);
        return;
    }
    let (xs, ys) = (Taps::new(sw, dw), Taps::new(sh, dh));
    rows.clear();
    rows.resize(dw as usize * sh as usize, 0.0);
    for (y, row) in rows.chunks_exact_mut(dw as usize).enumerate() {
        let line = &src[y * sw as usize..][..sw as usize];
        for (x, v) in row.iter_mut().enumerate() {
            let (idx, wts) = xs.get(x);
            *v = idx.iter().zip(wts).map(|(&i, &w)| line[i as usize] * w).sum();
        }
    }
    out.resize(dw as usize * dh as usize, 0.0);
    for (y, row) in out.chunks_exact_mut(dw as usize).enumerate() {
        let (idx, wts) = ys.get(y);
        for (x, v) in row.iter_mut().enumerate() {
            *v = idx.iter().zip(wts).map(|(&i, &w)| rows[i as usize * dw as usize + x] * w).sum();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| f(x, y).into_iter().chain([255])).collect()
    }

    #[test]
    fn places_pictures_stretched_or_letterboxed() {
        assert_eq!(Placement::new((1280, 720), (256, 256), Fit::Stretch).rect, (0, 0, 256, 256));
        assert_eq!(Placement::new((1280, 720), (640, 360), Fit::Letterbox).rect, (0, 0, 640, 360));
        assert_eq!(Placement::new((640, 480), (640, 360), Fit::Letterbox).rect, (80, 0, 480, 360));
        assert_eq!(Placement::new((1280, 720), (256, 256), Fit::Letterbox).rect, (0, 56, 256, 144));
    }

    #[test]
    fn fills_rgb_planes_with_black_padding() {
        let pic = rgba(64, 32, |_, _| [51, 102, 255]);
        let mut rs = Resampler::new((32, 32), Fit::Letterbox);
        let p = rs.fill(&pic, 64, 32);
        assert_eq!(p.rect, (0, 8, 32, 16));
        let at = |x: usize, y: usize| y * 32 + x;
        for (c, want) in [(0, 0.2), (1, 0.4), (2, 1.0)] {
            assert!((rs.planes[c * 1024 + at(5, 10)] - want).abs() < 1e-4, "channel {c}");
            assert_eq!(rs.planes[c * 1024 + at(5, 2)], 0.0, "padding above");
        }
        let mut luma = Vec::new();
        rs.luma(&p, &mut luma);
        assert_eq!(luma.len(), 32 * 16);
        assert!((luma[0] - (0.299 * 0.2 + 0.587 * 0.4 + 0.114)).abs() < 1e-4);
        // Stretched: the picture covers everything, a left-to-right ramp keeps its order.
        let mut rs = Resampler::new((32, 32), Fit::Stretch);
        rs.fill(&rgba(128, 64, |x, _| [(x * 2) as u8, 0, 0]), 128, 64);
        let row = &rs.planes[16 * 32..17 * 32];
        assert!(row.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn shrinking_averages_instead_of_aliasing() {
        let pic = rgba(128, 128, |x, _| if x % 2 == 0 { [0, 0, 0] } else { [255, 255, 255] });
        let mut rs = Resampler::new((32, 32), Fit::Stretch);
        rs.fill(&pic, 128, 128);
        for v in &rs.planes[16 * 32 + 1..17 * 32 - 1] {
            assert!((v - 0.5).abs() < 0.08, "{v}");
        }
    }

    #[test]
    fn resizes_and_crops_grids() {
        let src: Vec<f32> = (0..16).map(|i| (i % 4) as f32).collect();
        let (mut rows, mut out) = (Vec::new(), Vec::new());
        resize(&src, 4, 4, 8, 8, &mut rows, &mut out);
        assert_eq!(out.len(), 64);
        assert!(out[8..16].windows(2).all(|w| w[1] >= w[0]), "{out:?}");
        assert!((out[0] - 0.0).abs() < 1e-6 && (out[7] - 3.0).abs() < 1e-6, "edges repeat");
        resize(&src, 4, 4, 2, 2, &mut rows, &mut out);
        assert_eq!(out, vec![0.5, 2.5, 0.5, 2.5]);
        crop(&src, 4, (1, 2, 2, 1), &mut out);
        assert_eq!(out, vec![1.0, 2.0]);
    }
}
