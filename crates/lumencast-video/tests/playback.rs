//! Real decoding on macOS: the bundled sample clips plus small clips written by the tests
//! (H.264, HEVC and ProRes; MP4 and MOV).
#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use lumencast_video::encode::{write_clip, ClipSpec, Codec};
use lumencast_video::{frame_at, probe, LoopMode, Status, VideoError, VideoOptions, VideoPlayer};

const FRAME: f64 = 1.0 / 30.0;
/// Upper bound for waits; they normally finish in milliseconds, but other builds can starve the
/// machine.
const PATIENCE: Duration = Duration::from_secs(15);

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/videos").join(name)
}

fn tmp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lumencast-video");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn spec(codec: Codec, frames: u32) -> ClipSpec {
    ClipSpec { width: 320, height: 180, fps: 30, frames, codec, bitrate: None, keyframe_interval: 15, rotation: 0 }
}

/// Left half red, right half blue, with a white bar sweeping down as the clip plays.
fn paint(i: u32, frames: u32, w: usize, rgba: &mut [u8]) {
    let h = rgba.len() / 4 / w;
    let bar = i as usize * h / frames as usize;
    for (n, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (n % w, n / w);
        let c = if y.abs_diff(bar) < 4 {
            [255, 255, 255]
        } else if x < w / 2 {
            [230, 20, 20]
        } else {
            [20, 20, 230]
        };
        px.copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
}

/// A 2 s 320x180 H.264 clip, written once per test run.
fn short_clip() -> PathBuf {
    static CLIP: OnceLock<PathBuf> = OnceLock::new();
    CLIP.get_or_init(|| {
        let path = tmp("short.mp4");
        write_clip(&path, &spec(Codec::H264, 60), |i, rgba| paint(i, 60, 320, rgba)).unwrap();
        path
    })
    .clone()
}

/// Tests measure wall time; run them one at a time so the encoding and decoding ones do not
/// starve the timing ones.
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn wait_until(what: &str, limit: Duration, mut f: impl FnMut() -> bool) {
    let until = Instant::now() + limit;
    while !f() {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn pts(p: &VideoPlayer) -> f64 {
    p.latest_frame().map_or(-1.0, |f| f.pts.as_secs_f64())
}

/// Polls like a 250 Hz render loop for `d`. Returns (time, pts) whenever a new frame appears,
/// the longest time the picture did not change, and the longest this polling thread itself was
/// held up (on a busy machine the decoder thread is held up just the same, so freezes are only
/// blamed on the player beyond that).
fn watch(p: &VideoPlayer, d: Duration) -> (Vec<(Instant, f64)>, Duration, Duration) {
    let until = Instant::now() + d;
    let (mut seen, mut last_counter, mut last_change, mut longest) = (Vec::new(), 0, Instant::now(), Duration::ZERO);
    let (mut held_up, mut tick) = (Duration::ZERO, Instant::now());
    while Instant::now() < until {
        let f = p.latest_frame().expect("a frame is always available once playing");
        if f.counter != last_counter {
            longest = longest.max(last_change.elapsed());
            last_change = Instant::now();
            last_counter = f.counter;
            seen.push((Instant::now(), f.pts.as_secs_f64()));
        }
        thread::sleep(Duration::from_millis(4));
        held_up = held_up.max(tick.elapsed().saturating_sub(Duration::from_millis(4)));
        tick = Instant::now();
    }
    (seen, longest, held_up)
}

/// Why wall-clock limits cannot be checked right now, if the machine is overloaded (other builds
/// running): the correctness checks still run, only the real-time limits are skipped.
fn busy(held_up: Duration) -> Option<String> {
    let mut load = [0f64; 3];
    // SAFETY: getloadavg writes at most 3 values into the array.
    let n = unsafe { libc::getloadavg(load.as_mut_ptr(), 3) };
    let cores = thread::available_parallelism().map_or(8, |c| c.get()) as f64;
    let overloaded = n > 0 && load[0] > 1.5 * cores;
    (overloaded || held_up > Duration::from_millis(30)).then(|| {
        let why = format!("load {:.0} on {cores} cores, test thread held up {held_up:?}", load[0]);
        eprintln!("machine busy ({why}): skipping the real-time limits");
        why
    })
}

/// Waits until the shown frame moves backwards in time (a loop or a ping-pong turn) `times`
/// times, by at least `jump` clip seconds each.
fn wait_for_backwards(p: &VideoPlayer, jump: f64, times: usize) {
    let (mut last, mut count) = (pts(p), 0);
    wait_until("the picture to go back in time", PATIENCE, || {
        let t = pts(p);
        if t < last - jump + 1e-9 {
            count += 1;
        }
        last = t;
        count >= times
    });
}

/// The picture may not freeze for more than two video frames plus however long the machine
/// held our threads up.
fn assert_smooth(longest: Duration, held_up: Duration) {
    let allowed = Duration::from_millis(80) + held_up * 2;
    assert!(longest < allowed, "the picture froze for {longest:?} (allowed {allowed:?}; threads held up {held_up:?})");
}

fn wraps(seen: &[(Instant, f64)]) -> Vec<Instant> {
    seen.windows(2).filter(|w| w[1].1 + 0.5 < w[0].1).map(|w| w[1].0).collect()
}

#[test]
fn bundled_samples_are_720p30_ten_second_loops() {
    for name in ["waves.mp4", "plasma.mp4", "aurora.mp4"] {
        let path = sample(name);
        let bytes = std::fs::metadata(&path).unwrap().len();
        assert!(bytes < 3_000_000, "{name} is {bytes} bytes");
        let info = probe(&path).unwrap();
        assert_eq!((info.width, info.height), (1280, 720), "{name}");
        assert!((info.fps - 30.0).abs() < 0.01, "{name}: {} fps", info.fps);
        assert!((info.duration.as_secs_f64() - 10.0).abs() < FRAME, "{name}: {:?}", info.duration);
        assert_eq!(info.codec, "avc1");
        assert_eq!(info.rotation, 0);
        let p = VideoPlayer::open(&path, VideoOptions { start_paused: true, ..Default::default() }).unwrap();
        assert_eq!(p.size(), (1280, 720));
        assert_eq!(p.duration(), info.duration);
        wait_until("the first frame", PATIENCE, || p.latest_frame().is_some());
        let f = p.latest_frame().unwrap();
        assert_eq!((f.width, f.height, f.rgba.len()), (1280, 720, 1280 * 720 * 4));
        assert_eq!(f.pts, Duration::ZERO);
        assert_eq!(p.status(), Status::Paused);
    }
}

#[test]
fn samples_loop_seamlessly() {
    let _serial = serial();
    // The frame after the last one would be the first one: last and first differ by one step,
    // about as much as any two neighbouring frames do.
    let path = sample("plasma.mp4");
    let diff = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| u64::from(x.abs_diff(*y))).sum::<u64>();
    let at = |frame: u32| frame_at(&path, Duration::from_secs_f64(f64::from(frame) * FRAME)).unwrap();
    let (first, second, last) = (at(0), at(1), at(299));
    let step = diff(&first.rgba, &second.rgba);
    let seam = diff(&last.rgba, &first.rgba);
    assert!(seam < step * 2, "seam {seam} vs step {step}");
}

#[test]
fn colours_come_out_as_rgba() {
    let _serial = serial();
    let f = frame_at(short_clip(), Duration::ZERO).unwrap();
    let px = |x: usize, y: usize| &f.rgba[(y * f.width as usize + x) * 4..][..4];
    let (left, right) = (px(40, 120), px(280, 120));
    assert!(left[0] > 180 && left[2] < 70 && left[3] == 255, "left should be red: {left:?}");
    assert!(right[2] > 180 && right[0] < 70, "right should be blue: {right:?}");
}

#[test]
fn playing_advances_and_pause_holds() {
    let _serial = serial();
    let p = VideoPlayer::open(sample("waves.mp4"), VideoOptions::default()).unwrap();
    wait_until("the first frame", PATIENCE, || p.latest_frame().is_some());
    let (start, began) = (pts(&p), Instant::now());
    thread::sleep(Duration::from_millis(1100));
    let (moved, waited) = (pts(&p) - start, began.elapsed().as_secs_f64());
    if busy(Duration::from_secs_f64((waited - 1.1).max(0.0))).is_some() {
        wait_until("playback to move on", PATIENCE, || pts(&p) > start + 0.5);
    } else {
        assert!((moved - waited).abs() < 0.15, "moved {moved:.3} s in {waited:.3} s");
        assert!(matches!(p.status(), Status::Playing { fps } if fps > 15.0), "{:?}", p.status());
    }

    p.pause();
    thread::sleep(Duration::from_millis(50));
    let (held, counter, position) = (pts(&p), p.latest_frame().unwrap().counter, p.position());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(p.status(), Status::Paused);
    assert_eq!(p.latest_frame().unwrap().counter, counter, "no new frames while paused");
    assert_eq!(pts(&p), held);
    assert_eq!(p.position(), position);
    assert!((position.as_secs_f64() - held).abs() < 2.0 * FRAME);
    p.play();
    wait_until("playing again", PATIENCE, || pts(&p) > held + 0.1);
}

#[test]
fn seek_lands_within_one_frame() {
    let _serial = serial();
    let p = VideoPlayer::open(sample("aurora.mp4"), VideoOptions { start_paused: true, ..Default::default() }).unwrap();
    for target in [4.2, 9.9, 0.5, 7.0] {
        p.seek(Duration::from_secs_f64(target));
        wait_until("the seek", PATIENCE, || (pts(&p) - target).abs() <= FRAME + 1e-6);
        let shown = pts(&p);
        assert!(shown <= target + 1e-6 && shown > target - FRAME - 1e-6, "seek {target}: frame at {shown}");
        assert_eq!(p.position(), Duration::from_secs_f64(target));
    }
    // Paused after a seek: the frame is exactly the one frame_at gives.
    let exact = p.frame_at(Duration::from_secs(7)).unwrap();
    let shown = p.latest_frame().unwrap();
    assert_eq!(exact.pts, shown.pts);
    assert!(exact.rgba == shown.rgba, "the player and frame_at decode the same picture");
}

#[test]
fn loops_without_a_gap() {
    let _serial = serial();
    let p = VideoPlayer::open(short_clip(), VideoOptions::default()).unwrap();
    wait_until("the first frame", PATIENCE, || p.latest_frame().is_some());
    let (seen, longest, held_up) = watch(&p, Duration::from_millis(2600));
    if busy(held_up).is_some() {
        return wait_for_backwards(&p, 0.5, 1);
    }
    let wrapped = wraps(&seen);
    assert!(!wrapped.is_empty(), "the clip should have looped: {:?}", seen.iter().map(|s| s.1).collect::<Vec<_>>());
    // 30 fps content polled at 250 Hz: a new picture at least every two video frames.
    assert_smooth(longest, held_up);
    if held_up < Duration::from_millis(20) {
        let new_frames = seen.len() as f64 / 2.6;
        assert!(new_frames > 27.0, "{new_frames:.1} new frames per second");
    }
}

#[test]
fn double_speed_halves_the_loop_time() {
    let _serial = serial();
    let normal = VideoPlayer::open(short_clip(), VideoOptions::default()).unwrap();
    let fast = VideoPlayer::open(short_clip(), VideoOptions { speed: 2.0, ..Default::default() }).unwrap();
    wait_until("the first frames", PATIENCE, || normal.latest_frame().is_some() && fast.latest_frame().is_some());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let (until, mut held_up, mut tick) = (Instant::now() + Duration::from_millis(4500), Duration::ZERO, Instant::now());
    while Instant::now() < until {
        for (p, seen) in [(&normal, &mut a), (&fast, &mut b)] {
            let t = pts(p);
            if seen.last().is_none_or(|&(_, last)| last != t) {
                seen.push((Instant::now(), t));
            }
        }
        thread::sleep(Duration::from_millis(3));
        held_up = held_up.max(tick.elapsed().saturating_sub(Duration::from_millis(3)));
        tick = Instant::now();
    }
    if busy(held_up).is_some() {
        return wait_for_backwards(&fast, 0.5, 2);
    }
    // Clip seconds played against wall seconds, over every loop: the slope is the speed, and
    // the loop time is the clip length divided by it.
    let loop_time = |seen: &[(Instant, f64)]| {
        assert!(wraps(seen).len() >= 2, "need two loops, got {}", wraps(seen).len());
        let (t0, mut loops, mut last) = (seen[0].0, 0.0, seen[0].1);
        let points: Vec<(f64, f64)> = seen
            .iter()
            .map(|&(at, pts)| {
                if pts + 0.5 < last {
                    loops += 2.0;
                }
                last = pts;
                ((at - t0).as_secs_f64(), loops + pts)
            })
            .collect();
        let n = points.len() as f64;
        let (mx, my) = (points.iter().map(|p| p.0).sum::<f64>() / n, points.iter().map(|p| p.1).sum::<f64>() / n);
        let cov: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let var: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
        2.0 / (cov / var)
    };
    let (slow, quick) = (loop_time(&a), loop_time(&b));
    assert!((slow - 2.0).abs() < 0.1, "1x loop took {slow:.3} s");
    assert!((quick - 1.0).abs() < 0.05, "2x loop took {quick:.3} s");
    assert!((slow / quick - 2.0).abs() < 0.12, "2x should halve the loop time: {slow:.3} vs {quick:.3}");
}

#[test]
fn ping_pong_plays_backwards() {
    let _serial = serial();
    let options = VideoOptions { loop_mode: LoopMode::PingPong, speed: 2.0, ..Default::default() };
    let p = VideoPlayer::open(short_clip(), options).unwrap();
    wait_until("the first frame", PATIENCE, || p.latest_frame().is_some());
    let (seen, longest, held_up) = watch(&p, Duration::from_millis(2300));
    if busy(held_up).is_some() {
        return wait_for_backwards(&p, 0.02, 10);
    }
    let t: Vec<f64> = seen.iter().map(|s| s.1).collect();
    let (mut run, mut best) = (0, 0);
    for w in t.windows(2) {
        run = if w[1] < w[0] { run + 1 } else { 0 };
        best = best.max(run);
    }
    assert!(best >= 20, "expected a long backwards run: {t:?}");
    assert!(t.iter().any(|&x| x > 1.9) && t.iter().skip(10).any(|&x| x < 0.1), "{t:?}");
    assert!(t.windows(2).all(|w| (w[1] - w[0]).abs() < 0.5), "no jumps at the turns: {t:?}");
    assert_smooth(longest, held_up);
}

#[test]
fn once_ends_on_the_last_frame() {
    let _serial = serial();
    let options = VideoOptions { loop_mode: LoopMode::Once, speed: 4.0, ..Default::default() };
    let p = VideoPlayer::open(short_clip(), options).unwrap();
    wait_until("the end", PATIENCE, || p.status() == Status::Ended);
    wait_until("the last frame", PATIENCE, || (pts(&p) - (2.0 - FRAME)).abs() < 1e-3);
    assert_eq!(p.position(), p.duration());
    p.restart();
    wait_until("the restart", PATIENCE, || pts(&p) < 1.0);
    assert!(matches!(p.status(), Status::Playing { .. }));
}

#[test]
fn bad_files_give_clear_errors() {
    let _serial = serial();
    let missing = tmp("does-not-exist.mp4");
    assert_eq!(VideoPlayer::open(&missing, VideoOptions::default()).err(), Some(VideoError::NotFound(missing.clone())));
    assert!(matches!(frame_at(&missing, Duration::ZERO), Err(VideoError::NotFound(_))));

    let garbage = tmp("garbage.mp4");
    std::fs::write(&garbage, (0..50_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect::<Vec<_>>())
        .unwrap();
    let text = tmp("notes.mov");
    std::fs::write(&text, "this is not a movie").unwrap();
    let empty = tmp("empty.mp4");
    std::fs::write(&empty, b"").unwrap();
    for path in [&garbage, &text, &empty] {
        let err = VideoPlayer::open(path, VideoOptions::default()).err().expect("should fail");
        assert!(matches!(err, VideoError::Unreadable(_)), "{}: {err:?}", path.display());
        assert!(err.to_string().contains("not a video file"), "{err}");
    }
    let folder = tmp("");
    assert!(matches!(probe(&folder), Err(VideoError::Unreadable(_))));
}

#[test]
fn frame_at_is_deterministic() {
    let _serial = serial();
    let path = sample("waves.mp4");
    let a = frame_at(&path, Duration::from_secs_f64(3.3)).unwrap();
    let b = frame_at(&path, Duration::from_secs_f64(3.3)).unwrap();
    assert!(a.rgba == b.rgba, "same time, same bytes");
    assert_eq!(a.pts, Duration::from_secs_f64(99.0 * FRAME));
    let c = frame_at(&path, Duration::from_secs_f64(3.4)).unwrap();
    assert_eq!(c.pts, Duration::from_secs_f64(102.0 * FRAME));
    assert!(a.rgba != c.rgba);
    let end = frame_at(&path, Duration::from_secs(60)).unwrap();
    assert_eq!(end.pts, Duration::from_secs_f64(299.0 * FRAME), "past the end: the last frame");
}

#[test]
fn hevc_prores_and_mov_decode() {
    let _serial = serial();
    let cases = [
        ("hevc.mp4", Codec::Hevc, &["hvc1", "hev1"][..]),
        ("h264.mov", Codec::H264, &["avc1"][..]),
        ("hevc.mov", Codec::Hevc, &["hvc1", "hev1"][..]),
        ("prores.mov", Codec::ProRes422Proxy, &["apco"][..]),
    ];
    for (name, codec, fourccs) in cases {
        let path = tmp(name);
        write_clip(&path, &spec(codec, 30), |i, rgba| paint(i, 30, 320, rgba)).unwrap();
        let info = probe(&path).unwrap();
        assert!(fourccs.contains(&info.codec.as_str()), "{name}: codec {}", info.codec);
        assert_eq!((info.width, info.height), (320, 180), "{name}");
        assert!((info.duration.as_secs_f64() - 1.0).abs() < FRAME, "{name}: {:?}", info.duration);
        let f = frame_at(&path, Duration::from_secs_f64(0.5)).unwrap();
        assert_eq!(f.pts, Duration::from_secs_f64(15.0 * FRAME), "{name}");
        assert!(f.rgba[(90 * 320 + 40) * 4] > 180, "{name}: left half should be red");
        let p = VideoPlayer::open(&path, VideoOptions::default()).unwrap();
        wait_until(name, PATIENCE, || pts(&p) > 0.2);
    }
}

#[test]
fn rotated_phone_videos_come_out_upright() {
    let _serial = serial();
    let path = tmp("portrait.mov");
    let clip = ClipSpec { rotation: 90, ..spec(Codec::H264, 10) };
    // Stored landscape with a red top-left corner; shown turned 90° clockwise, so the red corner
    // ends up top right of a 180x320 picture.
    write_clip(&path, &clip, |_, rgba| {
        for (n, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let red = n % 320 < 80 && n / 320 < 60;
            px.copy_from_slice(if red { &[230, 20, 20, 255] } else { &[0, 0, 0, 255] });
        }
    })
    .unwrap();
    let info = probe(&path).unwrap();
    assert_eq!((info.width, info.height, info.rotation), (180, 320, 90));
    let f = frame_at(&path, Duration::ZERO).unwrap();
    assert_eq!((f.width, f.height), (180, 320));
    let red = |x: usize, y: usize| f.rgba[(y * 180 + x) * 4] > 150;
    assert!(red(160, 20) && !red(20, 20) && !red(160, 300), "red corner should be top right");
}

#[test]
fn many_players_at_once() {
    let _serial = serial();
    let players: Vec<VideoPlayer> = ["waves.mp4", "plasma.mp4", "aurora.mp4"]
        .map(|n| VideoPlayer::open(sample(n), VideoOptions::default()).unwrap())
        .into();
    wait_until("all first frames", PATIENCE, || players.iter().all(|p| p.latest_frame().is_some()));
    for p in &players {
        wait_until("every clip playing", PATIENCE, || pts(p) > 0.2);
    }
    drop(players);
}
