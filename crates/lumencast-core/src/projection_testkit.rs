//! A synthetic projector, wall, camera and person for the "Ignore the projection" tests: the
//! camera picture is made from a known projector frame, a known light response (vignetting,
//! colour crosstalk, a tone curve) and a person who is lit by the same projected content as the
//! wall behind them, only with a different colour (the camouflage case).

use std::sync::Arc;

use glam::{DMat3, DVec2, Vec2};

use crate::light_model::{srgb_table, GridPicture, LightModel, LightPattern};
use crate::projection_subtract::OutputFrame;

pub const CAM: (u32, u32) = (320, 180);
pub const PROJ: (u32, u32) = (160, 90);
pub const WALL: [f32; 3] = [0.80, 0.78, 0.75];
pub const SKIN: [f32; 3] = [0.55, 0.36, 0.28];
const CROSSTALK: [[f32; 3]; 3] = [[0.9, 0.12, 0.03], [0.15, 0.85, 0.1], [0.02, 0.1, 0.8]];
const GAMMA: f32 = 1.15;

/// A person standing in the picture: a head and a body (camera picture 0..1).
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub x: f32,
    pub top: f32,
    pub albedo: [f32; 3],
}

impl Body {
    pub fn at(x: f32) -> Self {
        Self { x, top: 0.25, albedo: SKIN }
    }

    pub fn contains(&self, uv: Vec2) -> bool {
        let head = Vec2::new(self.x, self.top + 0.07);
        let in_head = ((uv - head) * Vec2::new(16.0 / 9.0, 1.0)).length() < 0.06;
        let in_body = (uv.x - self.x).abs() < 0.06 && uv.y > self.top + 0.12 && uv.y < 0.92;
        in_head || in_body
    }
}

/// The scene: where the projector lands in the camera picture, and the camera's settings.
#[derive(Clone, Debug)]
pub struct Scene {
    /// Camera picture → projector image.
    pub to_projector: DMat3,
    /// The camera's exposure, per colour (automatic exposure and white balance).
    pub exposure: [f32; 3],
    pub noise: f32,
    pub seed: u64,
}

impl Default for Scene {
    fn default() -> Self {
        let cam = [DVec2::new(0.1, 0.08), DVec2::new(0.9, 0.1), DVec2::new(0.88, 0.92), DVec2::new(0.12, 0.9)];
        let proj = [DVec2::ZERO, DVec2::new(1.0, 0.0), DVec2::ONE, DVec2::new(0.0, 1.0)];
        let to_projector = crate::calib::homography(&cam, &proj).expect("a homography");
        Self { to_projector, exposure: [1.0; 3], noise: 0.004, seed: 7 }
    }
}

fn encode(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}

/// The true response of the camera to the projector at `uv`, and the room's light there.
pub fn truth(uv: Vec2) -> ([[f32; 3]; 3], [f32; 3]) {
    let r2 = (uv - Vec2::splat(0.5)).length_squared();
    let v = 0.8 * (1.0 - 0.9 * r2);
    let mut m = [[0.0; 3]; 3];
    for (c, row) in m.iter_mut().enumerate() {
        for (k, e) in row.iter_mut().enumerate() {
            *e = v * WALL[c] * CROSSTALK[c][k];
        }
    }
    let ambient = [0.03, 0.03, 0.036].map(|a| a * 1.0);
    (m, [ambient[0] * WALL[0], ambient[1] * WALL[1], ambient[2] * WALL[2]])
}

/// A colourful moving pattern on the projector at time `t`.
pub fn content(t: f32) -> OutputFrame {
    let (w, h) = PROJ;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let a = (u * 9.0 + t * 2.0).sin();
            let b = (v * 7.0 - t * 1.3 + u * 3.0).sin();
            let c = ((u + v) * 5.0 + t).cos();
            for k in [a, b, c] {
                rgba.push(((k * 0.5 + 0.5) * 255.0) as u8);
            }
            rgba.push(255);
        }
    }
    OutputFrame { width: w, height: h, rgba: Arc::new(rgba), time: t as f64 }
}

/// A projector frame of one colour.
pub fn flat(rgb: [u8; 3]) -> OutputFrame {
    let (w, h) = PROJ;
    let rgba = (0..w * h).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect();
    OutputFrame { width: w, height: h, rgba: Arc::new(rgba), time: 0.0 }
}

impl Scene {
    fn noise(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.seed >> 33) as f32 / (1u64 << 31) as f32 - 0.5) * 2.0 * self.noise
    }

    /// The camera picture (RGBA) of the wall lit by `frame`, with `people` in front.
    pub fn picture(&mut self, frame: &OutputFrame, people: &[Body]) -> Vec<u8> {
        let lut = srgb_table();
        let (w, h) = CAM;
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let uv = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                let (m, ambient) = truth(uv);
                let p = crate::people_mask::apply(&self.to_projector, uv.as_dvec2())
                    .map(|q| q.as_vec2())
                    .filter(|q| (0.0..=1.0).contains(&q.x) && (0.0..=1.0).contains(&q.y))
                    .map(|q| {
                        let px = ((q.x * frame.width as f32) as usize).min(frame.width as usize - 1);
                        let py = ((q.y * frame.height as f32) as usize).min(frame.height as usize - 1);
                        let i = (py * frame.width as usize + px) * 4;
                        [0, 1, 2].map(|c| lut[frame.rgba[i + c] as usize].powf(GAMMA))
                    })
                    .unwrap_or([0.0; 3]);
                let mut light = [0.0; 3];
                for c in 0..3 {
                    light[c] = ambient[c] + m[c][0] * p[0] + m[c][1] * p[1] + m[c][2] * p[2];
                }
                if let Some(b) = people.iter().find(|b| b.contains(uv)) {
                    for c in 0..3 {
                        light[c] *= b.albedo[c] / WALL[c];
                    }
                }
                for c in 0..3 {
                    let n = self.noise();
                    out.push(encode(light[c] * self.exposure[c] + n));
                }
                out.push(255);
            }
        }
        out
    }

    /// Learns the model the way the Align window does: one picture per pattern.
    pub fn learn(&mut self) -> LightModel {
        let caps: Vec<(LightPattern, GridPicture)> = LightPattern::ALL
            .iter()
            .map(|p| {
                let pic = self.picture(&flat(p.rgb()), &[]);
                (*p, GridPicture::of(CAM.0, CAM.1, &pic, false, crate::light_model::LIGHT_GRID, 1))
            })
            .collect();
        LightModel::fit(1, None, &caps, &self.to_projector).expect("a model")
    }
}

/// The person mask on a `size` grid: cells whose centre is on a body.
pub fn truth_mask(people: &[Body], size: (u32, u32)) -> Vec<bool> {
    let (w, h) = (size.0 as usize, size.1 as usize);
    (0..w * h)
        .map(|i| {
            let uv = Vec2::new(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
            people.iter().any(|b| b.contains(uv))
        })
        .collect()
}

/// Intersection over union of two masks.
pub fn iou(a: &[bool], b: &[bool]) -> f32 {
    let inter = a.iter().zip(b).filter(|(a, b)| **a && **b).count();
    let union = a.iter().zip(b).filter(|(a, b)| **a || **b).count();
    if union == 0 {
        1.0
    } else {
        inter as f32 / union as f32
    }
}
