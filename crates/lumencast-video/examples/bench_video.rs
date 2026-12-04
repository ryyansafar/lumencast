//! How many 1080p30 streams this Mac sustains, and what each frame costs the CPU.
//!
//!     cargo run --release -p lumencast-video --example bench_video [max streams] [seconds]
//!
//! Writes 10 s 1920x1080 30 fps H.264 and HEVC clips to the target folder (once), then plays 1,
//! 2, 4, ... copies at the same time while a fake renderer asks every player for its frame 60
//! times a second and reads each new frame once (like a texture upload would). Reports new
//! frames per second per stream, process CPU time per shown frame, and the decoder thread's
//! own timings. A stream counts as sustained at 29+ new frames per second.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use lumencast_video::encode::{write_clip, ClipSpec, Codec};
use lumencast_video::{VideoOptions, VideoPlayer};

fn main() {
    let mut args = std::env::args().skip(1);
    let max: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(12);
    let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(5.0);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bench-clips");
    std::fs::create_dir_all(&dir).expect("create target/bench-clips");
    for (codec, name) in [(Codec::H264, "h264"), (Codec::Hevc, "hevc")] {
        let path = clip(&dir, codec, name);
        println!("\n{name} 1920x1080 30 fps ({:.1} MB)", std::fs::metadata(&path).map_or(0, |m| m.len()) as f64 / 1e6);
        println!("streams  new fps/stream (min..avg)  CPU %  CPU ms/frame  decode ms  copy ms  dropped");
        let mut n = 1;
        while n <= max {
            let r = run(&path, n, seconds);
            println!(
                "{n:>7}  {:>6.1} .. {:<6.1}             {:>5.0}  {:>12.2}  {:>9.2}  {:>7.2}  {:>7}{}",
                r.min_fps,
                r.avg_fps,
                r.cpu_percent,
                r.cpu_ms_per_frame,
                r.decode_ms,
                r.copy_ms,
                r.dropped,
                if r.min_fps >= 29.0 { "" } else { "  <- not sustained" }
            );
            n = if n < 2 { n + 1 } else { n + 2 };
        }
    }
}

fn clip(dir: &Path, codec: Codec, name: &str) -> PathBuf {
    let path = dir.join(format!("bench-1080p30-{name}.mp4"));
    if !path.exists() {
        let spec = ClipSpec {
            width: 1920,
            height: 1080,
            fps: 30,
            frames: 300,
            codec,
            bitrate: Some(12_000_000),
            keyframe_interval: 60,
            rotation: 0,
        };
        // Moving detail everywhere so the encoder cannot cheat with flat areas.
        write_clip(&path, &spec, |i, rgba| {
            for (n, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = ((n % 1920) as u32, (n / 1920) as u32);
                let v = x.wrapping_mul(7) ^ y.wrapping_mul(13) ^ i.wrapping_mul(5);
                px.copy_from_slice(&[(v ^ (x + i * 3)) as u8, (y + i * 2) as u8, (v >> 2) as u8, 255]);
            }
        })
        .expect("write the benchmark clip");
    }
    path
}

struct Report {
    min_fps: f64,
    avg_fps: f64,
    cpu_percent: f64,
    cpu_ms_per_frame: f64,
    decode_ms: f64,
    copy_ms: f64,
    dropped: u64,
}

fn run(path: &Path, n: usize, seconds: f64) -> Report {
    let players: Vec<VideoPlayer> = (0..n)
        .map(|i| {
            let p = VideoPlayer::open(path, VideoOptions::default()).expect("open the benchmark clip");
            p.seek(Duration::from_secs_f64(i as f64 * 10.0 / n as f64));
            p
        })
        .collect();
    // Warm up: every player decoding.
    let warm = Instant::now();
    while players.iter().any(|p| p.latest_frame().is_none()) && warm.elapsed() < Duration::from_secs(5) {
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(500));
    let before: Vec<_> = players.iter().map(|p| p.stats()).collect();
    let (cpu0, t0) = (cpu_time(), Instant::now());
    let mut counters = vec![0u64; n];
    let mut new_frames = vec![0u64; n];
    let mut checksum = 0u64;
    while t0.elapsed().as_secs_f64() < seconds {
        for (i, p) in players.iter().enumerate() {
            if let Some(f) = p.latest_frame() {
                if f.counter != counters[i] {
                    counters[i] = f.counter;
                    new_frames[i] += 1;
                    // Touch the picture like an upload would (one byte per cache line).
                    checksum += f.rgba.iter().step_by(64).map(|&b| u64::from(b)).sum::<u64>();
                }
            }
        }
        thread::sleep(Duration::from_micros(16_667));
    }
    let (wall, cpu) = (t0.elapsed().as_secs_f64(), cpu_time() - cpu0);
    std::hint::black_box(checksum);
    let after: Vec<_> = players.iter().map(|p| p.stats()).collect();
    let fps: Vec<f64> = new_frames.iter().map(|&f| f as f64 / wall).collect();
    let total: u64 = new_frames.iter().sum();
    let mean =
        |f: &dyn Fn(&lumencast_video::Stats) -> f32| after.iter().map(|s| f64::from(f(s))).sum::<f64>() / n as f64;
    Report {
        min_fps: fps.iter().cloned().fold(f64::MAX, f64::min),
        avg_fps: fps.iter().sum::<f64>() / n as f64,
        cpu_percent: cpu / wall * 100.0,
        cpu_ms_per_frame: cpu * 1000.0 / total.max(1) as f64,
        decode_ms: mean(&|s| s.decode_ms),
        copy_ms: mean(&|s| s.convert_ms),
        dropped: after.iter().zip(&before).map(|(a, b)| a.dropped - b.dropped).sum(),
    }
}

/// User + system CPU seconds used by this process so far.
#[cfg(unix)]
fn cpu_time() -> f64 {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: getrusage fills the struct it is given.
    let usage = unsafe {
        libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr());
        usage.assume_init()
    };
    let secs = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    secs(usage.ru_utime) + secs(usage.ru_stime)
}

#[cfg(not(unix))]
fn cpu_time() -> f64 {
    0.0
}
