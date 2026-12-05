//! "Ignore the projection", part one: how one camera sees one projector's light.
//!
//! The projector lights people with the same colours and patterns as the wall behind them, so
//! to the camera they melt into the picture. Knowing what the projector sends, and how the
//! camera sees that light, Lumencast can predict the picture of the empty lit wall and find
//! people as whatever does not match (`projection_subtract`).
//!
//! **The model.** Light adds up, so in linear light (sRGB decoded) the camera sees
//! `camera = ambient + M · projector`: `ambient` is the room's own light (the projector black)
//! and `M` a 3 × 3 matrix per block of the camera picture, whose columns are what the camera
//! sees for the projector's full red, green and blue. A matrix rather than one gain per channel
//! because projector primaries and camera filters overlap a lot (projector green shows up in the
//! camera's red and blue too); a per-channel gain would mispredict exactly the saturated colours
//! that make the best camouflage. It costs no extra calibration: black, red, green and blue fix
//! it, and white and a mid grey check it (and fit one tone-curve exponent for the projector and
//! camera together). Per block (a 32 × 18 grid, interpolated) because the projector's brightness
//! falls off towards its edges, the camera vignettes and the wall's colour changes slowly; the
//! runtime adds a per-pixel gain that learns fine detail of the wall by itself.
//!
//! The model is learned in the Align window ("Learn how the projection looks", about 3 s),
//! which also times the camera's delay, and is saved per projector and camera alignment.

use glam::DMat3;
use serde::{Deserialize, Serialize};

/// The model's grid over the camera picture (columns, rows); values are interpolated between
/// block centres.
pub const LIGHT_GRID: (u32, u32) = (32, 18);
/// The linear value of the mid grey pattern (sRGB 128).
const GREY_LINEAR: f32 = 0.2158;
/// A block responds to the projector when white adds at least this share of the strongest
/// block's response.
const LIT_SHARE: f32 = 0.1;

/// The pictures the projector shows while the model is learned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LightPattern {
    Black,
    White,
    Red,
    Green,
    Blue,
    Grey,
}

impl LightPattern {
    /// In the order they are shown: black first (the room's own light), grey last.
    pub const ALL: [LightPattern; 6] = [
        LightPattern::Black,
        LightPattern::White,
        LightPattern::Red,
        LightPattern::Green,
        LightPattern::Blue,
        LightPattern::Grey,
    ];

    /// The projector's colour (sRGB bytes).
    pub fn rgb(self) -> [u8; 3] {
        match self {
            LightPattern::Black => [0, 0, 0],
            LightPattern::White => [255, 255, 255],
            LightPattern::Red => [255, 0, 0],
            LightPattern::Green => [0, 255, 0],
            LightPattern::Blue => [0, 0, 255],
            LightPattern::Grey => [128, 128, 128],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LightPattern::Black => "black",
            LightPattern::White => "white",
            LightPattern::Red => "red",
            LightPattern::Green => "green",
            LightPattern::Blue => "blue",
            LightPattern::Grey => "grey",
        }
    }
}

/// sRGB byte → linear light, as a table.
pub fn srgb_table() -> &'static [f32; 256] {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0.0; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let c = i as f32 / 255.0;
            *v = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        }
        t
    })
}

/// Relative luminance of linear RGB.
pub fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// A camera picture averaged down to a grid: linear RGB per cell, top row first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridPicture {
    pub grid: (u32, u32),
    pub rgb: Vec<[f32; 3]>,
}

