//! Renders the bundled sample clips: abstract, seamlessly looping 1280x720, 10 s, 30 fps H.264.
//!
//!     cargo run --release -p lumencast-video --example make_samples [output folder [clip names]]
//!
//! Every pattern is a function of the loop phase (0..2π over the clip) with whole-number
//! frequencies in time, so the frame after the last one is the first one again. macOS only
//! (encoding uses AVAssetWriter).

use std::f32::consts::TAU;
use std::path::PathBuf;
use std::time::Instant;

use lumencast_video::encode::{write_clip, ClipSpec, Codec};

const W: u32 = 1280;
const H: u32 = 720;
const FPS: u32 = 30;
const FRAMES: u32 = 300;

type Pattern = fn(f32, f32, f32) -> [f32; 3];

fn main() {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join("videos"));
    std::fs::create_dir_all(&dir).expect("create the output folder");
    let clips: [(&str, Pattern); 3] = [("waves", waves), ("plasma", plasma), ("aurora", aurora)];
    let only: Vec<String> = std::env::args().skip(2).collect();
    for (name, pattern) in clips.into_iter().filter(|c| only.is_empty() || only.iter().any(|o| o == c.0)) {
        let path = dir.join(format!("{name}.mp4"));
        let began = Instant::now();
        let spec = ClipSpec {
            width: W,
            height: H,
            fps: FPS,
            frames: FRAMES,
            codec: Codec::H264,
            bitrate: Some(1_800_000),
            keyframe_interval: 15,
            rotation: 0,
        };
        let result = write_clip(&path, &spec, |i, rgba| render(pattern, i, rgba));
        match result {
            Ok(()) => {
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                println!("{}: {:.2} MB in {:.1} s", path.display(), size as f64 / 1e6, began.elapsed().as_secs_f32());
            }
            Err(e) => {
                eprintln!("{name}: {e}");
                std::process::exit(1);
            }
        }
    }
}

/// Fills frame `i` using all cores.
fn render(pattern: Pattern, i: u32, rgba: &mut [u8]) {
    let phase = TAU * i as f32 / FRAMES as f32;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rows = (H as usize).div_ceil(threads);
    std::thread::scope(|s| {
        for (band, chunk) in rgba.chunks_mut(rows * W as usize * 4).enumerate() {
            s.spawn(move || {
                for (n, px) in chunk.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let x = (n % W as usize) as u32;
                    let y = (band * rows + n / W as usize) as u32;
                    // Coordinates with the short side 0..1.
                    let (u, v) = (x as f32 / H as f32, y as f32 / H as f32);
                    let c = pattern(u, v, phase);
                    let d = dither(x, y);
                    for (o, c) in px.iter_mut().zip(c) {
                        *o = (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + d).clamp(0.0, 255.0) as u8;
                    }
                    px[3] = 255;
                }
            });
        }
    });
}

/// A fixed sub-step offset per pixel against banding in the dark gradients (the same in every
/// frame, so it costs no bit rate).
fn dither(x: u32, y: u32) -> f32 {
    let h = (x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77)).wrapping_mul(0xC2B2_AE3D);
    (h >> 24) as f32 / 255.0
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Open water: travelling waves from several directions, lit by their slope so they glint.
fn waves(u: f32, v: f32, p: f32) -> [f32; 3] {
    // (direction, spatial frequency, whole cycles per loop, phase offset)
    let parts: [(f32, f32, f32, f32, f32); 7] = [
        (1.0, 0.3, 11.0, 2.0, 0.0),
        (0.7, 1.0, 17.0, 3.0, 1.3),
        (-0.4, 1.0, 23.0, 4.0, 2.1),
        (1.0, -0.6, 29.0, 5.0, 0.7),
        (-1.0, 0.5, 37.0, 6.0, 4.0),
        (0.2, 1.0, 47.0, 7.0, 3.3),
        (0.9, 0.9, 61.0, 9.0, 5.1),
    ];
    let (mut h, mut gx, mut gy) = (0.0, 0.0, 0.0);
    for (dx, dy, k, n, o) in parts {
        let len = (dx * dx + dy * dy).sqrt();
        let (dx, dy) = (dx / len, dy / len);
        let arg = k * (u * dx + v * dy) - n * p + o;
        let a = 1.0 / k;
        h += a * arg.sin();
        gx += arg.cos() * dx;
        gy += arg.cos() * dy;
    }
    let (nx, ny, nz) = (-gx * 0.22, -gy * 0.22, 1.0);
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    let (nx, ny, nz) = (nx / len, ny / len, nz / len);
    // Light from the upper left; viewer straight on.
    let (lx, ly, lz) = (-0.45, -0.55, 0.7);
    let diffuse = (nx * lx + ny * ly + nz * lz).max(0.0);
    let hz = lz + 1.0;
    let hl = (lx * lx + ly * ly + hz * hz).sqrt();
    let spec = ((nx * lx + ny * ly + nz * hz) / hl).max(0.0).powf(90.0);
    let base = mix([0.0, 0.02, 0.07], [0.0, 0.16, 0.28], v * 0.8 + 3.0 * h);
    let lit = mix(base, [0.05, 0.42, 0.55], (diffuse - 0.6) * 1.6);
    [lit[0] + spec * 0.9, lit[1] + spec * 0.95, lit[2] + spec]
}

/// Classic plasma with a slowly rotating palette.
fn plasma(u: f32, v: f32, p: f32) -> [f32; 3] {
    let (cx, cy) = (u - 0.89 + 0.3 * p.cos(), v - 0.5 + 0.2 * (2.0 * p).sin());
    let s = (u * 6.0 + p).sin()
        + (v * 5.0 - 2.0 * p).sin()
        + ((u + v) * 4.0 + p).sin()
        + ((cx * cx + cy * cy).sqrt() * 14.0 - p).sin();
    let t = s * 0.25 * std::f32::consts::PI + p;
    [0.55 + 0.45 * t.sin(), 0.25 + 0.25 * (t + 2.1).sin(), 0.6 + 0.4 * (t + 4.2).sin()].map(|c| c * c)
}

/// Northern lights: soft ribbons drifting over a night sky.
fn aurora(u: f32, v: f32, p: f32) -> [f32; 3] {
    let mut c = mix([0.0, 0.004, 0.02], [0.01, 0.02, 0.06], 1.0 - v);
    let ribbons: [(f32, f32, [f32; 3], f32); 3] =
        [(0.38, 1.0, [0.1, 1.0, 0.55], 2.5), (0.55, 2.0, [0.2, 0.7, 1.0], 3.5), (0.28, -1.0, [0.75, 0.25, 1.0], 1.8)];
    for (y0, n, col, f) in ribbons {
        let centre = y0 + 0.08 * (u * f + n * p).sin() + 0.04 * (u * f * 2.3 - 2.0 * n * p).sin();
        let d = (v - centre) / 0.05;
        let glow = (-d * d).exp() * (0.6 + 0.4 * (u * 11.0 - 3.0 * n * p).sin());
        // Rays hanging below each ribbon.
        let rays =
            if v > centre { (-(v - centre) * 7.0).exp() * (0.5 + 0.5 * (u * 40.0 + n * p).sin()) * 0.35 } else { 0.0 };
        let k = glow + rays;
        c = [c[0] + col[0] * k, c[1] + col[1] * k, c[2] + col[2] * k];
    }
    c
}
