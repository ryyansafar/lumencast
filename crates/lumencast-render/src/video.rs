//! Movie files as surface pictures (the Video source and Silhouette backdrops), decoded by
//! `lumencast-video`.
//!
//! Live hosts get one [`VideoPlayer`] per file: it decodes on its own thread and the renderer
//! uploads whichever frame is due when it draws, so a frame is never delayed by the decoder.
//! Offline renders (blocking loads: snapshots, tests) decode the exact frame for the render time
//! instead, so the same time always gives the same picture. A missing or unreadable file shows
//! the dim test card and is tried again when it changes on disk.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use lumencast_core::effects::VideoLoop;
use lumencast_video::{LoopMode, VideoError, VideoOptions, VideoPlayer};

use crate::media::MediaTexture;

/// How often a missing or unreadable movie is checked again.
const RETRY: Duration = Duration::from_secs(2);

/// What the editor can say about a video source.
#[derive(Clone, Debug, PartialEq)]
pub enum VideoStatus {
    Opening,
    Playing {
        width: u32,
        height: u32,
        /// Where the clip is and how long it is.
        position: Duration,
        duration: Duration,
        paused: bool,
    },
    /// The file does not exist (the message names it).
    Missing(String),
    /// The file exists but cannot be played (not a movie, unknown codec, no video on this OS).
    Unreadable(String),
}

pub(crate) fn loop_mode(mode: VideoLoop) -> LoopMode {
    match mode {
        VideoLoop::Loop => LoopMode::Loop,
        VideoLoop::Once => LoopMode::Once,
        VideoLoop::PingPong => LoopMode::PingPong,
    }
}

enum Decoder {
    Live(VideoPlayer),
    /// Offline: the clip's length, and the clip time of the frame in the texture.
    Exact {
        duration: Duration,
        shown: Option<Duration>,
    },
    Failed {
        status: VideoStatus,
        modified: Option<SystemTime>,
        checked: Instant,
    },
}

struct VideoState {
    decoder: Decoder,
    texture: Option<(MediaTexture, u64)>,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn failure(path: &Path, e: VideoError) -> Decoder {
    let name = path.display();
    let status = match e {
        VideoError::NotFound(_) => VideoStatus::Missing(format!("{name} can't be found")),
        other => VideoStatus::Unreadable(format!("{name} can't be played: {other}")),
    };
    log::warn!("video source: {status:?}");
    Decoder::Failed { status, modified: modified(path), checked: Instant::now() }
}

fn open(path: &Path, blocking: bool, mode: VideoLoop, speed: f32) -> Decoder {
    if blocking {
        return match lumencast_video::probe(path) {
            Ok(info) => Decoder::Exact { duration: info.duration, shown: None },
            Err(e) => failure(path, e),
        };
    }
    let options = VideoOptions { loop_mode: loop_mode(mode), speed, ..Default::default() };
    match VideoPlayer::open(path, options) {
        Ok(player) => Decoder::Live(player),
        Err(e) => failure(path, e),
    }
}

/// The movies in use, keyed by file.
#[derive(Default)]
pub(crate) struct Videos {
    files: HashMap<PathBuf, VideoState>,
}

impl Videos {
    /// The texture of movie `file` now, uploading a new frame when there is one. `time` is the
    /// render clock (seconds), used by offline renders.
    #[allow(clippy::too_many_arguments)]
    pub fn texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        file: &Path,
        mode: VideoLoop,
        speed: f32,
        time: f32,
        blocking: bool,
    ) -> Option<&MediaTexture> {
        let state = self
            .files
            .entry(file.to_path_buf())
            .or_insert_with(|| VideoState { decoder: open(file, blocking, mode, speed), texture: None });
        if let Decoder::Failed { modified: was, checked, .. } = &mut state.decoder {
            if checked.elapsed() >= RETRY {
                *checked = Instant::now();
                if modified(file) != *was {
                    state.decoder = open(file, blocking, mode, speed);
                }
            }
        }
        let frame = match &mut state.decoder {
            Decoder::Live(player) => {
                if (player.speed() - speed).abs() > 1e-4 {
                    player.set_speed(speed);
                }
                if player.loop_mode() != loop_mode(mode) {
                    player.set_loop_mode(loop_mode(mode));
                }
                player.latest_frame().map(|f| (f.width, f.height, f.counter, f.rgba.clone()))
            }
            Decoder::Exact { duration, shown } => {
                let play = Duration::from_secs_f64(f64::from(time.max(0.0)) * f64::from(speed));
                let t = lumencast_video::clip_time(play, *duration, loop_mode(mode));
                if *shown == Some(t) {
                    None
                } else {
                    match lumencast_video::frame_at(file, t) {
                        Ok(f) => {
                            *shown = Some(t);
                            Some((f.width, f.height, t.as_nanos() as u64 + 1, f.rgba))
                        }
                        Err(e) => {
                            state.decoder = failure(file, e);
                            None
                        }
                    }
                }
            }
            Decoder::Failed { .. } => None,
        };
        if let Some((width, height, counter, rgba)) = frame {
            let size = [width, height];
            let fresh = state.texture.as_ref().is_none_or(|(t, _)| t.size != size);
            if fresh {
                state.texture = Some((MediaTexture::new(device, size), 0));
            }
            let (tex, shown) = state.texture.as_mut().expect("set above");
            if *shown != counter {
                tex.upload(queue, &rgba);
                *shown = counter;
            }
        }
        state.texture.as_ref().map(|(t, _)| t)
    }

    /// The live player of `file`, for play, pause and seeking (`None` offline or before it opened).
    pub fn player(&self, file: &Path) -> Option<&VideoPlayer> {
        match &self.files.get(file)?.decoder {
            Decoder::Live(p) => Some(p),
            _ => None,
        }
    }

    pub fn status(&self, file: &Path) -> Option<VideoStatus> {
        let state = self.files.get(file)?;
        let size = state.texture.as_ref().map_or([0, 0], |(t, _)| t.size);
        Some(match &state.decoder {
            Decoder::Live(p) if state.texture.is_some() => VideoStatus::Playing {
                width: size[0],
                height: size[1],
                position: p.position(),
                duration: p.duration(),
                paused: p.is_paused(),
            },
            Decoder::Live(p) => match p.status() {
                lumencast_video::Status::Error(e) => VideoStatus::Unreadable(e),
                _ => VideoStatus::Opening,
            },
            Decoder::Exact { duration, shown } if state.texture.is_some() => VideoStatus::Playing {
                width: size[0],
                height: size[1],
                position: shown.unwrap_or_default(),
                duration: *duration,
                paused: false,
            },
            Decoder::Exact { .. } => VideoStatus::Opening,
            Decoder::Failed { status, .. } => status.clone(),
        })
    }

    /// Stops the players of files no longer used.
    pub fn retain(&mut self, used: &std::collections::HashSet<PathBuf>) {
        self.files.retain(|f, _| used.contains(f));
    }
}
