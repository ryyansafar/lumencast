# Sample clips

These clips are rendered by `../../examples/make_samples.rs` from mathematical patterns. They
contain no third-party footage, and every one loops seamlessly.

| File | Look | Size |
|---|---|---|
| `waves.mp4` | open water, glinting waves travelling in several directions | 2.3 MB |
| `plasma.mp4` | classic plasma with a slowly rotating magenta, orange and blue palette | 1.5 MB |
| `aurora.mp4` | northern-light ribbons drifting over a night sky | 1.8 MB |

All three: 1280x720, 10 s, 30 fps, H.264 High, a key frame every 15 frames, `yuv420p`.
Regenerate them with `cargo run --release -p lumencast-video --example make_samples`.
