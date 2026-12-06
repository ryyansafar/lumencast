//! "Ignore the projection", part two: finding people while they are lit by the projection.
//!
//! Each new camera picture, the projector frames drawn about one camera delay ago (a short ring
//! of small copies the renderer reads back) are warped into the camera picture through the
//! alignment and passed through each projector's [`LightModel`]: the predicted picture of the
//! empty lit wall. People are where the live picture does not match it, colour by colour,
//! measured against the brightness there (so dim and bright content count alike):
//!
//! * **Automatic exposure**: a camera that keeps changing its exposure or white balance scales
//!   the whole picture; a gain and offset per colour is fitted every picture on the wall away
//!   from people, so the prediction follows.
//! * **The wall's detail**: a per-pixel gain learns, slowly and only where nobody is, what the
//!   coarse model misses (a poster, a seam).
//! * **Steady edges**: a small blur, hysteresis (on above 1, off below 0.6) and a cell must
//!   differ in two pictures in a row before it turns on.
//! * **No floods**: blobs bigger than a person ([`MAX_BLOB`] of the lit area) are dropped, and if
//!   more than [`FLOOD`] of the lit area differs (a wrong model, the light changed) nothing is
//!   reported at all and the health says so. A model that keeps failing on the empty wall for a
//!   few seconds means the camera moved: [`SubtractHealth::Moved`].
//! * **Dark spots**: where neither the room nor the projector gives the camera enough light to
//!   tell (for example where "Don't light people" made the projector black), cells that were on
//!   stay on for [`UNKNOWN_HOLD_S`].
//!
//! Outside every projector's footprint the result says nothing (`inside` is false there) and
//! the ordinary background model is used (see `people_fusion`).

use std::sync::Arc;

use glam::{DMat3, DVec2, Vec2};

use crate::light_model::{alignment_key, luma, GridPicture, LightModel};
use crate::people::Mask;
use crate::people_mask::apply;

/// Columns of the working grid (rows follow the camera's aspect).
pub const WORK_COLS: u32 = 160;
/// The camera's noise floor in linear light.
const NOISE: f32 = 0.012;
/// How far the prediction may be off, as a share of the brightness.
const TOLERANCE: f32 = 0.16;
/// A cell turns on at this difference and stays on down to [`STAY_LEVEL`].
const ON_LEVEL: f32 = 1.0;
const STAY_LEVEL: f32 = 0.6;
/// Pictures in a row a cell must differ in before it turns on.
const STREAK: u8 = 2;
/// A blob larger than this share of the lit area is not a person.
pub const MAX_BLOB: f32 = 0.35;
/// Blobs smaller than this many cells are noise.
const MIN_BLOB: usize = 6;
/// More than this share of the lit area differing: the model is wrong; nothing is reported.
pub const FLOOD: f32 = 0.5;
/// The empty wall's mean misfit (a share of its brightness) above which the camera seems to
/// have moved...
pub const MOVED_MISFIT: f32 = 0.35;
/// ... for this long, seconds.
pub const MOVED_AFTER_S: f64 = 3.0;
/// How long cells that were on stay on where the camera cannot tell, seconds.
pub const UNKNOWN_HOLD_S: f64 = 1.5;
/// How fast the per-pixel gain learns the wall (share per picture).
const LEARN_RATE: f32 = 0.04;

/// A small copy of what a projector showed, read back from the renderer.
#[derive(Clone, Debug, Default)]
pub struct OutputFrame {
    pub width: u32,
    pub height: u32,
    /// sRGB RGBA, top row first.
    pub rgba: Arc<Vec<u8>>,
    /// When it was drawn (the editor's clock, seconds).
    pub time: f64,
}

impl OutputFrame {
    /// Bilinear sample at a projector image point (0..1) through `table` (byte → linear).
    fn sample(&self, uv: Vec2, table: &[f32; 256]) -> [f32; 3] {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || self.rgba.len() < w * h * 4 {
            return [0.0; 3];
        }
        let fx = (uv.x * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let fy = (uv.y * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let px = |x: usize, y: usize, c: usize| table[self.rgba[(y * w + x) * 4 + c] as usize];
        [0, 1, 2].map(|c| {
            let top = px(x0, y0, c) * (1.0 - tx) + px(x1, y0, c) * tx;
            let bottom = px(x0, y1, c) * (1.0 - tx) + px(x1, y1, c) * tx;
            top * (1.0 - ty) + bottom * ty
        })
    }
}

/// One projector lighting the camera's view this picture.
pub struct Layer<'a> {
    pub model: &'a LightModel,
    /// Camera picture → projector image.
    pub to_projector: DMat3,
    /// What the projector showed one camera delay ago.
    pub frame: &'a OutputFrame,
}

/// A camera picture, as delivered.
pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
    pub counter: u64,
    /// The camera's Mirror: the picture is flipped back to the one tracking uses.
    pub mirror: bool,
}

