# lumencast-video

Video files as projection content: looping abstract clips and people's own videos.

- **macOS**: AVFoundation (`AVAssetReader`). VideoToolbox decodes H.264, HEVC and ProRes on the
  hardware media engine. MP4 and MOV.
- **Windows / Linux**: builds, but `VideoPlayer::open` returns `VideoError::Unsupported`. The
  `ffmpeg` feature is reserved for a later backend.
- Audio tracks are ignored. There is no GPU or UI code in this crate.

## Using it

```rust
use lumencast_video::{LoopMode, VideoOptions, VideoPlayer};

let player = VideoPlayer::open("waves.mp4", VideoOptions { loop_mode: LoopMode::Loop, speed: 1.0, ..Default::default() })?;
// every render frame:
if let Some(frame) = player.latest_frame() {
    if frame.counter != last_counter { /* upload frame.rgba (width x height RGBA8 sRGB) */ }
}
player.pause(); player.seek(std::time::Duration::from_secs(3)); player.set_speed(2.0); player.play();
```

| API | Notes |
|---|---|
| `VideoPlayer::open(path, VideoOptions)` | Reads the header on the calling thread (about 20 ms) and returns `NotFound`, `Unreadable`, `NoVideoTrack` or `UnsupportedCodec` right there. Decoding runs on a `video` thread. |
| `latest_frame() -> Option<Arc<VideoFrame>>` | Picks the frame that is due *now* on the playback clock. It never waits; after a seek it keeps the previous frame until the new one is decoded. `None` only before the first frame. |
| `play`, `pause`, `is_paused`, `seek`, `restart`, `set_speed` (0.1 to 4), `speed`, `set_loop_mode`, `loop_mode` | Take effect at once. A seek lands on the frame that is on screen at that time. |
| `position`, `duration`, `size`, `fps`, `info`, `status`, `stats` | `status`: `Opening`, `Playing { fps }`, `Paused`, `Ended`, `Error(msg)`. On an error the player keeps the last frame and retries every 2 s. |
| `frame_at(path, t)` / `player.frame_at(t)` | Decodes one exact frame on the calling thread. The same `t` always gives the same bytes, and the player shows the same bytes. For offline renders and snapshots. |
| `clip_time(play_time, duration, mode)` | Where a player is in the clip after `play_time` of playback. Use it with `frame_at` for deterministic renders. |
| `probe(path)` | Size, fps, duration, codec and rotation, without decoding. |
| `encode::write_clip` | macOS AVAssetWriter (H.264, HEVC, ProRes 422 Proxy). It makes the sample clips and the test and benchmark clips. |

Frames are tightly packed RGBA8 (sRGB) with the top row first, the same layout as
`lumencast_camera::Frame`. Phone videos are turned the way they were filmed (`info.rotation`).

How playback works: the decoder thread keeps about 150 ms of frames ahead of the clock (at least
3 and at most 8). Before a pass ends, it starts decoding the next one (the loop restart, or the
first reverse chunk for ping-pong) half a second early, so loops have no gap. Backward playback
decodes the clip forwards in chunks of up to 48 MB (15 frames at 720p, 5 at 1080p) and shows
each chunk in reverse. This is smooth when key frames are close together, as in the bundled
clips (every 0.5 s) and in ProRes. For long-GOP phone footage the reverse half may drop frames.
When the decoder falls behind, it first skips copying frames that are already late. If it gets
more than 1 s behind (an overloaded machine), it jumps to the clock's place, at most once every
2 s, and counts the jump in `stats().jumps`. A Once clip always ends on its last frame.

## Sample clips

`assets/videos/{waves,plasma,aurora}.mp4`: 1280x720, 10 s, 30 fps, H.264 High, a key frame every
15 frames, 0.5 to 2.3 MB each. They loop seamlessly. `examples/make_samples.rs` renders them
procedurally and they contain no third-party material:

```sh
cargo run --release -p lumencast-video --example make_samples            # all three
cargo run --release -p lumencast-video --example make_samples -- assets/videos waves
```

## Examples and measurements

```sh
cargo run --release -p lumencast-video --example play_video -- <file> [speed] [loop|once|pingpong]
cargo run --release -p lumencast-video --example bench_video [max streams] [seconds]
```

The figures below come from `bench_video` on a MacBook Air M2 (8 cores, 16 GB) playing 1080p30
clips with a 60 Hz polling loop:

| 1080p30 streams | H.264: CPU % (process) / CPU ms per frame | HEVC | 30 fps held? |
|---|---|---|---|
| 1 | 4-5 % / 1.4-1.7 | 4-5 % / 1.5 | yes |
| 4 | 16-21 % / 1.4-1.8 | 18-22 % / 1.5-1.9 | yes |
| 8 | 50-57 % / 2.1-2.4 | 41-53 % / 1.7-2.2 | yes |
| 12 | 88-93 % / 2.5 | 86-92 % / 2.4-2.6 | yes |
| 14 | 108 % / 2.6 | 113 % / 2.7 | borderline (29.2-29.4 min) |
| 16+ | — | — | no (drops frames) |

"CPU ms per frame" is process CPU time divided by the frames shown. It covers the VideoToolbox
client work and our BGRA to RGBA copy (0.8 to 1.2 ms per 1080p frame on its own). Decoding itself
runs on the media engine and is not counted. The GPU upload (`queue.write_texture`, 8.3 MB per
1080p frame) comes on top, on the render thread. For a show, plan on at most 4 to 6 1080p streams
next to the renderer. The Air has no fan, so test long runs.

## Tests

```sh
cargo test -p lumencast-video
```

The unit tests drive the scheduling (loop, ping-pong, once, pause, seek, speed) with a synthetic
decoder, so they run on every platform. `tests/playback.rs` (macOS only) decodes the sample
clips and clips it writes into `target/tmp`:

- H.264, HEVC and ProRes, in MP4 and MOV
- colour order and rotation
- seamless loops, loop timing at 2x, ping-pong, Once
- errors for missing, garbage, empty and folder paths
- `frame_at` determinism
