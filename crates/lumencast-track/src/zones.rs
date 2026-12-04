//! Ignore zones: polygons in normalized camera space rasterised onto the working grid.

use glam::Vec2;

/// Sets `out[i] = 1` for every grid cell whose centre lies in any zone (even-odd rule), else 0.
pub(crate) fn rasterize(zones: &[Vec<Vec2>], gw: usize, gh: usize, out: &mut [u8]) {
    out.fill(0);
    for zone in zones {
        let (lo, hi) = zone.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let y0 = ((lo.y * gh as f32).floor().max(0.0) as usize).min(gh);
        let y1 = ((hi.y * gh as f32).ceil().max(0.0) as usize).min(gh);
        let x0 = ((lo.x * gw as f32).floor().max(0.0) as usize).min(gw);
        let x1 = ((hi.x * gw as f32).ceil().max(0.0) as usize).min(gw);
        for y in y0..y1 {
            for x in x0..x1 {
                let p = Vec2::new((x as f32 + 0.5) / gw as f32, (y as f32 + 0.5) / gh as f32);
                if inside(zone, p) {
                    out[y * gw + x] = 1;
                }
            }
        }
    }
}

/// Even-odd point-in-polygon test.
pub(crate) fn inside(poly: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    let mut j = poly.len() - 1;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[j];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
        j = i;
    }
    odd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_zone_covers_its_cells_only() {
        let zone = vec![Vec2::new(0.25, 0.25), Vec2::new(0.75, 0.25), Vec2::new(0.75, 0.75), Vec2::new(0.25, 0.75)];
        let mut out = vec![0; 8 * 8];
        rasterize(&[zone], 8, 8, &mut out);
        let set: usize = out.iter().map(|&v| v as usize).sum();
        assert_eq!(set, 16);
        assert_eq!(out[2 * 8 + 2], 1);
        assert_eq!(out[8 + 1], 0);
    }

    #[test]
    fn zones_outside_the_frame_are_clipped() {
        let zone = vec![Vec2::new(-1.0, -1.0), Vec2::new(2.0, -1.0), Vec2::new(0.5, 3.0)];
        let mut out = vec![0; 4 * 4];
        rasterize(&[zone], 4, 4, &mut out);
        assert!(out.iter().all(|&v| v == 1));
    }
}
