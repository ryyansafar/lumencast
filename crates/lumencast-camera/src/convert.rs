//! Raw camera buffers to RGBA. Rows may be padded (the stride is worked out from the buffer
//! length), and a short or broken buffer is an error, never a panic.

use nokhwa::utils::FrameFormat;

/// Every raw format this crate can turn into RGBA.
pub const SUPPORTED: [FrameFormat; 6] = [
    FrameFormat::YUYV,
    FrameFormat::MJPEG,
    FrameFormat::NV12,
    FrameFormat::RAWRGB,
    FrameFormat::RAWBGR,
    FrameFormat::GRAY,
];

/// Converts one raw picture of `width` x `height` to tightly packed RGBA8 in `out` (resized as
/// needed). Returns the picture size, which for MJPEG comes from the JPEG itself.
pub fn to_rgba(
    format: FrameFormat,
    data: &[u8],
    width: u32,
    height: u32,
    out: &mut Vec<u8>,
) -> Result<(u32, u32), String> {
    if format == FrameFormat::MJPEG {
        return mjpeg(data, out);
    }
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return Err("the camera sent an empty picture".into());
    }
    out.resize(w * h * 4, 255);
    match format {
        FrameFormat::YUYV => yuyv(data, w, h, out)?,
        FrameFormat::NV12 => nv12(data, w, h, out)?,
        FrameFormat::RAWRGB => packed(data, w, h, out, 3, [0, 1, 2])?,
        FrameFormat::RAWBGR => packed(data, w, h, out, 3, [2, 1, 0])?,
        FrameFormat::GRAY => packed(data, w, h, out, 1, [0, 0, 0])?,
        FrameFormat::MJPEG => unreachable!("handled above"),
    }
    Ok((width, height))
}

/// Bytes per row of a buffer holding `rows` rows of at least `row` bytes each.
fn stride(len: usize, rows: usize, row: usize) -> Result<usize, String> {
    let stride = len / rows.max(1);
    if stride < row {
        Err(format!("the camera picture is too small ({len} bytes for {rows} rows of {row} bytes)"))
    } else {
        Ok(stride)
    }
}

