//! Small copies of what projectors show, read back to the CPU without ever waiting for the GPU:
//! for "Ignore the projection", which predicts what the camera sees from what the projector
//! showed one camera delay ago.
//!
//! Each frame, every tapped projector's finished output is drawn down to a small texture
//! ([`TAP_COLS`] x 2 wide), copied into a buffer and mapped asynchronously; finished buffers are
//! picked up on later frames (two or three frames later, well within the camera's delay),
//! halved on the CPU and kept in a short ring with the time they were drawn.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use lumencast_core::projection_subtract::OutputFrame;

use crate::blit::Blitter;
use crate::gpu::{RenderTarget, COLOR_FORMAT};

/// Columns of the copies kept (rows follow the projector's aspect).
pub const TAP_COLS: u32 = 160;
/// How long copies are kept, seconds.
pub const KEEP_S: f64 = 1.0;
/// Copies in flight at most per projector (a slow GPU skips frames rather than piling up).
const IN_FLIGHT: usize = 4;

const WAITING: u8 = 0;
const MAPPED: u8 = 1;
const FAILED: u8 = 2;

struct Pending {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    time: f64,
}

struct Tap {
    target: RenderTarget,
    blitter: Blitter,
    padded: u32,
    pending: VecDeque<Pending>,
    free: Vec<wgpu::Buffer>,
    ring: VecDeque<OutputFrame>,
}

impl Tap {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let padded = (size[0] * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        Self {
            target: RenderTarget::new(device, size, false),
            blitter: Blitter::new(device, COLOR_FORMAT),
            padded,
            pending: VecDeque::new(),
            free: Vec::new(),
            ring: VecDeque::new(),
        }
    }

    fn buffer(&mut self, device: &wgpu::Device) -> wgpu::Buffer {
        self.free.pop().unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("output tap"),
                size: u64::from(self.padded * self.target.size[1]),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        })
    }

    /// The finished copies, halved, into the ring.
    fn collect(&mut self) {
        while self.pending.front().is_some_and(|p| p.state.load(Ordering::Acquire) != WAITING) {
            let Some(p) = self.pending.pop_front() else { break };
            if p.state.load(Ordering::Acquire) == MAPPED {
                if let Some(frame) = self.read(&p) {
                    self.ring.push_back(frame);
                }
                p.buffer.unmap();
            }
            self.free.push(p.buffer);
        }
        let newest = self.ring.back().map_or(f64::NEG_INFINITY, |f| f.time);
        while self.ring.front().is_some_and(|f| newest - f.time > KEEP_S) {
            self.ring.pop_front();
        }
    }

    fn read(&self, p: &Pending) -> Option<OutputFrame> {
        let [w, h] = self.target.size;
        let data = p.buffer.slice(..).get_mapped_range().ok()?;
        let rows: Vec<&[u8]> = data.chunks(self.padded as usize).map(|r| &r[..(w * 4) as usize]).collect();
        let (hw, hh) = (w / 2, h / 2);
        let mut rgba = Vec::with_capacity((hw * hh * 4) as usize);
        for y in 0..hh as usize {
            for x in 0..hw as usize {
                for c in 0..4 {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| u32::from(rows[2 * y + dy][(2 * x + dx) * 4 + c]))
                        .sum();
                    rgba.push((sum / 4) as u8);
                }
            }
        }
        Some(OutputFrame { width: hw, height: hh, rgba: Arc::new(rgba), time: p.time })
    }
}

/// The size of a projector's tap texture (twice the copies kept).
fn tap_size(output: [u32; 2]) -> [u32; 2] {
    let rows = (TAP_COLS as f32 * output[1].max(1) as f32 / output[0].max(1) as f32).round() as u32;
    [TAP_COLS * 2, rows.clamp(4, TAP_COLS * 2) * 2]
}

/// The copies of every tapped projector.
#[derive(Default)]
pub struct OutputTap {
    taps: HashMap<u32, Tap>,
}

impl OutputTap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops tapping projectors not in `keep`.
    pub fn retain(&mut self, keep: &[u32]) {
        self.taps.retain(|id, _| keep.contains(id));
    }

    /// Picks up finished copies (never waits).
    pub fn poll(&mut self, device: &wgpu::Device) {
        if self.taps.is_empty() {
            return;
        }
        if let Err(e) = device.poll(wgpu::PollType::Poll) {
            log::debug!("output tap poll: {e}");
        }
        for tap in self.taps.values_mut() {
            tap.collect();
        }
    }

    /// Copies what `projector` shows now (`output`, drawn at `time`).
    pub fn capture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        projector: u32,
        output: &RenderTarget,
        time: f64,
    ) {
        let size = tap_size(output.size);
        let tap = self.taps.entry(projector).or_insert_with(|| Tap::new(device, size));
        if tap.target.size != size {
            *tap = Tap::new(device, size);
        }
        if tap.pending.len() >= IN_FLIGHT || tap.pending.back().is_some_and(|p| p.time >= time) {
            return;
        }
        let buffer = tap.buffer(device);
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("output tap") });
        let aspect = output.size[0] as f32 / output.size[1].max(1) as f32;
        let (dst, dst_size) = (&tap.target.view, tap.target.size);
        tap.blitter.draw(device, queue, &mut enc, &output.view, output.generation, aspect, dst, dst_size);
        enc.copy_texture_to_buffer(
            tap.target.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(tap.padded),
                    rows_per_image: Some(size[1]),
                },
            },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        queue.submit(Some(enc.finish()));
        let state = Arc::new(AtomicU8::new(WAITING));
        let s = state.clone();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            s.store(if r.is_ok() { MAPPED } else { FAILED }, Ordering::Release);
        });
        tap.pending.push_back(Pending { buffer, state, time });
    }

    /// The copy of `projector` drawn closest to `time` (`None` before the first arrives).
    pub fn frame_at(&self, projector: u32, time: f64) -> Option<&OutputFrame> {
        let ring = &self.taps.get(&projector)?.ring;
        ring.iter().min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()))
    }

    /// How many copies `projector` has now.
    pub fn len(&self, projector: u32) -> usize {
        self.taps.get(&projector).map_or(0, |t| t.ring.len())
    }

    pub fn is_empty(&self) -> bool {
        self.taps.values().all(|t| t.ring.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_sizes_follow_the_projector() {
        assert_eq!(tap_size([1920, 1080]), [320, 180]);
        assert_eq!(tap_size([1280, 800]), [320, 200]);
        assert_eq!(tap_size([1920, 0]), [320, 8], "never empty");
    }
}
