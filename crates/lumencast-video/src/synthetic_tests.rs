//! The player's scheduling (loops, ping-pong, pause, seek, speed) against a synthetic decoder,
//! so it runs on every platform.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::backend::{Media, Reader};
use crate::worker::decode_one;
use crate::{LoopMode, Status, VideoError, VideoInfo, VideoOptions, VideoPlayer, MAX_SPEED};

/// A clip of `frames` frames at `fps`; each 1x1 picture holds its frame number. Decoding a
/// frame takes `delay`.
struct Synth {
    info: VideoInfo,
    frames: usize,
    delay: Duration,
}

struct SynthReader {
    next: usize,
    end: usize,
    fps: f64,
    delay: Duration,
}

impl Media for Synth {
    fn info(&self) -> &VideoInfo {
        &self.info
    }

    fn read(&self, from: f64, to: Option<f64>) -> Result<Box<dyn Reader>, VideoError> {
        let fps = f64::from(self.info.fps);
        let first = ((from * fps + 1e-9).floor() as usize).min(self.frames);
        let end = to.map_or(self.frames, |to| ((to * fps - 1e-9).ceil() as usize).min(self.frames));
        Ok(Box::new(SynthReader { next: first, end, fps, delay: self.delay }))
    }
}

impl Reader for SynthReader {
    fn advance(&mut self) -> Result<Option<(f64, f64)>, VideoError> {
        if self.next >= self.end {
            return Ok(None);
        }
        thread::sleep(self.delay);
        self.next += 1;
        Ok(Some(((self.next - 1) as f64 / self.fps, 1.0 / self.fps)))
    }

    fn pixels(&mut self, out: &mut Vec<u8>) -> Result<(u32, u32), VideoError> {
        out.clear();
        out.extend_from_slice(&[(self.next - 1) as u8, 0, 0, 255]);
        Ok((1, 1))
    }
}

fn synth(frames: usize, fps: f32, options: VideoOptions) -> VideoPlayer {
    slow_synth(frames, fps, Duration::ZERO, options)
}

fn slow_synth(frames: usize, fps: f32, delay: Duration, options: VideoOptions) -> VideoPlayer {
    let info = VideoInfo {
        path: PathBuf::from("synthetic"),
        width: 1,
        height: 1,
        fps,
        duration: Duration::from_secs_f64(frames as f64 / f64::from(fps)),
        codec: "test".into(),
        rotation: 0,
    };
    let i = info.clone();
    let opener = move |_: &Path| -> Result<Box<dyn Media>, VideoError> {
        Ok(Box::new(Synth { info: i.clone(), frames, delay }))
    };
    VideoPlayer::start(info, Arc::new(opener), options)
}

fn index(p: &VideoPlayer) -> Option<u8> {
    p.latest_frame().map(|f| f.rgba[0])
}

