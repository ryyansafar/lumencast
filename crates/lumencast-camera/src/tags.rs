//! AprilTags (family 36h11) in camera pictures, for tap mode: a printed tag held on the spot
//! the projector points at tells the camera exactly where that spot is. Uses the `apriltag`
//! crate (BSD-2-Clause, the C library built from its bundled sources). Not available on
//! Windows yet: the C library needs pthreads there ([`AVAILABLE`] is false and
//! [`TagFinder::new`] says so).

use crate::detect::Luma;

/// True when this build can find tags.
pub const AVAILABLE: bool = cfg!(not(target_os = "windows"));

/// The tag family Lumencast prints and looks for.
pub const FAMILY: &str = "tag36h11";

/// A tag found in a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag {
    pub id: u32,
    /// Its centre, normalised 0..1 in the picture as the camera sees it.
    pub centre: (f32, f32),
    /// Its corners, normalised.
    pub corners: [(f32, f32); 4],
    /// How clearly it was decoded (higher is better; below about 30 is doubtful).
    pub margin: f32,
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    /// A tag detector, kept between pictures (creating one is not free).
    pub struct TagFinder {
        detector: apriltag::Detector,
    }

    impl TagFinder {
        pub fn new() -> Result<Self, String> {
            let mut detector = apriltag::DetectorBuilder::new()
                .add_family_bits(apriltag::Family::tag_36h11(), 1)
                .build()
                .map_err(|e| format!("could not start the AprilTag detector: {e}"))?;
            // Half resolution for finding the squares: fast at 720p, still precise corners.
            detector.set_decimation(2.0);
            detector.set_thread_number(2);
            Ok(Self { detector })
        }

        /// Every 36h11 tag clearly seen in the picture.
        pub fn find(&mut self, luma: &Luma) -> Vec<Tag> {
            let (w, h) = (luma.width as usize, luma.height as usize);
            if w == 0 || h == 0 || luma.data.len() < w * h {
                return Vec::new();
            }
            let Ok(mut img) = apriltag::Image::zeros_with_alignment(w, h, apriltag::image_buf::DEFAULT_ALIGNMENT_U8)
            else {
                return Vec::new();
            };
            let stride = img.stride();
            let buf = img.as_slice_mut();
            for (y, row) in luma.data.chunks(w).take(h).enumerate() {
                buf[y * stride..y * stride + w].copy_from_slice(row);
            }
            let norm = |p: [f64; 2]| ((p[0] / w as f64) as f32, (p[1] / h as f64) as f32);
            self.detector
                .detect(&img)
                .into_iter()
                .filter(|d| d.hamming() <= 1 && d.decision_margin() > 20.0)
                .map(|d| Tag {
                    id: d.id() as u32,
                    centre: norm(d.center()),
                    corners: d.corners().map(norm),
                    margin: d.decision_margin(),
                })
                .collect()
        }
    }

    /// The picture of tag `id`: `side` × `side` cells, true where it is black (the outer ring
    /// of cells is the white border).
    pub fn cells(id: u32) -> Option<(usize, Vec<bool>)> {
        // SAFETY: the family is created and destroyed here; `apriltag_to_image` returns a new
        // image (or null for an id the family does not have), read within its bounds and then
        // destroyed.
        unsafe {
            let family = apriltag_sys::tag36h11_create();
            if family.is_null() {
                return None;
            }
            let out = if id < (*family).ncodes {
                let img = apriltag_sys::apriltag_to_image(family, id as i32);
                if img.is_null() {
                    None
                } else {
                    let (w, h, stride) = ((*img).width as usize, (*img).height as usize, (*img).stride as usize);
                    let data = std::slice::from_raw_parts((*img).buf, stride * h);
                    let cells =
                        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| data[y * stride + x] < 128);
                    let cells: Vec<bool> = cells.collect();
                    apriltag_sys::image_u8_destroy(img);
                    (w == h).then_some((w, cells))
                }
            } else {
                None
            };
            apriltag_sys::tag36h11_destroy(family);
            out
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;

    /// Not available on Windows yet.
    pub struct TagFinder;

    impl TagFinder {
        pub fn new() -> Result<Self, String> {
            Err("AprilTag detection is not available on Windows yet; capture with Space instead".into())
        }

        pub fn find(&mut self, _luma: &Luma) -> Vec<Tag> {
            Vec::new()
        }
    }

    pub fn cells(_id: u32) -> Option<(usize, Vec<bool>)> {
        None
    }
}

