//! Pixel copies: BGRA (what the decoder hands out, rows padded) to tightly packed RGBA, turned
//! to how the clip is shown.

/// Swaps the red and blue bytes of one pixel read as a little-endian `u32` (BGRA <-> RGBA).
#[inline(always)]
fn swap_rb(v: u32) -> u32 {
    (v & 0xFF00_FF00) | ((v >> 16) & 0xFF) | ((v & 0xFF) << 16)
}

/// Copies a `width` x `height` picture of 4-byte pixels with rows `stride` bytes apart into
/// `out` (tightly packed), swapping red and blue and rotating it clockwise by `rotation`
/// degrees (0, 90, 180 or 270). Returns the size of the result.
pub(crate) fn swizzle(
    src: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    rotation: u32,
    out: &mut Vec<u8>,
) -> (u32, u32) {
    let n = width * height * 4;
    if out.len() != n {
        out.resize(n, 0);
    }
    let px = |x: usize, y: usize| {
        let i = y * stride + x * 4;
        swap_rb(u32::from_le_bytes([src[i], src[i + 1], src[i + 2], src[i + 3]]))
    };
    match rotation {
        90 | 270 => {
            // The result is `height` wide and `width` tall.
            for (y2, row) in out.chunks_exact_mut(height * 4).enumerate() {
                for (x2, dst) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let v = if rotation == 90 { px(y2, height - 1 - x2) } else { px(width - 1 - y2, x2) };
                    *dst = v.to_le_bytes();
                }
            }
            (height as u32, width as u32)
        }
        180 => {
            for (y2, row) in out.chunks_exact_mut(width * 4).enumerate() {
                for (x2, dst) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *dst = px(width - 1 - x2, height - 1 - y2).to_le_bytes();
                }
            }
            (width as u32, height as u32)
        }
        _ => {
            for (y, row) in out.chunks_exact_mut(width * 4).enumerate() {
                let line = &src[y * stride..y * stride + width * 4];
                for (dst, s) in row.as_chunks_mut::<4>().0.iter_mut().zip(line.as_chunks::<4>().0) {
                    *dst = swap_rb(u32::from_le_bytes(*s)).to_le_bytes();
                }
            }
            (width as u32, height as u32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3x2 BGRA picture, rows padded to 16 bytes; pixel (x, y) has blue = 10y + x, red = 99.
    fn picture() -> Vec<u8> {
        let mut src = vec![0xEE; 16 * 2];
        for y in 0..2 {
            for x in 0..3 {
                let i = y * 16 + x * 4;
                src[i..i + 4].copy_from_slice(&[(10 * y + x) as u8, 7, 99, 255]);
            }
        }
        src
    }

    /// The blue values (now third in each pixel) row by row.
    fn blues(out: &[u8]) -> Vec<u8> {
        out.as_chunks::<4>().0.iter().map(|p| p[2]).collect()
    }

    #[test]
    fn swaps_red_and_blue_and_drops_row_padding() {
        let mut out = Vec::new();
        assert_eq!(swizzle(&picture(), 3, 2, 16, 0, &mut out), (3, 2));
        assert_eq!(&out[..4], &[99, 7, 0, 255]);
        assert_eq!(blues(&out), [0, 1, 2, 10, 11, 12]);
    }

    #[test]
    fn rotates_clockwise() {
        let mut out = Vec::new();
        assert_eq!(swizzle(&picture(), 3, 2, 16, 90, &mut out), (2, 3));
        assert_eq!(blues(&out), [10, 0, 11, 1, 12, 2]);
        assert_eq!(swizzle(&picture(), 3, 2, 16, 180, &mut out), (3, 2));
        assert_eq!(blues(&out), [12, 11, 10, 2, 1, 0]);
        assert_eq!(swizzle(&picture(), 3, 2, 16, 270, &mut out), (2, 3));
        assert_eq!(blues(&out), [2, 12, 1, 11, 0, 10]);
    }
}
