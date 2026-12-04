//! Letterboxing: the picture is scaled to fit the model input keeping its aspect ratio,
//! centred, and the rest is padding. Model outputs are mapped back through the same transform.
//!
//! Coordinates are continuous pixel coordinates (pixel `i` covers `i..i + 1`), in the source
//! picture or in the model input.

use glam::Vec2;

/// The transform between a source picture and the model input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letterbox {
    /// Source picture size in pixels.
    pub src: (u32, u32),
    /// Model input size in pixels.
    pub dst: (u32, u32),
    /// Model pixels per source pixel (same on both axes).
    pub scale: f32,
    /// Top-left corner of the picture inside the model input, in model pixels.
    pub offset: Vec2,
    /// Size of the picture inside the model input, in whole model pixels.
    pub inner: (u32, u32),
}

impl Letterbox {
    /// Fits a `src` picture into a `dst` model input.
    pub fn fit(src: (u32, u32), dst: (u32, u32)) -> Self {
        let (sw, sh) = (src.0.max(1) as f32, src.1.max(1) as f32);
        let (dw, dh) = (dst.0 as f32, dst.1 as f32);
        let scale = (dw / sw).min(dh / sh);
        let inner = (((sw * scale).round() as u32).clamp(1, dst.0), ((sh * scale).round() as u32).clamp(1, dst.1));
        let offset = Vec2::new(((dst.0 - inner.0) / 2) as f32, ((dst.1 - inner.1) / 2) as f32);
        Self { src, dst, scale, offset, inner }
    }

    /// Source pixel → model pixel.
    pub fn to_model(&self, p: Vec2) -> Vec2 {
        p * self.scale + self.offset
    }

    /// Model pixel → source pixel.
    pub fn to_source(&self, p: Vec2) -> Vec2 {
        (p - self.offset) / self.scale
    }

    /// Model pixel → normalized 0..1 source coordinates.
    pub fn to_normalized(&self, p: Vec2) -> Vec2 {
        self.to_source(p) / Vec2::new(self.src.0.max(1) as f32, self.src.1.max(1) as f32)
    }
}

/// One output sample: a run of source samples and their weights.
#[derive(Clone, Copy, Debug, Default)]
struct Span {
    start: u32,
    len: u32,
}

/// Separable resampling weights for one axis: bilinear when enlarging, the average over each
/// model pixel's footprint when shrinking (so a 1080p picture shrunk to 640 does not alias;
/// an exact 2x shrink is two taps per axis).
#[derive(Clone, Debug, Default)]
struct Taps {
    spans: Vec<Span>,
    index: Vec<u32>,
    weight: Vec<f32>,
}

impl Taps {
    fn build(&mut self, src_len: u32, inner: u32, scale: f32) {
        self.spans.clear();
        self.index.clear();
        self.weight.clear();
        let last = src_len.saturating_sub(1) as i64;
        for i in 0..inner {
            let start = self.index.len() as u32;
            let mut total = 0.0;
            let mut push = |s: i64, w: f32| {
                if w > 1e-6 {
                    self.index.push(s.clamp(0, last) as u32);
                    self.weight.push(w);
                    total += w;
                }
            };
            if scale < 1.0 {
                // Footprint of model pixel i, in source pixel edges: overlap = weight.
                let (lo, hi) = (i as f32 / scale, (i + 1) as f32 / scale);
                for s in lo.floor() as i64..hi.ceil() as i64 {
                    push(s, hi.min(s as f32 + 1.0) - lo.max(s as f32));
                }
            } else {
                // The model pixel's centre, in source pixel-centre coordinates.
                let c = (i as f32 + 0.5) / scale - 0.5;
                let s = c.floor();
                push(s as i64, 1.0 - (c - s));
                push(s as i64 + 1, c - s);
            }
            let c = (i as f32 + 0.5) / scale - 0.5;
            if total <= 0.0 {
                self.index.push(c.round().clamp(0.0, last as f32) as u32);
                self.weight.push(1.0);
                total = 1.0;
            }
            let len = self.index.len() as u32 - start;
            for w in &mut self.weight[start as usize..] {
                *w /= total;
            }
            self.spans.push(Span { start, len });
        }
    }

    fn get(&self, i: usize) -> (&[u32], &[f32]) {
        let s = self.spans[i];
        let r = s.start as usize..(s.start + s.len) as usize;
        (&self.index[r.clone()], &self.weight[r])
    }
}