/// What the projection-aware mask is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtractHealth {
    #[default]
    Waiting,
    Working,
    /// Most of the lit area differed: nothing reported this picture.
    Flooded,
    /// The empty wall has not matched the model for a while.
    Moved,
}

impl SubtractHealth {
    pub fn word(self) -> &'static str {
        match self {
            SubtractHealth::Waiting => "waiting for the camera",
            SubtractHealth::Working => "working",
            SubtractHealth::Flooded => "paused (most of the picture differs)",
            SubtractHealth::Moved => "camera seems to have moved: align again",
        }
    }
}

/// The result of one picture.
#[derive(Clone, Debug, Default)]
pub struct SubtractFrame {
    /// People in the lit area, 0 or 255 on the working grid (tracking picture).
    pub mask: Mask,
    /// Cells some projector lights (the mask means nothing elsewhere).
    pub inside: Arc<Vec<bool>>,
    pub health: SubtractHealth,
    /// Share of the lit area reported as people.
    pub coverage: f32,
    /// The empty wall's misfit now (smoothed), a share of its brightness.
    pub misfit: f32,
    /// The camera's exposure relative to when the model was learned, per colour.
    pub gain: [f32; 3],
}

/// One projector's model sampled on the working grid.
struct LayerCache {
    key: u64,
    /// Projector image point of each cell's centre, when it is on the image.
    uv: Vec<Option<Vec2>>,
    ambient: Vec<[f32; 3]>,
    response: Vec<[f32; 9]>,
    table: [f32; 256],
}

/// The projection-aware mask of one camera.
#[derive(Default)]
pub struct Subtractor {
    size: (u32, u32),
    caches: Vec<LayerCache>,
    /// Per-pixel gain (the wall's detail), mean 1 over the lit area.
    detail: Vec<f32>,
    on: Vec<bool>,
    streak: Vec<u8>,
    /// When each cell was last seen on with enough light to tell.
    seen_on: Vec<f64>,
    gain: [f32; 3],
    offset: [f32; 3],
    misfit: f32,
    misfit_since: Option<f64>,
    last_counter: Option<u64>,
    counter: u64,
    out: SubtractFrame,
}

fn key_of(l: &Layer, size: (u32, u32)) -> u64 {
    let m = l.model;
    let mut k = alignment_key(&l.to_projector) ^ m.alignment.rotate_left(17) ^ (u64::from(m.projector) << 40);
    k ^= u64::from(m.fit_error.to_bits()) ^ (u64::from(m.gamma.to_bits()) << 21);
    k ^= m.ambient.first().map_or(0, |a| u64::from(a[1].to_bits()) << 7);
    k ^ (u64::from(size.0) << 50) ^ (u64::from(size.1) << 30)
}

impl Subtractor {
    pub fn new() -> Self {
        Self { gain: [1.0; 3], ..Self::default() }
    }

    /// The working grid for a camera picture of `width` x `height`.
    pub fn grid_for(width: u32, height: u32) -> (u32, u32) {
        let rows = (WORK_COLS as f32 * height.max(1) as f32 / width.max(1) as f32).round() as u32;
        (WORK_COLS, rows.clamp(8, 4 * WORK_COLS))
    }

    /// The newest result.
    pub fn frame(&self) -> &SubtractFrame {
        &self.out
    }

