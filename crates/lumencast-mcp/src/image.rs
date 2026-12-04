//! Frames as agents see them: decode, shrink to a sensible size and encode as PNG.

/// Widest image handed to an agent; larger frames are scaled down (keeping the aspect ratio).
pub const MAX_WIDTH: u32 = 1280;

/// A tightly packed RGBA8 image.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// Scales the frame down (area average) so it is at most `max_width` pixels wide.
    pub fn fit_width(self, max_width: u32) -> Frame {
        let (w, h) = (self.width as usize, self.height as usize);
        if self.width <= max_width || w == 0 || h == 0 {
            return self;
        }
        let nw = max_width.max(1) as usize;
        let nh = ((h * nw + w / 2) / w).max(1);
        let mut out = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1).min(h));
            for x in 0..nw {
                let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1).min(w));
                let mut sum = [0u32; 4];
                for sy in y0..y1 {
                    let row = &self.rgba[(sy * w + x0) * 4..(sy * w + x1) * 4];
                    for px in row.as_chunks::<4>().0 {
                        for c in 0..4 {
                            sum[c] += px[c] as u32;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                out.extend(sum.iter().map(|s| ((s + n / 2) / n) as u8));
            }
        }
        Frame { width: nw as u32, height: nh as u32, rgba: out }
    }

    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut enc = png::Encoder::new(&mut bytes, self.width, self.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| format!("could not encode the image: {e}"))?;
        writer.write_image_data(&self.rgba).map_err(|e| format!("could not encode the image: {e}"))?;
        writer.finish().map_err(|e| format!("could not encode the image: {e}"))?;
        Ok(bytes)
    }

    /// Decodes an 8-bit RGB or RGBA PNG (what lumencast hosts write).
    pub fn from_png(bytes: &[u8]) -> Result<Frame, String> {
        let bad = |e: png::DecodingError| format!("the snapshot is not a readable PNG: {e}");
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().map_err(bad)?;
        let size = reader.output_buffer_size().ok_or("the snapshot is too large")?;
        let mut buf = vec![0; size];
        let info = reader.next_frame(&mut buf).map_err(bad)?;
        buf.truncate(info.buffer_size());
        let rgba = match (info.color_type, info.bit_depth) {
            (png::ColorType::Rgba, png::BitDepth::Eight) => buf,
            (png::ColorType::Rgb, png::BitDepth::Eight) => {
                buf.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect()
            }
            other => return Err(format!("unsupported snapshot pixel format {other:?}")),
        };
        Ok(Frame { width: info.width, height: info.height, rgba })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker(w: u32, h: u32) -> Frame {
        let rgba =
            (0..w * h)
                .flat_map(|i| if (i % w + i / w).is_multiple_of(2) { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
        Frame { width: w, height: h, rgba: rgba.collect() }
    }

    #[test]
    fn small_frames_are_untouched() {
        let f = checker(64, 32);
        assert_eq!(f.clone().fit_width(MAX_WIDTH), f);
    }

    #[test]
    fn large_frames_shrink_keeping_aspect() {
        let f = checker(1920, 1080).fit_width(MAX_WIDTH);
        assert_eq!((f.width, f.height), (1280, 720));
        assert_eq!(f.rgba.len(), 1280 * 720 * 4);
        let f = checker(4, 2).fit_width(2);
        assert_eq!((f.width, f.height), (2, 1));
        assert_eq!(&f.rgba[..4], &[128, 0, 128, 255], "2x2 blocks of red and blue average to purple");
    }

    #[test]
    fn png_round_trip() {
        let f = checker(33, 17);
        let png = f.to_png().unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(Frame::from_png(&png).unwrap(), f);
        assert!(Frame::from_png(b"not a png").is_err());
    }
}