impl GridPicture {
    /// Averages an RGBA picture down to `grid` (`mirror`: flip it left to right first, so it is
    /// the picture tracking uses). Takes every `step`-th pixel of each cell (1: all of them).
    pub fn of(width: u32, height: u32, rgba: &[u8], mirror: bool, grid: (u32, u32), step: usize) -> GridPicture {
        let lut = srgb_table();
        let (w, h) = (width as usize, height as usize);
        let (gw, gh) = (grid.0.max(1) as usize, grid.1.max(1) as usize);
        let mut rgb = vec![[0.0; 3]; gw * gh];
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return GridPicture { grid: (gw as u32, gh as u32), rgb };
        }
        let step = step.max(1);
        for gy in 0..gh {
            let (y0, y1) = (gy * h / gh, ((gy + 1) * h / gh).max(gy * h / gh + 1).min(h));
            for gx in 0..gw {
                let (x0, x1) = (gx * w / gw, ((gx + 1) * w / gw).max(gx * w / gw + 1).min(w));
                let mut sum = [0.0f32; 3];
                let mut n = 0u32;
                for y in (y0..y1).step_by(step) {
                    for x in (x0..x1).step_by(step) {
                        let sx = if mirror { w - 1 - x } else { x };
                        let p = &rgba[(y * w + sx) * 4..(y * w + sx) * 4 + 3];
                        for c in 0..3 {
                            sum[c] += lut[p[c] as usize];
                        }
                        n += 1;
                    }
                }
                let n = n.max(1) as f32;
                rgb[gy * gw + gx] = [sum[0] / n, sum[1] / n, sum[2] / n];
            }
        }
        GridPicture { grid: (gw as u32, gh as u32), rgb }
    }

    /// Mean luminance over the whole picture.
    pub fn mean_luma(&self) -> f32 {
        self.rgb.iter().map(|c| luma(*c)).sum::<f32>() / self.rgb.len().max(1) as f32
    }
}

/// How one camera sees one projector's light (see the module notes).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightModel {
    pub projector: u32,
    /// `None`: the first camera found.
    pub camera: Option<String>,
    pub grid: (u32, u32),
    /// Linear camera light per block with the projector black: the room's own light.
    pub ambient: Vec<[f32; 3]>,
    /// Per block, a row-major 3 × 3 matrix: the camera light added per unit of projector red,
    /// green and blue (its columns).
    pub response: Vec<[f32; 9]>,
    /// The projector's and camera's tone curves together: the projector's light is the sRGB
    /// decoded value to this power.
    pub gamma: f32,
    /// Seconds from a frame being drawn to the camera picture showing it.
    pub latency_s: f32,
    /// The same in frames drawn, at the rate measured while learning.
    pub latency_frames: f32,
    /// How well the model predicted the white and grey pictures: mean error as a share of the
    /// projector's light.
    pub fit_error: f32,
    /// The camera alignment it was learned with ([`alignment_key`]).
    pub alignment: u64,
    /// Share of the camera picture the projector lights.
    pub footprint: f32,
}

impl Default for LightModel {
    fn default() -> Self {
        Self {
            projector: 1,
            camera: None,
            grid: LIGHT_GRID,
            ambient: Vec::new(),
            response: Vec::new(),
            gamma: 1.0,
            latency_s: 0.1,
            latency_frames: 6.0,
            fit_error: 0.0,
            alignment: 0,
            footprint: 0.0,
        }
    }
}

