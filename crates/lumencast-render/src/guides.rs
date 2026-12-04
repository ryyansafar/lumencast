//! Editing guides drawn over a projector's output (outlines, point rings, labels and a
//! full-raster crosshair), so a shape can be lined up with the real wall while looking at it.
//!
//! The host describes the guides as plain data ([`GuideSet`], one per projector) in the same
//! 0..1 output coordinates as surface points; the renderer knows nothing about the editor.
//! [`to_pixels`] is the one mapping from those coordinates to output pixels, the same linear
//! map the editor's canvas uses to place its handles on screen.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use crate::gpu::{self, DepthMode, PipelineDesc, RenderTarget, COLOR_FORMAT};

/// sRGB colour with straight alpha, e.g. `[255, 255, 255, 255]` for opaque white.
pub type Rgba = [u8; 4];

/// White crosshair lines and their dark halo.
pub const CROSSHAIR: Rgba = [255, 255, 255, 255];
pub const HALO: Rgba = [0, 0, 0, 200];
/// Label glyph cell size in output pixels (glyphs are 3 x 5 cells).
pub const LABEL_CELL: f32 = 2.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Guide {
    /// Straight lines through `points`; `closed` also joins the last point to the first.
    /// `width` is in output pixels; `halo` puts a 1 px dark edge on both sides.
    Path { points: Vec<Vec2>, closed: bool, width: f32, color: Rgba, halo: bool },
    /// A ring around `at`; `radius` and `width` in output pixels.
    Ring { at: Vec2, radius: f32, width: f32, color: Rgba, halo: bool },
    /// One full-width and one full-height 1 px white line through the output pixel that
    /// contains `at`, over a 1 px dark halo.
    Crosshair { at: Vec2 },
    /// Short text (digits and the letters B, L, R, T) on a dark backing; its top-left corner is
    /// `offset` output pixels from `at`, kept inside the output.
    Label { at: Vec2, offset: Vec2, text: String, color: Rgba },
}

/// Everything drawn over one projector's output.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideSet {
    pub guides: Vec<Guide>,
}

impl GuideSet {
    pub fn is_empty(&self) -> bool {
        self.guides.is_empty()
    }
}

/// Guides per projector id.
pub type Guides = HashMap<u32, GuideSet>;

/// Output pixel position of a 0..1 output point (y down), as a continuous coordinate.
pub fn to_pixels(p: Vec2, size: [u32; 2]) -> Vec2 {
    p * Vec2::new(size[0] as f32, size[1] as f32)
}

/// The output pixel (column, row) that contains a 0..1 output point, clamped to the output.
/// The crosshair lines run through this pixel.
pub fn pixel_of(p: Vec2, size: [u32; 2]) -> [u32; 2] {
    let px = to_pixels(p, size).floor();
    let clamp = |v: f32, n: u32| if v.is_finite() { v.clamp(0.0, n.saturating_sub(1) as f32) as u32 } else { 0 };
    [clamp(px.x, size[0]), clamp(px.y, size[1])]
}

/// Moving a point by whole output pixels: the 0..1 offset of `dx`, `dy` pixels.
pub fn pixels_to_norm(dx: f32, dy: f32, size: [u32; 2]) -> Vec2 {
    Vec2::new(dx / size[0].max(1) as f32, dy / size[1].max(1) as f32)
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
struct Prim {
    a: [f32; 2],
    b: [f32; 2],
    size: [f32; 2],
    kind: [f32; 2],
    color: [f32; 4],
}

const SEGMENT: f32 = 0.0;
const RING: f32 = 1.0;
const BOX: f32 = 2.0;

fn linear(c: Rgba) -> [f32; 4] {
    let ch = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    [ch(c[0]), ch(c[1]), ch(c[2]), f32::from(c[3]) / 255.0]
}

fn segment(a: Vec2, b: Vec2, width: f32, color: Rgba) -> Prim {
    Prim { a: a.into(), b: b.into(), size: [width * 0.5, 0.0], kind: [SEGMENT, 0.0], color: linear(color) }
}

fn ring(at: Vec2, radius: f32, width: f32, color: Rgba) -> Prim {
    Prim { a: at.into(), b: at.into(), size: [width * 0.5, radius], kind: [RING, 0.0], color: linear(color) }
}

fn rect(lo: Vec2, hi: Vec2, color: Rgba) -> Prim {
    Prim { a: lo.into(), b: hi.into(), size: [0.0, 0.0], kind: [BOX, 0.0], color: linear(color) }
}

/// 3 x 5 glyphs, one row per byte, bit 2 = left cell.
fn glyph(c: char) -> Option<[u8; 5]> {
    Some(match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 1, 1],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'B' => [6, 5, 6, 5, 6],
        'L' => [4, 4, 4, 4, 7],
        'R' => [6, 5, 6, 5, 5],
        'T' => [7, 2, 2, 2, 2],
        _ => return None,
    })
}

