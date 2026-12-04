//! Helpers of the projector guides: the 5 x 7 bitmap font of their labels and the
//! triangulation of the translucent fills (ear clipping, so concave outlines fill correctly).

use glam::Vec2;

/// Glyph height in cells (glyphs are 5 wide), and the advance from one character to the next.
pub const GLYPH_H: f32 = 7.0;
pub const ADVANCE: f32 = 6.0;

/// 5 x 7 glyphs, one row per byte from the top, bit 4 = leftmost cell. Lowercase letters are
/// drawn as capitals; characters without a glyph are skipped (they still take their place).
pub fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c.to_ascii_uppercase() {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ' ' => [0; 7],
        _ => return None,
    })
}

/// Size in cells of a line of text.
pub fn text_cells(text: &str) -> Vec2 {
    let n = text.chars().count() as f32;
    Vec2::new((n * ADVANCE - 1.0).max(0.0), GLYPH_H)
}

/// The lit runs of `text` as (column, row, length) in cells: one run per horizontal stretch of
/// lit cells, so a label is a few dozen boxes rather than hundreds.
pub fn text_runs(text: &str) -> Vec<(f32, f32, f32)> {
    let mut out = Vec::new();
    for (i, c) in text.chars().enumerate() {
        let Some(rows) = glyph(c) else { continue };
        let x0 = i as f32 * ADVANCE;
        for (row, bits) in rows.iter().enumerate() {
            let mut col = 0;
            while col < 5 {
                if bits & (0x10 >> col) == 0 {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < 5 && bits & (0x10 >> col) != 0 {
                    col += 1;
                }
                out.push((x0 + start as f32, row as f32, (col - start) as f32));
            }
        }
    }
    out
}

fn cross(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}

fn inside_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// Triangles covering the simple polygon `pts` (either winding). An outline that crosses itself
/// has no ears left at some point; the rest is then filled as a fan.
pub fn triangulate(pts: &[Vec2]) -> Vec<[Vec2; 3]> {
    if pts.len() < 3 {
        return Vec::new();
    }
    let area: f32 = (0..pts.len()).map(|i| pts[i].perp_dot(pts[(i + 1) % pts.len()])).sum();
    let ccw = area >= 0.0;
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let mut out = Vec::with_capacity(pts.len() - 2);
    while idx.len() > 3 {
        let n = idx.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (pts[idx[(i + n - 1) % n]], pts[idx[i]], pts[idx[(i + 1) % n]]);
            let convex = if ccw { cross(a, b, c) > 0.0 } else { cross(a, b, c) < 0.0 };
            convex
                && idx.iter().all(|&j| {
                    let p = pts[j];
                    p == a || p == b || p == c || !inside_triangle(p, a, b, c)
                })
        });
        let Some(i) = ear else { break };
        out.push([pts[idx[(i + n - 1) % n]], pts[idx[i]], pts[idx[(i + 1) % n]]]);
        idx.remove(i);
    }
    for i in 1..idx.len().saturating_sub(1) {
        out.push([pts[idx[0]], pts[idx[i]], pts[idx[i + 1]]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(t: &[Vec2; 3]) -> f32 {
        cross(t[0], t[1], t[2]).abs() / 2.0
    }

    #[test]
    fn concave_outlines_are_covered_exactly() {
        let v = Vec2::new;
        // An L shape (area 3) in both windings.
        let l = [v(0.0, 0.0), v(2.0, 0.0), v(2.0, 1.0), v(1.0, 1.0), v(1.0, 2.0), v(0.0, 2.0)];
        for pts in [l.to_vec(), l.iter().rev().copied().collect()] {
            let tris = triangulate(&pts);
            assert_eq!(tris.len(), 4);
            assert!((tris.iter().map(area).sum::<f32>() - 3.0).abs() < 1e-5);
            assert!(!tris.iter().any(|t| inside_triangle(v(1.5, 1.5), t[0], t[1], t[2])), "the notch stays empty");
        }
        assert!(triangulate(&[v(0.0, 0.0), v(1.0, 0.0)]).is_empty());
    }

    #[test]
    fn text_is_drawn_from_runs_of_lit_cells() {
        assert_eq!(text_cells("TL"), Vec2::new(11.0, 7.0));
        let runs = text_runs("T");
        assert_eq!(runs[0], (0.0, 0.0, 5.0), "the bar of the T is one run");
        assert_eq!(runs.len(), 7);
        assert!(text_runs("x 12, y-3").len() > 10, "lowercase x and y, digits and punctuation draw");
        assert!(text_runs("?").is_empty());
    }
}