    /// One picture at `now`: processed only when its counter is new. `hint`: the fused person
    /// mask of the last picture (tracking picture), kept out of the wall's fits.
    pub fn update(&mut self, now: f64, pic: &Picture, layers: &[Layer], hint: Option<&Mask>) -> &SubtractFrame {
        if self.last_counter == Some(pic.counter) || layers.is_empty() {
            return &self.out;
        }
        self.last_counter = Some(pic.counter);
        let size = Self::grid_for(pic.width, pic.height);
        if size != self.size {
            *self = Self { size, ..Self::new() };
        }
        let cells = (size.0 * size.1) as usize;
        self.refresh_caches(layers);
        let step = ((pic.width / size.0) as usize / 4).max(1);
        let live = GridPicture::of(pic.width, pic.height, pic.rgba, pic.mirror, size, step);
        let (base, inside) = self.predict_raw(layers);
        if self.detail.len() != cells {
            self.detail = vec![1.0; cells];
            self.on = vec![false; cells];
            self.streak = vec![0; cells];
            self.seen_on = vec![f64::NEG_INFINITY; cells];
        }
        let excluded = self.excluded(hint);
        let wall: Vec<bool> = (0..cells).map(|i| inside[i] && !excluded[i] && luma(base[i]) > 0.003).collect();
        self.fit_exposure(&live.rgb, &base, &wall);
        let pred: Vec<[f32; 3]> = (0..cells).map(|i| self.predicted(i, base[i])).collect();
        self.track_misfit(now, &live.rgb, &pred, &wall);
        let diff = blur3(&difference(&live.rgb, &pred, &inside), size);
        let on = self.threshold(now, &diff, &pred, &live.rgb, &inside);
        let footprint = inside.iter().filter(|i| **i).count().max(1);
        let on = drop_blobs(&on, size, (MAX_BLOB * footprint as f32) as usize);
        let flagged = on.iter().filter(|o| **o).count();
        let flooded = flagged as f32 > FLOOD * footprint as f32;
        self.on = if flooded { vec![false; cells] } else { on };
        self.learn_detail(&live.rgb, &base, &wall);
        let health = if self.moved(now) {
            SubtractHealth::Moved
        } else if flooded {
            SubtractHealth::Flooded
        } else {
            SubtractHealth::Working
        };
        self.publish(inside, health, flagged as f32 / footprint as f32);
        &self.out
    }

    fn refresh_caches(&mut self, layers: &[Layer]) {
        let size = self.size;
        let keys: Vec<u64> = layers.iter().map(|l| key_of(l, size)).collect();
        if keys.len() == self.caches.len() && self.caches.iter().zip(&keys).all(|(c, k)| c.key == *k) {
            return;
        }
        self.caches = layers.iter().zip(keys).map(|(l, key)| layer_cache(l, key, size)).collect();
    }

    /// The model's prediction before the exposure and detail gains, and which cells are lit.
    fn predict_raw(&self, layers: &[Layer]) -> (Vec<[f32; 3]>, Vec<bool>) {
        let cells = (self.size.0 * self.size.1) as usize;
        let mut base = vec![[0.0; 3]; cells];
        let mut inside = vec![false; cells];
        for i in 0..cells {
            let mut ambient = [0.0; 3];
            let mut added = [0.0; 3];
            let mut n = 0.0;
            for (c, l) in self.caches.iter().zip(layers) {
                let Some(uv) = c.uv[i] else { continue };
                let p = l.frame.sample(uv, &c.table);
                let a = crate::light_model::mul(&c.response[i], p);
                for k in 0..3 {
                    ambient[k] += c.ambient[i][k];
                    added[k] += a[k];
                }
                n += 1.0;
            }
            if n > 0.0 {
                inside[i] = true;
                base[i] = [0, 1, 2].map(|k| ambient[k] / n + added[k]);
            }
        }
        (base, inside)
    }

