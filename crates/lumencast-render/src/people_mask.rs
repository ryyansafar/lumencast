//! "Don't light people": the last pass over a projector's output before the guides. The host
//! hands over a person mask in camera space ([`PeopleMaskInput`], already grown, held and
//! feathered by `lumencast_core::people_mask_fx`) and the camera ← projector homography; the
//! pass warps the mask onto the projector image and multiplies the output by
//! `1 - mask * strength`, so people get black (or a dim level) and the rest is untouched.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use lumencast_core::people::Mask;

use crate::gpu::{self, DepthMode, PipelineDesc, RenderTarget, COLOR_FORMAT};

/// One projector's mask for the next frames.
#[derive(Clone, Debug)]
pub struct PeopleMaskInput {
    /// The mask in camera picture space (0..1 alpha, top row first).
    pub mask: Mask,
    /// Projector image (0..1) → camera picture (0..1): `Homography::to_gpu`.
    pub cam_from_proj: [[f32; 4]; 4],
    /// How much light is taken away under the mask, 0..1 (fades for safety).
    pub strength: f32,
}

/// People masks by projector id, set by the host each frame (empty: none).
pub type PeopleMasks = HashMap<u32, PeopleMaskInput>;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaskUniform {
    cam_from_proj: [[f32; 4]; 4],
    params: [f32; 4],
}

struct ProjectorMask {
    texture: wgpu::Texture,
    size: [u32; 2],
    counter: u64,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

pub struct PeopleMaskPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    projectors: HashMap<u32, ProjectorMask>,
}

/// Output = output × source colour: the pass only ever darkens.
const MULTIPLY: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::Src,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

fn mask_texture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("people mask"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl PeopleMaskPass {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/people_mask.wgsl"));
        let layout = gpu::bind_layout(device, true);
        let pipeline = gpu::pipeline(
            device,
            PipelineDesc {
                label: "people mask",
                module: &module,
                entries: ["vs_main", "fs_main"],
                layout: &layout,
                buffers: &[],
                topology: wgpu::PrimitiveTopology::TriangleList,
                depth: DepthMode::None,
                format: COLOR_FORMAT,
                blend: Some(MULTIPLY),
                samples: 1,
                constants: &[],
            },
        );
        Self { pipeline, layout, sampler: gpu::linear_sampler(device), projectors: HashMap::new() }
    }

    /// Drops the resources of projectors without a mask now.
    pub fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        self.projectors.retain(|id, _| keep(*id));
    }

    /// Darkens `output` under `input`'s mask. Does nothing for an empty or faded-out mask.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        projector: u32,
        output: &RenderTarget,
        input: &PeopleMaskInput,
    ) {
        let m = &input.mask;
        let len = (m.width as usize) * (m.height as usize);
        if input.strength <= 1e-3 || m.width == 0 || m.height == 0 || m.alpha.len() < len {
            return;
        }
        let size = [m.width, m.height];
        if self.projectors.get(&projector).is_none_or(|p| p.size != size) {
            let texture = mask_texture(device, size);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let uniform = gpu::uniform_buffer::<MaskUniform>(device);
            let bind = gpu::bind_group(device, &self.layout, &uniform, Some((&view, &self.sampler)));
            self.projectors.insert(projector, ProjectorMask { texture, size, counter: u64::MAX, uniform, bind });
        }
        let pm = self.projectors.get_mut(&projector).expect("inserted above");
        if pm.counter != m.counter {
            queue.write_texture(
                pm.texture.as_image_copy(),
                &m.alpha[..len],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(m.width), rows_per_image: Some(m.height) },
                wgpu::Extent3d { width: m.width, height: m.height, depth_or_array_layers: 1 },
            );
            pm.counter = m.counter;
        }
        let u =
            MaskUniform { cam_from_proj: input.cam_from_proj, params: [input.strength.clamp(0.0, 1.0), 0.0, 0.0, 0.0] };
        queue.write_buffer(&pm.uniform, 0, bytemuck::bytes_of(&u));
        let mut pass = gpu::begin_pass(enc, &output.view, None, None);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &pm.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}