pub use imp::{cells, TagFinder};

/// A printable sheet of tags as SVG: `ids` in a grid on an A4 page, each `size_mm` wide
/// (border included), with its number under it.
pub fn sheet_svg(ids: &[u32], size_mm: f32) -> Option<String> {
    let mut out = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"210mm\" height=\"297mm\" viewBox=\"0 0 210 297\">\n\
         <rect width=\"210\" height=\"297\" fill=\"white\"/>\n\
         <text x=\"105\" y=\"14\" font-family=\"Helvetica, Arial, sans-serif\" font-size=\"5\" text-anchor=\"middle\">\
         Lumencast tap tags (AprilTag 36h11). Print at 100 % (no fit to page). Hold one flat on the spot.</text>\n",
    );
    let cols = ((210.0 - 20.0) / (size_mm + 10.0)).floor().max(1.0) as usize;
    for (k, id) in ids.iter().enumerate() {
        let (side, cells) = cells(*id)?;
        let cell = size_mm / side as f32;
        let (x0, y0) = (15.0 + (k % cols) as f32 * (size_mm + 10.0), 24.0 + (k / cols) as f32 * (size_mm + 16.0));
        for (i, black) in cells.iter().enumerate() {
            if *black {
                let (x, y) = (x0 + (i % side) as f32 * cell, y0 + (i / side) as f32 * cell);
                out.push_str(&format!(
                    "<rect x=\"{x:.3}\" y=\"{y:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"black\"/>\n",
                    cell + 0.01,
                    cell + 0.01
                ));
            }
        }
        out.push_str(&format!(
            "<rect x=\"{x0:.3}\" y=\"{y0:.3}\" width=\"{size_mm}\" height=\"{size_mm}\" fill=\"none\" stroke=\"#bbb\" \
             stroke-width=\"0.2\" stroke-dasharray=\"1 1\"/>\n<text x=\"{:.3}\" y=\"{:.3}\" font-family=\"Helvetica, \
             Arial, sans-serif\" font-size=\"4\" text-anchor=\"middle\">tag {id}</text>\n",
            x0 + size_mm / 2.0,
            y0 + size_mm + 6.0
        ));
    }
    out.push_str("</svg>\n");
    Some(out)
}

#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use super::*;

    /// Draws tag `id` with `px` pixels per cell at (`x0`, `y0`) on a grey picture.
    fn picture(id: u32, px: usize, x0: usize, y0: usize) -> Luma {
        let (side, cells) = cells(id).expect("the family has this tag");
        let (w, h) = (480usize, 320usize);
        let mut data = vec![150u8; w * h];
        for (i, black) in cells.iter().enumerate() {
            let (cx, cy) = (i % side, i / side);
            for y in 0..px {
                for x in 0..px {
                    data[(y0 + cy * px + y) * w + x0 + cx * px + x] = if *black { 10 } else { 245 };
                }
            }
        }
        Luma { width: w as u32, height: h as u32, data }
    }

    #[test]
    fn a_printed_tag_is_found_where_it_is() {
        let (side, cells) = cells(3).unwrap();
        assert_eq!(side, 10, "36h11: 8 cells plus a white border");
        assert!(cells.iter().filter(|b| **b).count() > 30);
        let mut finder = TagFinder::new().unwrap();
        let tags = finder.find(&picture(3, 12, 130, 90));
        assert_eq!(tags.len(), 1, "{tags:?}");
        let centre = (tags[0].centre.0 * 480.0, tags[0].centre.1 * 320.0);
        assert_eq!(tags[0].id, 3);
        assert!((centre.0 - 190.0).abs() < 1.0 && (centre.1 - 150.0).abs() < 1.0, "{centre:?}");
        assert!(finder.find(&Luma { width: 480, height: 320, data: vec![150; 480 * 320] }).is_empty());
    }

    #[test]
    fn the_print_sheet_has_every_tag() {
        let svg = sheet_svg(&[0, 1, 2, 3], 80.0).unwrap();
        assert!(svg.starts_with("<svg") && svg.contains("tag 3") && svg.contains("100 %"));
        assert!(cells(100_000).is_none(), "36h11 has 587 tags");
    }
}
