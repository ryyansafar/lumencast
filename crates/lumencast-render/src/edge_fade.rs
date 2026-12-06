//! Projector edge fade: a black frame drawn last in a projector's surface pass, opaque at the
//! image border and clear a fade width in (projector pixels at 1080 lines), round at the
//! corners. Like a mask's Feather ([`crate::mask_edge`]) it is plain geometry with a value per
//! vertex: 0 at the border and 1 at the inner edge, which the shader turns into opacity. It hides
//! the faint grey rectangle a projector shows around content that fills its image. Guides are
//! drawn after it, so they never fade.

use std::collections::HashMap;

use glam::Vec2;
use lumencast_core::{EdgeFade, Projector};

use crate::gpu::{self, DepthMode, PipelineDesc, COLOR_FORMAT};
use crate::soft_edge::reference_size;

/// One frame vertex: x, y in normalised output coordinates and the fade value there.
pub type FadeVertex = [f32; 3];

/// Largest angle one triangle of a round corner covers (radians).
const FAN_STEP: f32 = std::f32::consts::PI / 24.0;

/// A projector's frame: what it was made for, its vertices and how many there are.
struct Frame {
    key: (EdgeFade, Vec2),
    buffer: wgpu::Buffer,
    count: u32,
}

pub(crate) struct EdgeFadePass {
    pipeline: wgpu::RenderPipeline,
    /// The pipeline has one empty bind group (the shader reads no resources).
    bind: wgpu::BindGroup,
    frames: HashMap<u32, Frame>,
}

impl EdgeFadePass {
    pub fn new(device: &wgpu::Device, samples: u32) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/edge_fade.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[] });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &[] });
        let vertices = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<FadeVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 0, shader_location: 0 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32, offset: 8, shader_location: 1 },
            ],
        };
        let pipeline = gpu::pipeline(
            device,
            PipelineDesc {
                label: "projector edge fade",
                module: &module,
                entries: ["vs_main", "fs_main"],
                layout: &layout,
                buffers: &[Some(vertices)],
                topology: wgpu::PrimitiveTopology::TriangleList,
                depth: DepthMode::None,
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                samples,
                constants: &[],
            },
        );
        Self { pipeline, bind, frames: HashMap::new() }
    }

    /// Makes (or updates) the projector's frame before its pass begins. False when the
    /// projector has no edge fade (nothing to draw).
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &Projector) -> bool {
        if !p.edge_fade.active() || p.blackout {
            self.frames.remove(&p.id);
            return false;
        }
        let key = (p.edge_fade, reference_size(p.aspect()));
        if self.frames.get(&p.id).is_some_and(|f| f.key == key) {
            return true;
        }
        let mesh = frame_mesh(key.1, key.0.width);
        let bytes: &[u8] = bytemuck::cast_slice(&mesh);
        let fits = self.frames.get(&p.id).is_some_and(|f| f.buffer.size() >= bytes.len() as u64);
        if !fits {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("projector edge fade"),
                size: bytes.len().max(16) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.frames.insert(p.id, Frame { key, buffer, count: 0 });
        }
        let frame = self.frames.get_mut(&p.id).expect("made above");
        queue.write_buffer(&frame.buffer, 0, bytes);
        frame.key = key;
        frame.count = mesh.len() as u32;
        true
    }

    /// Draws the projector's frame (call last in its surface pass, after [`Self::prepare`]).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, projector: u32) {
        let Some(frame) = self.frames.get(&projector).filter(|f| f.count > 0) else { return };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, frame.buffer.slice(..));
        pass.draw(0..frame.count, 0..1);
    }

    /// Drops the frames of projectors that no longer exist.
    pub fn retain(&mut self, alive: impl Fn(u32) -> bool) {
        self.frames.retain(|id, _| alive(*id));
    }
}