    /// Cells near people (the last result and the hint), grown by two cells.
    fn excluded(&self, hint: Option<&Mask>) -> Vec<bool> {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let mut seed = self.on.clone();
        if let Some(m) = hint.filter(|m| m.width > 0 && m.height > 0) {
            for (i, s) in seed.iter_mut().enumerate() {
                let uv = Vec2::new(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
                *s |= m.at(uv) >= 0.25;
            }
        }
        let d = crate::people_mask_fx::distance(&seed, w, h);
        d.iter().map(|d| *d <= 2.0).collect()
    }

    fn predicted(&self, i: usize, base: [f32; 3]) -> [f32; 3] {
        let g = self.detail.get(i).copied().unwrap_or(1.0);
        [0, 1, 2].map(|c| self.gain[c] * g * base[c] + self.offset[c])
    }

    /// Fits the camera's gain and offset per colour on the empty wall (ridge towards the last
    /// fit, so a uniform picture keeps the offset it had).
    fn fit_exposure(&mut self, live: &[[f32; 3]], base: &[[f32; 3]], wall: &[bool]) {
        let idx: Vec<usize> = (0..wall.len()).filter(|i| wall[*i]).collect();
        if idx.len() < 50 {
            return;
        }
        for c in 0..3 {
            let xs: Vec<(f32, f32)> = idx.iter().map(|&i| (self.detail[i] * base[i][c], live[i][c])).collect();
            let (a, b) = robust_line(&xs, (self.gain[c], self.offset[c]));
            self.gain[c] = a.clamp(0.25, 4.0);
            self.offset[c] = b.clamp(-0.1, 0.1);
        }
    }

    fn track_misfit(&mut self, now: f64, live: &[[f32; 3]], pred: &[[f32; 3]], wall: &[bool]) {
        let mut errs: Vec<f32> = (0..wall.len())
            .filter(|i| wall[*i])
            .map(|i| l1(live[i], pred[i]) / (pred[i].iter().sum::<f32>() + 0.03))
            .collect();
        if errs.len() < 50 {
            return;
        }
        let mid = errs.len() / 2;
        let median = *errs.select_nth_unstable_by(mid, f32::total_cmp).1;
        self.misfit =
            if self.out.health == SubtractHealth::Waiting { median } else { self.misfit * 0.8 + median * 0.2 };
        if self.misfit > MOVED_MISFIT {
            self.misfit_since.get_or_insert(now);
        } else if self.misfit < MOVED_MISFIT * 0.7 {
            self.misfit_since = None;
        }
    }

    fn moved(&self, now: f64) -> bool {
        self.misfit_since.is_some_and(|t| now - t >= MOVED_AFTER_S)
    }

    /// Hysteresis, the streak and the dark-spot hold.
    fn threshold(
        &mut self,
        now: f64,
        diff: &[f32],
        pred: &[[f32; 3]],
        live: &[[f32; 3]],
        inside: &[bool],
    ) -> Vec<bool> {
        let moved = self.moved(now);
        (0..diff.len())
            .map(|i| {
                if !inside[i] || moved {
                    self.streak[i] = 0;
                    return false;
                }
                // Too little light to tell: keep what was there, for a while.
                if luma(pred[i]).max(luma(live[i])) <= 3.0 * NOISE {
                    self.streak[i] = 0;
                    return self.on[i] && now - self.seen_on[i] <= UNKNOWN_HOLD_S;
                }
                let level = if self.on[i] { STAY_LEVEL } else { ON_LEVEL };
                let candidate = diff[i] >= level;
                self.streak[i] = if candidate { self.streak[i].saturating_add(1) } else { 0 };
                let on = candidate && (self.on[i] || self.streak[i] >= STREAK);
                if on {
                    self.seen_on[i] = now;
                }
                on
            })
            .collect()
    }

    /// Learns the wall's detail where nobody is, keeping its mean at 1.
    fn learn_detail(&mut self, live: &[[f32; 3]], base: &[[f32; 3]], wall: &[bool]) {
        let mut sum = 0.0;
        let mut n = 0usize;
        for i in 0..wall.len() {
            if !wall[i] || self.on[i] {
                continue;
            }
            let expected = luma([0, 1, 2].map(|c| self.gain[c] * base[i][c]));
            if expected > 0.02 {
                let got = luma([0, 1, 2].map(|c| live[i][c] - self.offset[c]));
                let r = (got / expected).clamp(0.5, 2.0);
                self.detail[i] += LEARN_RATE * (r - self.detail[i]);
            }
            sum += self.detail[i];
            n += 1;
        }
        if n > 0 {
            let mean = sum / n as f32;
            if mean > 0.0 {
                self.detail.iter_mut().for_each(|g| *g /= mean);
            }
        }
    }

    fn publish(&mut self, inside: Vec<bool>, health: SubtractHealth, coverage: f32) {
        self.counter += 1;
        let alpha: Vec<u8> = self.on.iter().map(|o| if *o { 255 } else { 0 }).collect();
        let (w, h) = self.size;
        self.out.mask = Mask { width: w, height: h, alpha: Arc::new(alpha), counter: self.counter };
        self.out.inside = Arc::new(inside);
        self.out.coverage = if health == SubtractHealth::Working { coverage } else { 0.0 };
        self.out.misfit = self.misfit;
        self.out.gain = self.gain;
        self.out.health = health;
    }
}

fn layer_cache(l: &Layer, key: u64, size: (u32, u32)) -> LayerCache {
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut uv = Vec::with_capacity(w * h);
    let mut ambient = Vec::with_capacity(w * h);
    let mut response = Vec::with_capacity(w * h);
    for i in 0..w * h {
        let c = Vec2::new(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
        // Only cells wholly on the projector's image: a cell its edge cuts through is half dark.
        let on_image = |du: f32, dv: f32| {
            let q = DVec2::new((c.x + du / w as f32) as f64, (c.y + dv / h as f32) as f64);
            apply(&l.to_projector, q).is_some_and(|p| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y))
        };
        let whole = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].iter().all(|(u, v)| on_image(*u, *v));
        let p = apply(&l.to_projector, DVec2::new(c.x as f64, c.y as f64)).map(|p| p.as_vec2()).filter(|_| whole);
        let (a, m) = l.model.at(c);
        uv.push(p);
        ambient.push(a);
        response.push(m);
    }
    LayerCache { key, uv, ambient, response, table: l.model.projector_table() }
}

