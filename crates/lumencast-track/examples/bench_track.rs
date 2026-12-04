//! Times `PeopleTracker::process` on synthetic 1920x1080 and 1280x720 frames with three
//! moving people and one standing still: `cargo run --release -p lumencast-track --example
//! bench_track`. Prints min / median / mean / p99 / max ms per frame (load on the machine
//! shows up in p99 and max) and the people found per frame (4.0 when tracking is right).

use std::time::{Duration, Instant};

use lumencast_track::{PeopleTracker, TrackConfig};

/// Distinct pre-rendered frames: one period of the people's (smooth, looping) movement.
const FRAMES: usize = 24;
const RUNS: usize = 900;

fn xorshift(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

fn background(w: usize, h: usize) -> Vec<u8> {
    let mut rng = 0x2545_F491_4F6C_DD1D;
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let l = 90.0 + 20.0 * (u * 23.0).sin() * (v * 17.0).cos() + 15.0 * u + (xorshift(&mut rng) % 21) as f32;
            out.extend_from_slice(&[(l + 8.0) as u8, l as u8, (l - 8.0) as u8, 255]);
        }
    }
    out
}

fn frame(bg: &[u8], w: usize, h: usize, k: usize, rng: &mut u64) -> Vec<u8> {
    let mut f = bg.to_vec();
    for px in f.as_chunks_mut::<4>().0 {
        let n = (xorshift(rng) % 9) as i16 - 4;
        for c in &mut px[..3] {
            *c = (*c as i16 + n).clamp(0, 255) as u8;
        }
    }
    let a = std::f32::consts::TAU * k as f32 / FRAMES as f32;
    let people = [(0.2 + 0.08 * a.sin(), 0.5), (0.45, 0.5 + 0.1 * a.cos()), (0.68 + 0.06 * a.cos(), 0.45), (0.88, 0.6)];
    for (cx, cy) in people {
        let (rx, ry) = (0.04 * w as f32, 0.12 * h as f32);
        let (cx, cy) = (cx * w as f32, cy * h as f32);
        for y in (cy - ry) as usize..(cy + ry) as usize {
            for x in (cx - rx) as usize..(cx + rx) as usize {
                let (dx, dy) = ((x as f32 - cx) / rx, (y as f32 - cy) / ry);
                if dx * dx + dy * dy <= 1.0 {
                    // A check pattern that moves with the person, like clothes.
                    let check = ((x as f32 - cx) / 24.0).floor() as i32 + ((y as f32 - cy) / 24.0).floor() as i32;
                    let l = if check.rem_euclid(2) == 0 { 230 } else { 200 };
                    f[(y * w + x) * 4..(y * w + x) * 4 + 3].copy_from_slice(&[l, l, l]);
                }
            }
        }
    }
    f
}

fn bench(w: usize, h: usize, config: &TrackConfig) {
    let bg = background(w, h);
    let mut rng = 0x9E37_79B9_7F4A_7C15;
    let frames: Vec<Vec<u8>> = (0..FRAMES).map(|k| frame(&bg, w, h, k, &mut rng)).collect();
    let mut tracker = PeopleTracker::new(config.clone()).unwrap();
    let start = Instant::now();
    let mut ts = start;
    for _ in 0..config.learn_frames {
        tracker.process(&bg, w as u32, h as u32, ts).unwrap();
        ts += Duration::from_micros(33_333);
    }
    let mut times = Vec::with_capacity(RUNS);
    let mut people = 0;
    for i in 0..RUNS {
        let f = &frames[i % FRAMES];
        let t0 = Instant::now();
        let out = tracker.process(f, w as u32, h as u32, ts).unwrap();
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
        people += out.people.len();
        ts += Duration::from_micros(33_333);
    }
    times.sort_by(f64::total_cmp);
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    println!(
        "{w}x{h} -> {}x{} {:?}: min {:.3}, median {:.3}, mean {mean:.3}, p99 {:.3}, max {:.3} ms/frame ({:.1} people/frame)",
        config.grid_width,
        config.grid_height,
        config.mode,
        times[0],
        times[times.len() / 2],
        times[times.len() * 99 / 100],
        times[times.len() - 1],
        people as f64 / RUNS as f64,
    );
}

fn main() {
    let background = TrackConfig::default();
    let motion = TrackConfig { mode: lumencast_track::DetectMode::Motion, ..Default::default() };
    bench(1920, 1080, &background);
    bench(1920, 1080, &motion);
    bench(1280, 720, &background);
    // Input already at grid size: everything except the downscale.
    bench(320, 180, &background);
}