/// How the model wants its input tensor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TensorLayout {
    /// `[1, 3, H, W]` f32, channels B, G, R, values 0..255 (OpenMMLab models).
    NchwBgr,
    /// `[1, H, W, 3]` values 0..255, channels R, G, B (MoveNet).
    NhwcRgb,
}

/// Turns RGBA pictures into a letterboxed model input, reusing every buffer: nothing is
/// allocated per picture once the picture size stops changing.
#[derive(Debug)]
pub(crate) struct Resampler {
    layout: TensorLayout,
    dst: (u32, u32),
    pad: f32,
    letterbox: Option<Letterbox>,
    xs: Taps,
    ys: Taps,
    /// Horizontally filtered rows, `inner width x 3` per source row.
    rows: Vec<f32>,
    /// The tensor, padded where the picture is not.
    pub tensor: Vec<f32>,
}

impl Resampler {
    pub fn new(layout: TensorLayout, dst: (u32, u32), pad: f32) -> Self {
        let tensor = vec![pad; dst.0 as usize * dst.1 as usize * 3];
        Self { layout, dst, pad, letterbox: None, xs: Taps::default(), ys: Taps::default(), rows: Vec::new(), tensor }
    }

    /// Fills [`Resampler::tensor`] from a tightly packed RGBA8 picture and returns the
    /// transform used. The caller checks that `rgba` holds `width * height * 4` bytes.
    pub fn fill(&mut self, rgba: &[u8], width: u32, height: u32) -> Letterbox {
        let lb = match self.letterbox {
            Some(lb) if lb.src == (width, height) => lb,
            _ => self.prepare(width, height),
        };
        let (iw, ih) = (lb.inner.0 as usize, lb.inner.1 as usize);
        let (ox, oy) = (lb.offset.x as usize, lb.offset.y as usize);
        let (dw, dh) = (self.dst.0 as usize, self.dst.1 as usize);
        let src_w = width as usize;

        // Horizontal pass: every source row → `iw` RGB samples.
        self.rows.resize(iw * 3 * height as usize, 0.0);
        for (y, out) in self.rows.chunks_exact_mut(iw * 3).enumerate() {
            let row = &rgba[y * src_w * 4..(y + 1) * src_w * 4];
            for (x, px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                let (idx, wts) = self.xs.get(x);
                let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
                for (&i, &w) in idx.iter().zip(wts) {
                    let p = &row[i as usize * 4..i as usize * 4 + 3];
                    r += f32::from(p[0]) * w;
                    g += f32::from(p[1]) * w;
                    b += f32::from(p[2]) * w;
                }
                *px = [r, g, b];
            }
        }

        // Vertical pass, straight into the tensor.
        let plane = dw * dh;
        for y in 0..ih {
            let (idx, wts) = self.ys.get(y);
            for x in 0..iw {
                let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
                for (&i, &w) in idx.iter().zip(wts) {
                    let p = &self.rows[(i as usize * iw + x) * 3..][..3];
                    r += p[0] * w;
                    g += p[1] * w;
                    b += p[2] * w;
                }
                let at = (oy + y) * dw + ox + x;
                match self.layout {
                    TensorLayout::NchwBgr => {
                        self.tensor[at] = b;
                        self.tensor[plane + at] = g;
                        self.tensor[2 * plane + at] = r;
                    }
                    TensorLayout::NhwcRgb => self.tensor[at * 3..at * 3 + 3].copy_from_slice(&[r, g, b]),
                }
            }
        }
        lb
    }

    /// Fills the whole tensor with padding (also used for a blank warm-up input).
    pub fn clear(&mut self) {
        self.tensor.fill(self.pad);
        self.letterbox = None;
    }

