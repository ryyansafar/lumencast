//! The person mask the people pipeline hands to every effect ("Don't light people", the shadow
//! outline, silhouettes, hand tips), fused from what is available:
//!
//! * the segmentation model's mask (when it runs),
//! * the projection-aware mask (`projection_subtract`, when "Ignore the projection" is on and
//!   the light is learned), which finds people the projection camouflages,
//! * the tracker's background mask (the fallback when there is no segmentation).
//!
//! A pixel is a person if the segmentation says so OR the projection-aware mask does. Inside a
//! projector's footprint the projection-aware mask replaces the tracker's background model (a
//! changing projection fools that one); outside it the tracker's mask is used as before. The
//! projection-aware mask is only passed in while it is healthy (not flooded, the camera not
//! moved), and it drops blobs bigger than a person itself, so a model error never lights up the
//! whole wall. Without it the result is exactly the mask the pipeline had before.

use std::sync::Arc;

use glam::Vec2;

use crate::people::Mask;

/// A projection-aware result, on its own grid.
#[derive(Clone, Debug, Default)]
pub struct ProjectionMask {
    pub mask: Mask,
    /// Cells some projector lights.
    pub inside: Arc<Vec<bool>>,
}

impl ProjectionMask {
    /// (alpha 0..1 bilinear, inside) at a picture point.
    fn at(&self, uv: Vec2) -> (f32, bool) {
        let (w, h) = (self.mask.width as usize, self.mask.height as usize);
        if w == 0 || h == 0 || self.mask.alpha.len() < w * h || self.inside.len() < w * h {
            return (0.0, false);
        }
        let fx = (uv.x * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let fy = (uv.y * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let a = |x: usize, y: usize| f32::from(self.mask.alpha[y * w + x]) / 255.0;
        let top = a(x0, y0) * (1.0 - tx) + a(x1, y0) * tx;
        let bottom = a(x0, y1) * (1.0 - tx) + a(x1, y1) * tx;
        let nx = ((uv.x * w as f32) as usize).min(w - 1);
        let ny = ((uv.y * h as f32) as usize).min(h - 1);
        (top * (1.0 - ty) + bottom * ty, self.inside[ny * w + nx])
    }
}

/// The counter of a fused mask: changes whenever either input does.
fn fused_counter(base: Option<&Mask>, p: &ProjectionMask) -> u64 {
    let b = base.map_or(0, |m| m.counter);
    (b << 24) ^ p.mask.counter ^ (1 << 61)
}

/// The fused person mask (see the module notes): `seg` the segmentation's, `tracker` the
/// tracker's background mask, `projection` the projection-aware one while healthy. Returns the
/// mask and whether it rests on the tracker rather than the segmentation.
pub fn fuse_masks(
    seg: Option<&Mask>,
    tracker: Option<&Mask>,
    projection: Option<&ProjectionMask>,
) -> Option<(Mask, bool)> {
    let usable = |m: &&Mask| m.width > 0 && m.height > 0 && m.alpha.len() >= (m.width * m.height) as usize;
    let seg = seg.filter(usable);
    let tracker = tracker.filter(usable);
    let base = seg.or(tracker);
    let fallback = seg.is_none() && tracker.is_some();
    let Some(p) = projection.filter(|p| p.mask.width > 0 && p.mask.height > 0) else {
        return base.map(|m| (m.clone(), fallback));
    };
    let (w, h) = base.map_or((p.mask.width, p.mask.height), |m| (m.width, m.height));
    let mut alpha = vec![0u8; (w * h) as usize];
    for (i, out) in alpha.iter_mut().enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let uv = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        let (pa, inside) = p.at(uv);
        let pa = if inside { (pa * 255.0).round() as u8 } else { 0 };
        let from_base = base.map_or(0, |m| m.alpha[i]);
        *out = match (seg.is_some(), inside) {
            // The segmentation is trusted everywhere, the projection-aware mask where it sees.
            (true, _) => from_base.max(pa),
            // No segmentation: inside the footprint the projection-aware mask is the
            // background model; outside, the tracker's.
            (false, true) => pa,
            (false, false) => from_base,
        };
    }
    let counter = fused_counter(base, p);
    Some((Mask { width: w, height: h, alpha: Arc::new(alpha), counter }, fallback))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(w: u32, h: u32, counter: u64, on: impl Fn(u32, u32) -> bool) -> Mask {
        let alpha = (0..w * h).map(|i| if on(i % w, i / w) { 255 } else { 0 }).collect();
        Mask { width: w, height: h, alpha: Arc::new(alpha), counter }
    }

    fn projection(on: impl Fn(u32, u32) -> bool) -> ProjectionMask {
        // Lit area: the left three quarters.
        let inside = (0..40 * 20).map(|i| i % 40 < 30).collect();
        ProjectionMask { mask: mask(40, 20, 5, on), inside: Arc::new(inside) }
    }

    #[test]
    fn without_the_projection_aware_mask_nothing_changes() {
        let seg = mask(80, 40, 3, |x, _| x < 10);
        let (m, fallback) = fuse_masks(Some(&seg), None, None).unwrap();
        assert_eq!(m, seg);
        assert!(!fallback);
        let tracker = mask(80, 40, 4, |x, _| x > 70);
        let (m, fallback) = fuse_masks(None, Some(&tracker), None).unwrap();
        assert_eq!(m, tracker);
        assert!(fallback);
        assert!(fuse_masks(None, None, None).is_none());
    }

    #[test]
    fn a_person_is_a_person_if_either_sees_them() {
        // The segmentation sees someone on the left; the projection-aware mask a camouflaged
        // person in the middle.
        let seg = mask(80, 40, 3, |x, _| x < 10);
        let p = projection(|x, _| (18..22).contains(&x));
        let (m, _) = fuse_masks(Some(&seg), None, Some(&p)).unwrap();
        assert_eq!((m.width, m.height), (80, 40), "on the segmentation's grid");
        assert!(m.at(Vec2::new(0.05, 0.5)) > 0.9, "segmentation");
        assert!(m.at(Vec2::new(0.5, 0.5)) > 0.9, "projection-aware");
        assert!(m.at(Vec2::new(0.3, 0.5)) < 0.1, "nobody");
        assert_ne!(m.counter, seg.counter, "a new mask");
    }

    #[test]
    fn inside_the_footprint_the_tracker_gives_way() {
        // The tracker is fooled by the projection (all on); outside the lit area it is kept.
        let tracker = mask(80, 40, 4, |_, _| true);
        let p = projection(|x, _| (18..22).contains(&x));
        let (m, fallback) = fuse_masks(None, Some(&tracker), Some(&p)).unwrap();
        assert!(fallback);
        assert!(m.at(Vec2::new(0.2, 0.5)) < 0.1, "inside: the projection-aware mask decides");
        assert!(m.at(Vec2::new(0.5, 0.5)) > 0.9);
        assert!(m.at(Vec2::new(0.9, 0.5)) > 0.9, "outside: the tracker's mask");
        let (alone, _) = fuse_masks(None, None, Some(&p)).unwrap();
        assert_eq!((alone.width, alone.height), (40, 20), "on its own grid without another mask");
    }
}
