//! Cue crossfades. While a surface fades between two looks that cannot be interpolated (another
//! source kind, pattern, picture or scene), the host hands the incoming look over as a
//! [`Crossfade`] ([`crate::Engine::crossfades`]). The compositor then renders the incoming look's
//! content into a second, per-surface set of GPU resources (only for surfaces in a crossfade, so
//! the extra cost is bounded) and draws the surface once with `shaders/crossfade.wgsl`, which
//! mixes the two. When the fade ends the second set takes over from the first, so an animated
//! pattern keeps its clock and never jumps.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use lumencast_core::{Layer, Project, Surface};

use crate::gpu::{self, DepthMode, PipelineDesc, COLOR_FORMAT};

/// The incoming look of a surface in a crossfade: the surface as it will look, and how far the
/// fade is (0 = only the outgoing look, 1 = only this one).
#[derive(Clone, Debug, PartialEq)]
pub struct Crossfade {
    pub surface: Surface,
    pub mix: f32,
}

/// Crossfades for the next frames, by surface id.
pub type Crossfades = HashMap<u32, Crossfade>;

/// Turns the cue player's layers into crossfades: each surface of `project` with its incoming look.
pub fn crossfades(project: &Project, layers: &[Layer]) -> Crossfades {
    layers
        .iter()
        .filter_map(|l| {
            let mut surface = project.surface(l.surface)?.clone();
            l.incoming.apply(&mut surface);
            Some((l.surface, Crossfade { surface, mix: l.mix.clamp(0.0, 1.0) }))
        })
        .collect()
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct CrossfadeUniform {
    pub inv_h: [[f32; 4]; 4],
    /// opacity, brightness, mirror, unused, of the outgoing (`a`) and incoming (`b`) look.
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub mix: [f32; 4],
    /// The surface's soft edges (`shaders/soft_edge.wgsl`).
    pub soft: crate::soft_edge::SoftUniform,
}

/// The crossfade pipeline: uniform, two textures and a sampler.
pub(crate) struct CrossfadePass {
    pub pipeline: wgpu::RenderPipeline,
    pub layout: wgpu::BindGroupLayout,
}

impl CrossfadePass {
    pub fn new(device: &wgpu::Device, vertex_layout: wgpu::VertexBufferLayout<'_>, samples: u32) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let entries = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            texture(1),
            texture(2),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ];
        let layout = device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("crossfade"), entries: &entries });
        let module = crate::soft_edge::shader_module(device, "crossfade", include_str!("shaders/crossfade.wgsl"));
        let pipeline = gpu::pipeline(
            device,
            PipelineDesc {
                label: "crossfade",
                module: &module,
                entries: ["vs_main", "fs_main"],
                layout: &layout,
                buffers: &[Some(vertex_layout)],
                topology: wgpu::PrimitiveTopology::TriangleList,
                depth: DepthMode::None,
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                samples,
                constants: &[],
            },
        );
        Self { pipeline, layout }
    }

    /// A bind group sampling `a` (the outgoing look) and `b` (the incoming one).
    pub fn bind(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        a: &wgpu::TextureView,
        b: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crossfade"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(b) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    }
}