    fn prepare(&mut self, width: u32, height: u32) -> Letterbox {
        let lb = Letterbox::fit((width, height), self.dst);
        self.xs.build(width, lb.inner.0, lb.scale);
        self.ys.build(height, lb.inner.1, lb.scale);
        // The picture area moved: repaint the padding around it.
        self.tensor.fill(self.pad);
        self.letterbox = Some(lb);
        lb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn fits_wide_and_tall_pictures_centred() {
        let lb = Letterbox::fit((1280, 720), (640, 640));
        assert_eq!(lb.scale, 0.5);
        assert_eq!(lb.inner, (640, 360));
        assert_eq!(lb.offset, Vec2::new(0.0, 140.0));
        let lb = Letterbox::fit((619, 939), (640, 640));
        assert!((lb.scale - 640.0 / 939.0).abs() < 1e-6);
        assert_eq!(lb.inner, (422, 640));
        assert_eq!(lb.offset, Vec2::new(109.0, 0.0));
        let lb = Letterbox::fit((200, 100), (256, 256));
        assert_eq!((lb.scale, lb.inner, lb.offset), (1.28, (256, 128), Vec2::new(0.0, 64.0)));
    }

    #[test]
    fn maps_points_both_ways() {
        for (src, dst) in [((1280, 720), (640, 640)), ((619, 939), (640, 640)), ((1920, 1080), (256, 256))] {
            let lb = Letterbox::fit(src, dst);
            for p in [Vec2::ZERO, Vec2::new(src.0 as f32, src.1 as f32), Vec2::new(123.4, 56.7)] {
                assert!(close(lb.to_source(lb.to_model(p)), p), "{src:?} {p}");
            }
            // The picture's corners land on the inner area's corners.
            assert!(close(lb.to_model(Vec2::ZERO), lb.offset));
            let far = lb.to_model(Vec2::new(src.0 as f32, src.1 as f32));
            assert!((far - lb.offset - Vec2::new(lb.inner.0 as f32, lb.inner.1 as f32)).abs().max_element() < 1.0);
            assert!(close(
                lb.to_normalized(lb.to_model(Vec2::new(src.0 as f32 / 2.0, src.1 as f32))),
                Vec2::new(0.5, 1.0)
            ));
        }
    }

    fn rgba(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] = f(x, y);
                v.extend_from_slice(&[r, g, b, 255]);
            }
        }
        v
    }

    #[test]
    fn fills_planar_bgr_with_padding() {
        let (w, h) = (64, 32);
        let pic = rgba(w, h, |_, _| [10, 20, 30]);
        let mut rs = Resampler::new(TensorLayout::NchwBgr, (32, 32), 114.0);
        let lb = rs.fill(&pic, w, h);
        assert_eq!((lb.inner, lb.offset), ((32, 16), Vec2::new(0.0, 8.0)));
        let plane = 32 * 32;
        let at = |x: usize, y: usize| y * 32 + x;
        for (c, want) in [(0, 30.0), (1, 20.0), (2, 10.0)] {
            assert!((rs.tensor[c * plane + at(5, 10)] - want).abs() < 1e-3, "channel {c}");
            assert_eq!(rs.tensor[c * plane + at(5, 2)], 114.0, "padding above");
            assert_eq!(rs.tensor[c * plane + at(5, 30)], 114.0, "padding below");
        }
    }

    #[test]
    fn shrinking_averages_and_layout_is_interleaved_rgb() {
        // Alternating black/white columns shrunk 4x must come out grey, not black or white.
        let (w, h) = (128, 128);
        let pic = rgba(w, h, |x, _| if x % 2 == 0 { [0, 0, 0] } else { [255, 255, 255] });
        let mut rs = Resampler::new(TensorLayout::NhwcRgb, (32, 32), 0.0);
        rs.fill(&pic, w, h);
        // (Columns away from the edges: edge samples repeat the edge pixel.)
        for v in &rs.tensor[(16 * 32 + 1) * 3..(17 * 32 - 1) * 3] {
            assert!((v - 127.5).abs() < 20.0, "{v}");
        }
        // A left-to-right ramp keeps its order.
        let pic = rgba(w, h, |x, _| [(x * 2) as u8, 0, 0]);
        rs.fill(&pic, w, h);
        let row = &rs.tensor[16 * 32 * 3..17 * 32 * 3];
        assert!(row.chunks(3).zip(row.chunks(3).skip(1)).all(|(a, b)| b[0] > a[0]));
    }

    #[test]
    fn a_new_picture_size_repaints_the_padding() {
        let mut rs = Resampler::new(TensorLayout::NchwBgr, (32, 32), 114.0);
        rs.fill(&rgba(32, 32, |_, _| [0, 0, 0]), 32, 32);
        assert_eq!(rs.tensor[0], 0.0);
        rs.fill(&rgba(64, 32, |_, _| [0, 0, 0]), 64, 32);
        assert_eq!(rs.tensor[0], 114.0);
    }
}