/// Samples the shown frame number every 2 ms for `d`.
fn watch(p: &VideoPlayer, d: Duration) -> Vec<(Instant, u8)> {
    let until = Instant::now() + d;
    let mut seen = Vec::new();
    while Instant::now() < until {
        if let Some(i) = index(p) {
            if seen.last().is_none_or(|&(_, last)| last != i) {
                seen.push((Instant::now(), i));
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
    seen
}

fn wait_for(p: &VideoPlayer, f: impl Fn(&VideoPlayer) -> bool) {
    let until = Instant::now() + Duration::from_secs(2);
    while !f(p) {
        assert!(Instant::now() < until, "timed out; status {:?}", p.status());
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn plays_forward_and_loops_without_gaps() {
    let p = synth(30, 30.0, VideoOptions { speed: 4.0, ..Default::default() });
    wait_for(&p, |p| p.latest_frame().is_some());
    let seen = watch(&p, Duration::from_millis(900));
    let wraps = seen.windows(2).filter(|w| w[1].1 < w[0].1).count();
    assert!(wraps >= 3, "{wraps} wraps in {seen:?}");
    let longest = seen.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap();
    assert!(longest < Duration::from_millis(40), "a frame stayed {longest:?}");
    assert!(matches!(p.status(), Status::Playing { fps } if fps > 50.0), "{:?}", p.status());
}

#[test]
fn ping_pong_plays_backwards() {
    let p = synth(20, 20.0, VideoOptions { loop_mode: LoopMode::PingPong, speed: 4.0, ..Default::default() });
    wait_for(&p, |p| p.latest_frame().is_some());
    let seen = watch(&p, Duration::from_millis(700));
    let frames: Vec<u8> = seen.iter().map(|s| s.1).collect();
    let down = frames.windows(2).filter(|w| w[1] < w[0]).count();
    let up = frames.windows(2).filter(|w| w[1] > w[0]).count();
    assert!(down >= 10 && up >= 10, "{frames:?}");
    assert!(frames.contains(&19) && frames.contains(&0), "{frames:?}");
    // Going back never jumps to the start: steps are single frames (or a few at 4x).
    assert!(frames.windows(2).all(|w| w[0].abs_diff(w[1]) <= 4), "{frames:?}");
}

#[test]
fn once_ends_on_the_last_frame() {
    let p = synth(20, 20.0, VideoOptions { loop_mode: LoopMode::Once, speed: 4.0, ..Default::default() });
    wait_for(&p, |p| p.status() == Status::Ended);
    thread::sleep(Duration::from_millis(50));
    assert_eq!(index(&p), Some(19));
    assert_eq!(p.position(), p.duration());
    p.play();
    wait_for(&p, |p| index(p) < Some(10));
    assert!(matches!(p.status(), Status::Playing { .. }));
}

#[test]
fn a_slow_decoder_jumps_to_the_clock_and_still_ends_on_the_last_frame() {
    // 100 frames at 25 fps played at 4x need 100 frames a second; this decoder makes 50.
    let options = VideoOptions { loop_mode: LoopMode::Once, speed: 4.0, ..Default::default() };
    let p = slow_synth(100, 25.0, Duration::from_millis(20), options);
    wait_for(&p, |p| p.status() == Status::Ended);
    let until = Instant::now() + Duration::from_secs(3);
    while index(&p) != Some(99) {
        assert!(Instant::now() < until, "the last frame never came: {:?}", index(&p));
        thread::sleep(Duration::from_millis(5));
    }
    assert!(p.stats().jumps >= 1, "{:?}", p.stats());
}

#[test]
fn pause_holds_and_seek_lands_on_the_frame() {
    let p = synth(100, 25.0, VideoOptions { start_paused: true, ..Default::default() });
    wait_for(&p, |p| p.latest_frame().is_some());
    assert_eq!(p.status(), Status::Paused);
    assert_eq!(index(&p), Some(0));
    p.seek(Duration::from_secs_f64(2.5));
    wait_for(&p, |p| index(p) == Some(62));
    let before = p.latest_frame().unwrap().counter;
    thread::sleep(Duration::from_millis(100));
    assert_eq!(p.latest_frame().unwrap().counter, before, "paused: no new frames");
    assert_eq!(p.position(), Duration::from_secs_f64(2.5));
    p.play();
    wait_for(&p, |p| index(p) > Some(63));
}

#[test]
fn mode_and_speed_changes_keep_the_place() {
    let p = synth(100, 25.0, VideoOptions { start_paused: true, ..Default::default() });
    p.seek(Duration::from_secs(1));
    p.set_loop_mode(LoopMode::PingPong);
    assert_eq!(p.loop_mode(), LoopMode::PingPong);
    assert_eq!(p.position(), Duration::from_secs(1));
    p.set_speed(100.0);
    assert_eq!(p.speed(), MAX_SPEED);
    p.set_speed(f32::NAN);
    assert_eq!(p.speed(), 1.0);
    wait_for(&p, |p| index(p) == Some(25));
}

#[test]
fn frame_at_picks_the_frame_on_screen() {
    let media = Synth {
        info: VideoInfo {
            path: PathBuf::from("synthetic"),
            width: 1,
            height: 1,
            fps: 10.0,
            duration: Duration::from_secs(1),
            codec: "test".into(),
            rotation: 0,
        },
        frames: 10,
        delay: Duration::ZERO,
    };
    let at = |s: f64| decode_one(&media, Duration::from_secs_f64(s)).unwrap().rgba[0];
    assert_eq!(at(0.0), 0);
    assert_eq!(at(0.35), 3);
    assert_eq!(at(0.4), 4);
    assert_eq!(at(5.0), 9, "past the end: the last frame");
}