/// The frame on an image measured as `size` pixels, fading over `width` pixels (at most just
/// under half the shorter side): a strip along each side and, in each corner, a fan round the
/// inner corner (so the fade has no crease along the diagonal) with the corner beyond it black.
pub fn frame_mesh(size: Vec2, width: f32) -> Vec<FadeVertex> {
    let w = width.clamp(0.0, size.x.min(size.y) * 0.49);
    if w <= 0.0 {
        return Vec::new();
    }
    let (x1, y1) = (size.x - w, size.y - w);
    let mut out: Vec<(Vec2, f32)> = Vec::new();
    let mut quad = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| {
        out.extend([(a, 0.0), (b, 0.0), (c, 1.0), (a, 0.0), (c, 1.0), (d, 1.0)]);
    };
    quad(Vec2::new(w, 0.0), Vec2::new(x1, 0.0), Vec2::new(x1, w), Vec2::new(w, w));
    quad(Vec2::new(size.x, w), Vec2::new(size.x, y1), Vec2::new(x1, y1), Vec2::new(x1, w));
    quad(Vec2::new(x1, size.y), Vec2::new(w, size.y), Vec2::new(w, y1), Vec2::new(x1, y1));
    quad(Vec2::new(0.0, y1), Vec2::new(0.0, w), Vec2::new(w, w), Vec2::new(w, y1));
    let corners = [(Vec2::new(w, w), Vec2::ZERO), (Vec2::new(x1, w), Vec2::new(size.x, 0.0))];
    let corners = corners.into_iter().chain([(Vec2::new(x1, y1), size), (Vec2::new(w, y1), Vec2::new(0.0, size.y))]);
    let steps = (std::f32::consts::FRAC_PI_2 / FAN_STEP).ceil() as usize;
    for (centre, corner) in corners {
        // The arc runs from straight out along x to straight out along y, through the corner.
        let out_dir = (corner - centre).signum();
        let arc = |k: usize| {
            let a = k as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
            centre + Vec2::new(a.cos() * out_dir.x, a.sin() * out_dir.y) * w
        };
        for k in 0..steps {
            out.extend([(centre, 1.0), (arc(k), 0.0), (arc(k + 1), 0.0)]);
            out.extend([(corner, 0.0), (arc(k), 0.0), (arc(k + 1), 0.0)]);
        }
    }
    out.into_iter().map(|(p, t)| [p.x / size.x, p.y / size.y, t]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(1920.0, 1080.0);

    /// The fade value at `p` (pixels), from the triangle that contains it.
    fn fade_at(mesh: &[FadeVertex], p: Vec2) -> Option<f32> {
        let p = p / SIZE;
        mesh.chunks(3).find_map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|v| Vec2::new(v[0], v[1]));
            let area = (b - a).perp_dot(c - a);
            if area.abs() < 1e-9 {
                return None;
            }
            let wa = (b - p).perp_dot(c - p) / area;
            let wb = (c - p).perp_dot(a - p) / area;
            let wc = 1.0 - wa - wb;
            (wa >= -1e-5 && wb >= -1e-5 && wc >= -1e-5).then(|| wa * t[0][2] + wb * t[1][2] + wc * t[2][2])
        })
    }

    #[test]
    fn the_frame_is_dark_at_the_border_clear_inside_and_round_in_the_corners() {
        let mesh = frame_mesh(SIZE, 60.0);
        assert!(!mesh.is_empty() && mesh.len().is_multiple_of(3));
        let at = |x: f32, y: f32| fade_at(&mesh, Vec2::new(x, y));
        assert!(at(0.5, 540.0).unwrap() < 0.01, "dark at the border");
        assert!((at(30.0, 540.0).unwrap() - 0.5).abs() < 1e-3, "half way at 30 px");
        assert!((at(960.0, 1080.0 - 30.0).unwrap() - 0.5).abs() < 1e-3, "the bottom too");
        assert!(at(960.0, 540.0).is_none(), "nothing drawn inside");
        assert!(at(2.0, 2.0).unwrap() < 0.01, "the very corner is covered, dark");
        // 20 px in from both sides of a corner: 40 * sqrt 2 = 56.6 px from the inner corner.
        let t = at(1920.0 - 20.0, 1080.0 - 20.0).unwrap();
        assert!((t - (1.0 - 40.0 * 2f32.sqrt() / 60.0)).abs() < 0.03, "round: {t}");
        assert!(frame_mesh(SIZE, 0.0).is_empty());
        assert!(frame_mesh(SIZE, 900.0).iter().all(|v| v[0].is_finite()), "capped to the image");
    }
}