/// BT.601 video-range YCbCr to RGB (the usual webcam encoding), written as RGBA.
#[inline]
fn ycc(y: u8, u: i32, v: i32, d: &mut [u8]) {
    let c = (i32::from(y) - 16) * 298;
    d[0] = ((c + 409 * v + 128) >> 8).clamp(0, 255) as u8;
    d[1] = ((c - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
    d[2] = ((c + 516 * u + 128) >> 8).clamp(0, 255) as u8;
    d[3] = 255;
}

fn yuyv(data: &[u8], w: usize, h: usize, out: &mut [u8]) -> Result<(), String> {
    let row = w * 2;
    let stride = stride(data.len(), h, row)?;
    for (src, dst) in data.chunks(stride).take(h).zip(out.chunks_exact_mut(w * 4)) {
        for (s, d) in src[..row].as_chunks::<4>().0.iter().zip(dst.as_chunks_mut::<8>().0) {
            let (u, v) = (i32::from(s[1]) - 128, i32::from(s[3]) - 128);
            ycc(s[0], u, v, &mut d[..4]);
            ycc(s[2], u, v, &mut d[4..]);
        }
    }
    Ok(())
}

fn nv12(data: &[u8], w: usize, h: usize, out: &mut [u8]) -> Result<(), String> {
    let stride = stride(data.len(), h + h.div_ceil(2), w)?;
    let (luma, chroma) = data.split_at(stride * h);
    for (y, dst) in out.chunks_exact_mut(w * 4).enumerate() {
        let yrow = &luma[y * stride..y * stride + w];
        let uv = &chroma[(y / 2) * stride..];
        for (x, d) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let i = x & !1;
            let (u, v) = (i32::from(uv[i]) - 128, i32::from(uv[(i + 1).min(w - 1)]) - 128);
            ycc(yrow[x], u, v, d);
        }
    }
    Ok(())
}

/// RGB, BGR (3 bytes) or grey (1 byte) pixels; `order` picks the source byte for R, G and B.
fn packed(data: &[u8], w: usize, h: usize, out: &mut [u8], bytes: usize, order: [usize; 3]) -> Result<(), String> {
    let stride = stride(data.len(), h, w * bytes)?;
    for (src, dst) in data.chunks(stride).take(h).zip(out.chunks_exact_mut(w * 4)) {
        for (s, d) in src[..w * bytes].chunks_exact(bytes).zip(dst.as_chunks_mut::<4>().0) {
            d.copy_from_slice(&[s[order[0]], s[order[1]], s[order[2]], 255]);
        }
    }
    Ok(())
}

fn mjpeg(data: &[u8], out: &mut Vec<u8>) -> Result<(u32, u32), String> {
    let img = image::load_from_memory_with_format(data, image::ImageFormat::Jpeg)
        .map_err(|e| format!("could not decode the camera's JPEG picture: {e}"))?
        .into_rgba8();
    let size = img.dimensions();
    *out = img.into_raw();
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(out: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * w + x) * 4;
        [out[i], out[i + 1], out[i + 2], out[i + 3]]
    }

    #[test]
    fn yuyv_white_black_and_red_with_padded_rows() {
        // 4x2 picture, rows padded from 8 to 12 bytes: white | black on row 0, red | grey on row 1.
        let mut data = vec![0u8; 24];
        data[..8].copy_from_slice(&[235, 128, 235, 128, 16, 128, 16, 128]);
        data[12..20].copy_from_slice(&[81, 90, 81, 240, 126, 128, 126, 128]);
        let mut out = Vec::new();
        assert_eq!(to_rgba(FrameFormat::YUYV, &data, 4, 2, &mut out), Ok((4, 2)));
        assert_eq!(out.len(), 4 * 2 * 4);
        assert_eq!(px(&out, 4, 0, 0), [255, 255, 255, 255]);
        assert_eq!(px(&out, 4, 3, 0), [0, 0, 0, 255]);
        let red = px(&out, 4, 1, 1);
        assert!(red[0] > 240 && red[1] < 10 && red[2] < 10, "{red:?}");
        let grey = px(&out, 4, 2, 1);
        assert!(grey[..3].iter().all(|c| (120..=135).contains(c)), "{grey:?}");
    }

    #[test]
    fn nv12_and_packed_formats() {
        // 2x2 NV12: all luma 235, one chroma pair (neutral) -> white.
        let data = [235, 235, 235, 235, 128, 128];
        let mut out = Vec::new();
        to_rgba(FrameFormat::NV12, &data, 2, 2, &mut out).unwrap();
        assert!(out.chunks(4).all(|p| p == [255, 255, 255, 255]), "{out:?}");
        to_rgba(FrameFormat::RAWBGR, &[1, 2, 3, 4, 5, 6], 2, 1, &mut out).unwrap();
        assert_eq!(out, [3, 2, 1, 255, 6, 5, 4, 255]);
        to_rgba(FrameFormat::RAWRGB, &[1, 2, 3, 4, 5, 6], 2, 1, &mut out).unwrap();
        assert_eq!(out, [1, 2, 3, 255, 4, 5, 6, 255]);
        to_rgba(FrameFormat::GRAY, &[7, 9], 2, 1, &mut out).unwrap();
        assert_eq!(out, [7, 7, 7, 255, 9, 9, 9, 255]);
    }

    #[test]
    fn mjpeg_is_decoded_with_its_own_size() {
        let img = image::RgbImage::from_pixel(8, 6, image::Rgb([200, 30, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95).encode_image(&img).unwrap();
        let mut out = Vec::new();
        assert_eq!(to_rgba(FrameFormat::MJPEG, &jpeg, 1280, 720, &mut out), Ok((8, 6)));
        assert_eq!(out.len(), 8 * 6 * 4);
        assert!(out[0] > 180 && out[1] < 60, "{:?}", &out[..4]);
    }

    #[test]
    fn short_or_broken_buffers_are_errors() {
        let mut out = Vec::new();
        assert!(to_rgba(FrameFormat::YUYV, &[0; 10], 4, 2, &mut out).unwrap_err().contains("too small"));
        assert!(to_rgba(FrameFormat::NV12, &[0; 5], 2, 2, &mut out).is_err());
        assert!(to_rgba(FrameFormat::YUYV, &[], 0, 0, &mut out).is_err());
        assert!(to_rgba(FrameFormat::MJPEG, b"not a jpeg", 2, 2, &mut out).unwrap_err().contains("JPEG"));
    }
}
