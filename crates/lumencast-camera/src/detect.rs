//! Finding a projected calibration dot in a camera picture: the picture with the dot lit minus
//! a picture of the same scene with it off (the dark frame), thresholded, and the weighted
//! centre of the brightest blob. One plain dot at a time and a single global solve afterwards;
//! no structured light or coded patterns.

/// A grey picture (one byte per pixel, top row first).
#[derive(Clone, Debug, PartialEq)]
pub struct Luma {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Luma {
    /// The brightness of an RGBA8 picture (Rec. 601 weights).
    pub fn from_rgba(rgba: &[u8], width: u32, height: u32) -> Self {
        let data = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .take(width as usize * height as usize)
            .map(|p| ((77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32) >> 8) as u8)
            .collect();
        Self { width, height, data }
    }
}

/// A dot found in the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blob {
    /// Its centre, normalised 0..1 in the picture as the camera sees it.
    pub centre: (f32, f32),
    /// Pixels brighter than the threshold.
    pub area: usize,
    /// How much brighter than the dark frame its brightest pixel is (0..255).
    pub contrast: u8,
}

/// Why no dot was found.
#[derive(Clone, Debug, PartialEq)]
pub enum DotError {
    /// The pictures are not the same size.
    SizeChanged,
    /// Nothing got brighter enough: the camera does not see the dot (or the room is too bright).
    TooDim { contrast: u8 },
    /// A large part of the picture changed: someone moved, or the camera changed its exposure.
    TooMuchChanged,
    /// Two bright spots: a reflection, or something else lit up.
    TwoSpots,
}

impl std::fmt::Display for DotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DotError::SizeChanged => write!(f, "the camera picture changed size"),
            DotError::TooDim { contrast } => write!(
                f,
                "the camera does not see the dot (it got only {contrast} levels brighter); point the camera at the \
                 projection, or dim the room"
            ),
            DotError::TooMuchChanged => write!(
                f,
                "too much of the picture changed; keep still and turn off the camera's automatic exposure if you can"
            ),
            DotError::TwoSpots => write!(f, "two bright spots changed; cover shiny surfaces or move the camera"),
        }
    }
}

/// The fewest levels a dot must be brighter than the dark frame.
pub const MIN_CONTRAST: u8 = 30;

/// Finds the one dot that lit up between `dark` and `lit`.
pub fn find_dot(dark: &Luma, lit: &Luma) -> Result<Blob, DotError> {
    if (dark.width, dark.height) != (lit.width, lit.height) || dark.data.len() != lit.data.len() {
        return Err(DotError::SizeChanged);
    }
    let (w, h) = (lit.width as usize, lit.height as usize);
    let diff: Vec<u8> = lit.data.iter().zip(&dark.data).map(|(l, d)| l.saturating_sub(*d)).collect();
    let peak = diff.iter().copied().max().unwrap_or(0);
    if peak < MIN_CONTRAST {
        return Err(DotError::TooDim { contrast: peak });
    }
    let threshold = (peak / 2).max(MIN_CONTRAST / 2);
    let mut seen = vec![false; diff.len()];
    // (mass, area, sum x, sum y) of each bright blob (4-connected).
    let mut blobs: Vec<(f64, usize, f64, f64)> = Vec::new();
    let mut stack = Vec::new();
    for start in 0..diff.len() {
        if seen[start] || diff[start] < threshold {
            continue;
        }
        let mut b = (0.0, 0usize, 0.0, 0.0);
        seen[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            let m = diff[i] as f64 - threshold as f64 + 1.0;
            b.0 += m;
            b.1 += 1;
            b.2 += m * (x as f64 + 0.5);
            b.3 += m * (y as f64 + 0.5);
            let mut visit = |j: usize| {
                if !seen[j] && diff[j] >= threshold {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < w {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - w);
            }
            if y + 1 < h {
                visit(i + w);
            }
        }
        blobs.push(b);
    }
    blobs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let best = blobs[0];
    if best.1 * 50 > w * h {
        return Err(DotError::TooMuchChanged);
    }
    if blobs.get(1).is_some_and(|second| second.0 > 0.4 * best.0) {
        return Err(DotError::TwoSpots);
    }
    Ok(Blob {
        centre: ((best.2 / best.0 / w as f64) as f32, (best.3 / best.0 / h as f64) as f32),
        area: best.1,
        contrast: peak,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dim, noisy room picture.
    fn room(w: u32, h: u32) -> Luma {
        let mut seed = 99u32;
        let data = (0..w * h)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (20 + (i % w) / 40 + (seed >> 28)) as u8
            })
            .collect();
        Luma { width: w, height: h, data }
    }

    /// `base` with soft round dots of radius `r` pixels added at `at` (pixel coordinates).
    fn with_dots(base: &Luma, at: &[(f32, f32)], r: f32, gain: f32) -> Luma {
        let mut out = base.clone();
        for (i, v) in out.data.iter_mut().enumerate() {
            let (x, y) = ((i as u32 % base.width) as f32 + 0.5, (i as u32 / base.width) as f32 + 0.5);
            let add: f32 = at.iter().map(|(cx, cy)| (1.0 - ((x - cx).hypot(y - cy) / r).powi(2)).max(0.0) * gain).sum();
            *v = (*v as f32 + add).min(255.0) as u8;
        }
        out
    }

    #[test]
    fn a_dot_is_found_to_a_fraction_of_a_pixel() {
        let dark = room(320, 180);
        let at = (201.3, 77.8);
        let blob = find_dot(&dark, &with_dots(&dark, &[at], 6.0, 160.0)).unwrap();
        let got = (blob.centre.0 * 320.0, blob.centre.1 * 180.0);
        assert!((got.0 - at.0).abs() < 0.3 && (got.1 - at.1).abs() < 0.3, "{got:?} vs {at:?}");
        assert!(blob.area > 30 && blob.contrast > 100, "{blob:?}");
    }

    #[test]
    fn missing_doubled_or_noisy_dots_are_refused() {
        let dark = room(320, 180);
        assert!(matches!(find_dot(&dark, &dark), Err(DotError::TooDim { .. })));
        assert!(matches!(
            find_dot(&dark, &with_dots(&dark, &[(100.0, 50.0)], 6.0, 12.0)),
            Err(DotError::TooDim { .. })
        ));
        let two = with_dots(&dark, &[(60.0, 60.0), (250.0, 120.0)], 6.0, 150.0);
        assert_eq!(find_dot(&dark, &two), Err(DotError::TwoSpots));
        let bright = Luma { data: dark.data.iter().map(|v| v.saturating_add(90)).collect(), ..dark.clone() };
        assert_eq!(find_dot(&dark, &bright), Err(DotError::TooMuchChanged), "the exposure jumped");
        let small = Luma { width: 10, height: 10, data: vec![0; 100] };
        assert_eq!(find_dot(&small, &dark), Err(DotError::SizeChanged));
        let rgba: Vec<u8> = [255u8, 0, 0, 255, 0, 255, 0, 255].to_vec();
        assert_eq!(Luma::from_rgba(&rgba, 2, 1).data, vec![76, 149]);
    }
}