fn l1(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}

/// How far each lit cell is from the prediction: the colour difference over the noise floor
/// plus the tolerance times the brightness (0 outside).
fn difference(live: &[[f32; 3]], pred: &[[f32; 3]], inside: &[bool]) -> Vec<f32> {
    (0..live.len())
        .map(|i| {
            if !inside[i] {
                return 0.0;
            }
            let bright = 0.5 * (live[i].iter().sum::<f32>() + pred[i].iter().sum::<f32>());
            l1(live[i], pred[i]) / (3.0 * NOISE + TOLERANCE * bright)
        })
        .collect()
}

/// A 3 x 3 box blur.
fn blur3(v: &[f32], size: (u32, u32)) -> Vec<f32> {
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut out = vec![0.0; v.len()];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0;
            let mut n = 0.0;
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    sum += v[yy * w + xx];
                    n += 1.0;
                }
            }
            out[y * w + x] = sum / n;
        }
    }
    out
}

/// Keeps the blobs (4-connected) of `on` between [`MIN_BLOB`] and `max` cells.
pub fn drop_blobs(on: &[bool], size: (u32, u32), max: usize) -> Vec<bool> {
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut out = vec![false; on.len()];
    let mut seen = vec![false; on.len()];
    let mut stack = Vec::new();
    for start in 0..on.len() {
        if !on[start] || seen[start] {
            continue;
        }
        let mut blob = Vec::new();
        seen[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            blob.push(i);
            let (x, y) = (i % w, i / w);
            let mut visit = |j: usize| {
                if on[j] && !seen[j] {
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
        if (MIN_BLOB..=max.max(MIN_BLOB)).contains(&blob.len()) {
            for i in blob {
                out[i] = true;
            }
        }
    }
    out
}

/// Least squares `y = a x + b` with a ridge towards `prior`, refitted once without the worst
/// fifth of the points.
fn robust_line(xs: &[(f32, f32)], prior: (f32, f32)) -> (f32, f32) {
    let fit = |pts: &[(f32, f32)]| {
        let n = pts.len() as f64;
        let lambda = 0.02 * n;
        let (mut sxx, mut sx, mut sxy, mut sy) = (0.0, 0.0, 0.0, 0.0);
        for (x, y) in pts {
            let (x, y) = (*x as f64, *y as f64);
            sxx += x * x;
            sx += x;
            sxy += x * y;
            sy += y;
        }
        // Normal equations plus lambda * ((a - a0)^2 + (b - b0)^2), scaled to the data.
        let scale = (sxx / n).max(1e-6);
        let (a0, b0) = (prior.0 as f64, prior.1 as f64);
        let m = [[sxx + lambda * scale, sx], [sx, n + lambda]];
        let r = [sxy + lambda * scale * a0, sy + lambda * b0];
        let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
        if det.abs() < 1e-12 {
            return prior;
        }
        let a = (r[0] * m[1][1] - m[0][1] * r[1]) / det;
        let b = (m[0][0] * r[1] - m[1][0] * r[0]) / det;
        (a as f32, b as f32)
    };
    let (a, b) = fit(xs);
    let mut res: Vec<f32> = xs.iter().map(|(x, y)| (y - a * x - b).abs()).collect();
    let cut = res.len() * 4 / 5;
    if cut == 0 {
        return (a, b);
    }
    let limit = *res.select_nth_unstable_by(cut - 1, f32::total_cmp).1;
    let keep: Vec<(f32, f32)> = xs.iter().copied().filter(|(x, y)| (y - a * x - b).abs() <= limit).collect();
    if keep.len() < 20 {
        return (a, b);
    }
    fit(&keep)
}

#[cfg(test)]
#[path = "projection_subtract_tests.rs"]
mod tests;
