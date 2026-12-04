//! The GPU pass of the projector guides: keeps a clean copy of each projector's output (for the
//! editor's canvas) and draws that projector's [`GuideSet`] over it, one instance per primitive.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

use crate::gpu::{self, DepthMode, PipelineDesc, RenderTarget, COLOR_FORMAT};
use crate::guides::{primitives, GuideSet, Prim};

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