/// A stable key of an alignment's homography (the same on every run and build), so a model is
/// only used with the alignment it was learned with.
pub fn alignment_key(m: &DMat3) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in m.to_cols_array() {
        for b in ((v * 1e5).round() as i64).to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// Scales every capture to the typical exposure (the median), measured on blocks the projector
/// does not light: a camera with automatic exposure brightens on black and darkens on white.
fn exposure_corrected(caps: &mut [(LightPattern, GridPicture)], unlit: &[bool]) {
    let n = unlit.iter().filter(|u| **u).count();
    if n * 25 < unlit.len() {
        return;
    }
    let level =
        |p: &GridPicture| p.rgb.iter().zip(unlit).filter(|(_, u)| **u).map(|(c, _)| luma(*c)).sum::<f32>() / n as f32;
    let mut levels: Vec<f32> = caps.iter().map(|(_, g)| level(g)).collect();
    levels.sort_by(f32::total_cmp);
    let typical = levels[levels.len() / 2];
    if typical < 0.01 {
        return;
    }
    for (_, g) in caps.iter_mut() {
        let k = (typical / level(g).max(1e-4)).clamp(0.5, 2.0);
        for c in g.rgb.iter_mut() {
            *c = c.map(|v| v * k);
        }
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `m · p` for a row-major 3 × 3 matrix.
pub fn mul(m: &[f32; 9], p: [f32; 3]) -> [f32; 3] {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2],
        m[3] * p[0] + m[4] * p[1] + m[5] * p[2],
        m[6] * p[0] + m[7] * p[1] + m[8] * p[2],
    ]
}

impl LightModel {
    /// Fits the model from the camera pictures of the patterns (black, red, green and blue are
    /// needed; white and grey check it and fit the tone curve). `to_projector`: the alignment
    /// (camera picture → projector image), so blocks the projector's edge cuts through are
    /// fitted for their lit part only.
    pub fn fit(
        projector: u32,
        camera: Option<String>,
        captures: &[(LightPattern, GridPicture)],
        to_projector: &DMat3,
    ) -> Result<LightModel, String> {
        let alignment = alignment_key(to_projector);
        let grid = captures.first().map(|(_, g)| g.grid).ok_or("no pictures were taken")?;
        let cells = (grid.0 * grid.1) as usize;
        if captures.iter().any(|(_, g)| g.grid != grid || g.rgb.len() != cells) {
            return Err("the pictures differ in size".into());
        }
        let get = |caps: &[(LightPattern, GridPicture)], p| caps.iter().find(|(q, _)| *q == p).map(|(_, g)| g.clone());
        let need = |p: LightPattern| get(captures, p).ok_or(format!("no picture of the {} pattern", p.label()));
        let (black, red, green, blue) = (
            need(LightPattern::Black)?,
            need(LightPattern::Red)?,
            need(LightPattern::Green)?,
            need(LightPattern::Blue)?,
        );
        let added = |i: usize| {
            luma(sub(red.rgb[i], black.rgb[i]))
                + luma(sub(green.rgb[i], black.rgb[i]))
                + luma(sub(blue.rgb[i], black.rgb[i]))
        };
        let strongest = (0..cells).map(added).fold(0.0f32, f32::max);
        if strongest < 0.02 {
            return Err("the camera did not see the projection change: is it pointed at the projected picture?".into());
        }
        let unlit: Vec<bool> = (0..cells).map(|i| added(i) < 0.05 * strongest).collect();
        let mut caps = captures.to_vec();
        exposure_corrected(&mut caps, &unlit);
        let [black, red, green, blue] =
            [LightPattern::Black, LightPattern::Red, LightPattern::Green, LightPattern::Blue]
                .map(|p| get(&caps, p).unwrap_or_default());
        let response: Vec<[f32; 9]> = (0..cells)
            .map(|i| {
                let cols = [red.rgb[i], green.rgb[i], blue.rgb[i]].map(|c| sub(c, black.rgb[i]).map(|v| v.max(-0.02)));
                [
                    cols[0][0], cols[1][0], cols[2][0], cols[0][1], cols[1][1], cols[2][1], cols[0][2], cols[1][2],
                    cols[2][2],
                ]
            })
            .collect();
        let coverage = block_coverage(grid, to_projector);
        let response = edge_corrected(response, &coverage, grid);
        let lit: Vec<bool> = (0..cells).map(|i| added(i) >= LIT_SHARE * strongest).collect();
        // White and grey are checked on blocks wholly on the image.
        let whole: Vec<bool> = lit.iter().zip(&coverage).map(|(l, c)| *l && *c > 0.99).collect();
        let mut model = LightModel {
            projector,
            camera,
            grid,
            ambient: black.rgb.clone(),
            response,
            alignment,
            footprint: lit.iter().filter(|l| **l).count() as f32 / cells as f32,
            ..LightModel::default()
        };
        let white = get(&caps, LightPattern::White);
        let grey = get(&caps, LightPattern::Grey);
        if let (Some(w), Some(g)) = (&white, &grey) {
            model.gamma = tone_exponent(&black, w, g, &whole);
        }
        model.fit_error = model.check_error(&[(1.0, white.as_ref()), (GREY_LINEAR, grey.as_ref())], &whole);
        Ok(model)
    }

    /// Mean error predicting the grey levels `(linear value, picture)` over lit blocks, as a
    /// share of the projector's light there.
    fn check_error(&self, checks: &[(f32, Option<&GridPicture>)], lit: &[bool]) -> f32 {
        let mut sum = 0.0;
        let mut n = 0;
        for (v, pic) in checks {
            let Some(pic) = pic else { continue };
            let p = v.powf(self.gamma);
            for (i, _) in lit.iter().enumerate().filter(|(_, l)| **l) {
                let added = mul(&self.response[i], [p; 3]);
                let predicted = [0, 1, 2].map(|c| self.ambient[i][c] + added[c]);
                let err = sub(pic.rgb[i], predicted).iter().map(|e| e.abs()).sum::<f32>();
                sum += err / added.iter().sum::<f32>().max(1e-3);
                n += 1;
            }
        }
        if n == 0 {
            0.0
        } else {
            sum / n as f32
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let cells = (self.grid.0 * self.grid.1) as usize;
        if cells == 0 || self.ambient.len() != cells || self.response.len() != cells {
            return Err("the light model's grid does not match its values".into());
        }
        let finite = self.ambient.iter().flatten().chain(self.response.iter().flatten()).all(|v| v.is_finite());
        if !finite || !(0.3..=3.0).contains(&self.gamma) || !self.latency_s.is_finite() {
            return Err("the light model holds numbers out of range".into());
        }
        Ok(())
    }

    /// Projector byte → the projector's linear light, as a table (with the fitted tone curve).
    pub fn projector_table(&self) -> [f32; 256] {
        let lut = srgb_table();
        let mut t = [0.0; 256];
        for (i, v) in t.iter_mut().enumerate() {
            *v = lut[i].powf(self.gamma);
        }
        t
    }

    /// The block coordinates (fractional, between block centres) of a camera picture point.
    fn cell(&self, uv: glam::Vec2) -> (usize, usize, usize, usize, f32, f32) {
        let (gw, gh) = (self.grid.0 as usize, self.grid.1 as usize);
        let fx = (uv.x * gw as f32 - 0.5).clamp(0.0, (gw - 1) as f32);
        let fy = (uv.y * gh as f32 - 0.5).clamp(0.0, (gh - 1) as f32);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        ((x0), (x0 + 1).min(gw - 1), y0, (y0 + 1).min(gh - 1), fx - x0 as f32, fy - y0 as f32)
    }

    /// The room's light and the response matrix at a camera picture point, interpolated.
    pub fn at(&self, uv: glam::Vec2) -> ([f32; 3], [f32; 9]) {
        let (x0, x1, y0, y1, tx, ty) = self.cell(uv);
        let gw = self.grid.0 as usize;
        let w = [(1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty];
        let idx = [y0 * gw + x0, y0 * gw + x1, y1 * gw + x0, y1 * gw + x1];
        let mut a = [0.0; 3];
        let mut m = [0.0; 9];
        for (k, i) in idx.iter().enumerate() {
            for c in 0..3 {
                a[c] += w[k] * self.ambient[*i][c];
            }
            for c in 0..9 {
                m[c] += w[k] * self.response[*i][c];
            }
        }
        (a, m)
    }

    /// What the camera sees at `uv` for projector light `p` (linear, after the tone curve).
    pub fn predict(&self, uv: glam::Vec2, p: [f32; 3]) -> [f32; 3] {
        let (a, m) = self.at(uv);
        let added = mul(&m, p);
        [a[0] + added[0], a[1] + added[1], a[2] + added[2]]
    }

    /// ("good" | "usable" | "poor: learn it again", is a problem).
    pub fn rating(&self) -> (&'static str, bool) {
        if self.fit_error < 0.1 {
            ("good", false)
        } else if self.fit_error < 0.25 {
            ("usable", false)
        } else {
            ("poor: learn it again", true)
        }
    }

    /// `latency 120 ms (7 frames), fit 6% (good)`.
    pub fn describe(&self) -> String {
        format!(
            "latency {:.0} ms ({:.0} frames), fit {:.0}% ({}), lights {:.0}% of the picture",
            self.latency_s * 1000.0,
            self.latency_frames,
            self.fit_error * 100.0,
            self.rating().0,
            self.footprint * 100.0
        )
    }

    /// The file it is saved in: `P1-default-<alignment>.ron`.
    pub fn file_name(projector: u32, camera: Option<&str>, alignment: u64) -> String {
        let cam: String = camera
            .unwrap_or("default")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
            .take(40)
            .collect();
        format!("P{projector}-{cam}-{alignment:016x}.ron")
    }
}

/// The share of each block the projector's image covers.
fn block_coverage(grid: (u32, u32), to_projector: &DMat3) -> Vec<f32> {
    const N: usize = 6;
    let (gw, gh) = (grid.0 as usize, grid.1 as usize);
    (0..gw * gh)
        .map(|i| {
            let (bx, by) = ((i % gw) as f64, (i / gw) as f64);
            let mut hit = 0;
            for j in 0..N * N {
                let u = (bx + ((j % N) as f64 + 0.5) / N as f64) / gw as f64;
                let v = (by + ((j / N) as f64 + 0.5) / N as f64) / gh as f64;
                let on = crate::people_mask::apply(to_projector, glam::DVec2::new(u, v))
                    .is_some_and(|p| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y));
                hit += usize::from(on);
            }
            hit as f32 / (N * N) as f32
        })
        .collect()
}

/// Blocks cut by the projector's edge hold a diluted response: scaled up to their lit part, and
/// blocks barely touched take their nearest well-covered neighbour's, so interpolating near the
/// edge stays right (the projector frame itself is black outside its image).
fn edge_corrected(mut response: Vec<[f32; 9]>, coverage: &[f32], grid: (u32, u32)) -> Vec<[f32; 9]> {
    let (gw, gh) = (grid.0 as usize, grid.1 as usize);
    let good: Vec<bool> = coverage.iter().map(|c| *c >= 0.3).collect();
    for (m, c) in response.iter_mut().zip(coverage).filter(|(_, c)| **c >= 0.3 && **c < 0.999) {
        *m = m.map(|v| v / c);
    }
    let source = response.clone();
    for i in (0..gw * gh).filter(|i| !good[*i] && coverage[*i] > 0.0) {
        let (x, y) = ((i % gw) as i64, (i / gw) as i64);
        let nearest = (0..gw * gh)
            .filter(|j| good[*j])
            .min_by_key(|j| ((*j % gw) as i64 - x).pow(2) + ((*j / gw) as i64 - y).pow(2));
        if let Some(j) = nearest {
            response[i] = source[j];
        }
    }
    response
}

/// The exponent that makes the grey pattern land where it does between black and white.
fn tone_exponent(black: &GridPicture, white: &GridPicture, grey: &GridPicture, lit: &[bool]) -> f32 {
    let mut ratios: Vec<f32> = lit
        .iter()
        .enumerate()
        .filter(|(_, l)| **l)
        .filter_map(|(i, _)| {
            let full = luma(sub(white.rgb[i], black.rgb[i]));
            let half = luma(sub(grey.rgb[i], black.rgb[i]));
            (full > 1e-3 && half > 0.0).then(|| half / full)
        })
        .collect();
    if ratios.is_empty() {
        return 1.0;
    }
    ratios.sort_by(f32::total_cmp);
    let rho = ratios[ratios.len() / 2].clamp(0.01, 0.99);
    (rho.ln() / GREY_LINEAR.ln()).clamp(0.6, 1.8)
}

/// How long the camera took to show a pattern switched on at `switched`: the first picture
/// `(time, mean brightness)` at least half way from `before` to `after`. `None` when the change
/// is too small to time.
pub fn latency_of(switched: f64, samples: &[(f64, f32)], before: f32, after: f32) -> Option<f64> {
    let change = after - before;
    if change.abs() < 0.02 {
        return None;
    }
    samples
        .iter()
        .filter(|(t, _)| *t >= switched)
        .find(|(_, v)| (v - before) / change >= 0.5)
        .map(|(t, _)| t - switched)
}

/// The median of the delays measured (`None` when none was).
pub fn median(values: &[f64]) -> Option<f64> {
    let mut v: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    Some(v[v.len() / 2])
}

#[cfg(test)]
#[path = "light_model_tests.rs"]
mod tests;