/// Size in output pixels of a label's text (without the backing).
pub fn label_size(text: &str) -> Vec2 {
    let n = text.chars().count() as f32;
    Vec2::new((n * 4.0 - 1.0).max(0.0) * LABEL_CELL, 5.0 * LABEL_CELL)
}

fn label(out: &mut Vec<Prim>, origin: Vec2, text: &str, color: Rgba, size: [u32; 2]) {
    let pad = LABEL_CELL;
    let text_size = label_size(text);
    let max = Vec2::new(size[0] as f32, size[1] as f32) - text_size - Vec2::splat(pad);
    let origin = origin.clamp(Vec2::splat(pad), max.max(Vec2::splat(pad))).round();
    out.push(rect(origin - Vec2::splat(pad), origin + text_size + Vec2::splat(pad), HALO));
    for (i, c) in text.chars().enumerate() {
        let Some(rows) = glyph(c) else { continue };
        let x0 = origin.x + i as f32 * 4.0 * LABEL_CELL;
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) != 0 {
                    let lo = Vec2::new(x0 + col as f32 * LABEL_CELL, origin.y + row as f32 * LABEL_CELL);
                    out.push(rect(lo, lo + Vec2::splat(LABEL_CELL), color));
                }
            }
        }
    }
}

/// The primitives for one projector, in drawing order.
fn primitives(set: &GuideSet, size: [u32; 2]) -> Vec<Prim> {
    let mut out = Vec::new();
    let (w, h) = (size[0] as f32, size[1] as f32);
    for g in &set.guides {
        match g {
            Guide::Path { points, closed, width, color, halo } => {
                let px: Vec<Vec2> = points.iter().map(|p| to_pixels(*p, size)).collect();
                let edges = if *closed { px.len() } else { px.len().saturating_sub(1) };
                let pairs = (0..edges).map(|i| (px[i], px[(i + 1) % px.len()]));
                if *halo {
                    out.extend(pairs.clone().map(|(a, b)| segment(a, b, width + 2.0, HALO)));
                }
                out.extend(pairs.map(|(a, b)| segment(a, b, *width, *color)));
            }
            Guide::Ring { at, radius, width, color, halo } => {
                let c = to_pixels(*at, size);
                if *halo {
                    out.push(ring(c, *radius, width + 2.0, HALO));
                }
                out.push(ring(c, *radius, *width, *color));
            }
            Guide::Crosshair { at } => {
                let [x, y] = pixel_of(*at, size).map(|v| v as f32);
                out.push(rect(Vec2::new(0.0, y - 1.0), Vec2::new(w, y + 2.0), HALO));
                out.push(rect(Vec2::new(x - 1.0, 0.0), Vec2::new(x + 2.0, h), HALO));
                out.push(rect(Vec2::new(0.0, y), Vec2::new(w, y + 1.0), CROSSHAIR));
                out.push(rect(Vec2::new(x, 0.0), Vec2::new(x + 1.0, h), CROSSHAIR));
            }
            Guide::Label { at, offset, text, color } => {
                label(&mut out, to_pixels(*at, size) + *offset, text, *color, size)
            }
        }
    }
    out
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GuidesUniform {
    size: [f32; 2],
    _pad: [f32; 2],
}

/// GPU resources of one projector's guides.
struct ProjectorGuides {
    /// The output as it was before the guides were drawn (for the editor's canvas).
    clean: RenderTarget,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    /// Guides were drawn into the output this frame.
    drawn: bool,
}

pub struct GuidePass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    projectors: HashMap<u32, ProjectorGuides>,
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("guide primitives"),
        size: (capacity * std::mem::size_of::<Prim>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl GuidePass {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/guides.wgsl"));
        let layout = gpu::bind_layout(device, false);
        let f2 = |location, offset| wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset,
            shader_location: location,
        };
        let attributes = [
            f2(0, 0),
            f2(1, 8),
            f2(2, 16),
            f2(3, 24),
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 4 },
        ];
        let instance_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Prim>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attributes,
        };
        let pipeline = gpu::pipeline(
            device,
            PipelineDesc {
                label: "guides",
                module: &module,
                entries: ["vs_main", "fs_main"],
                layout: &layout,
                buffers: &[Some(instance_layout)],
                topology: wgpu::PrimitiveTopology::TriangleList,
                depth: DepthMode::None,
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                samples: 1,
                constants: &[],
            },
        );
        Self { pipeline, layout, projectors: HashMap::new() }
    }

    /// Call at the start of every frame: forgets last frame's guides and drops the resources of
    /// projectors that have none now.
    pub fn begin(&mut self, has_guides: impl Fn(u32) -> bool) {
        self.projectors.retain(|id, _| has_guides(*id));
        self.projectors.values_mut().for_each(|p| p.drawn = false);
    }

    /// The output of `projector` without this frame's guides, if guides were drawn into it.
    pub fn clean(&self, projector: u32) -> Option<&RenderTarget> {
        self.projectors.get(&projector).filter(|p| p.drawn).map(|p| &p.clean)
    }

    /// Keeps a copy of `output` (see [`Self::clean`]) and draws `set` into it.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        projector: u32,
        output: &RenderTarget,
        set: &GuideSet,
    ) {
        let prims = primitives(set, output.size);
        if prims.is_empty() {
            return;
        }
        let g = self.projectors.entry(projector).or_insert_with(|| {
            let uniform = gpu::uniform_buffer::<GuidesUniform>(device);
            let bind = gpu::bind_group(device, &self.layout, &uniform, None);
            ProjectorGuides {
                clean: RenderTarget::new(device, output.size, false),
                uniform,
                bind,
                instances: instance_buffer(device, 256),
                capacity: 256,
                drawn: false,
            }
        });
        g.clean.resize(device, output.size);
        if prims.len() > g.capacity {
            g.capacity = prims.len().next_power_of_two();
            g.instances = instance_buffer(device, g.capacity);
        }
        let size = [output.size[0] as f32, output.size[1] as f32];
        queue.write_buffer(&g.uniform, 0, bytemuck::bytes_of(&GuidesUniform { size, _pad: [0.0; 2] }));
        queue.write_buffer(&g.instances, 0, bytemuck::cast_slice(&prims));
        let extent = wgpu::Extent3d { width: output.size[0], height: output.size[1], depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(output.texture.as_image_copy(), g.clean.texture.as_image_copy(), extent);
        let mut pass = gpu::begin_pass(enc, &output.view, None, None);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &g.bind, &[]);
        pass.set_vertex_buffer(0, g.instances.slice(..));
        pass.draw(0..6, 0..prims.len() as u32);
        g.drawn = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_map_to_the_pixel_that_contains_them() {
        let size = [1920, 1080];
        assert_eq!(to_pixels(Vec2::new(0.5, 0.25), size), Vec2::new(960.0, 270.0));
        assert_eq!(pixel_of(Vec2::new(0.1, 0.1), size), [192, 108]);
        assert_eq!(pixel_of(Vec2::new(1.0, 1.0), size), [1919, 1079], "the far edge stays on the raster");
        assert_eq!(pixel_of(Vec2::new(-0.2, 1.4), size), [0, 1079]);
        let step = pixels_to_norm(1.0, 10.0, size);
        assert!((to_pixels(Vec2::new(0.1, 0.1) + step, size) - Vec2::new(193.0, 118.0)).length() < 1e-3);
    }

    #[test]
    fn primitives_follow_the_guides() {
        let size = [100, 50];
        let set = GuideSet {
            guides: vec![
                Guide::Path {
                    points: vec![Vec2::ZERO, Vec2::X, Vec2::ONE],
                    closed: true,
                    width: 2.0,
                    color: CROSSHAIR,
                    halo: true,
                },
                Guide::Crosshair { at: Vec2::new(0.5, 0.5) },
            ],
        };
        let p = primitives(&set, size);
        assert_eq!(p.len(), 3 + 3 + 4, "halo and line for each of 3 edges, 4 crosshair boxes");
        assert_eq!(p[3].size[0], 1.0, "a 2 px line is 1 px either side of its centre");
        assert_eq!(p[6].a, [0.0, 24.0], "the horizontal halo starts one row above pixel row 25");
        assert_eq!((p[8].a, p[8].b), ([0.0, 25.0], [100.0, 26.0]), "the white line covers exactly row 25");
    }

    #[test]
    fn labels_stay_on_the_raster_and_skip_unknown_characters() {
        let mut out = Vec::new();
        label(&mut out, Vec2::new(-50.0, 1000.0), "1?", CROSSHAIR, [100, 50]);
        let backing = out[0];
        assert!(backing.a[0] >= 0.0 && backing.b[1] <= 50.0, "{backing:?}");
        assert_eq!(out.len(), 1 + 8, "the backing and the 8 cells of '1'");
        assert_eq!(label_size("TL"), Vec2::new(14.0, 10.0));
    }
}
