//! Draws a texture into a window surface of any format, letterboxed.

use bytemuck::{Pod, Zeroable};

use crate::gpu::{self, DepthMode, PipelineDesc};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlitUniform {
    scale: [f32; 4],
}

pub struct Blitter {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    bind: Option<(u64, wgpu::BindGroup)>,
}

impl Blitter {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/blit.wgsl"));
        let layout = gpu::bind_layout(device, true);
        let pipeline = gpu::pipeline(
            device,
            PipelineDesc {
                label: "blit",
                module: &module,
                entries: ["vs_main", "fs_main"],
                layout: &layout,
                buffers: &[],
                topology: wgpu::PrimitiveTopology::TriangleList,
                depth: DepthMode::None,
                format: target_format,
                blend: None,
                samples: 1,
                constants: &[],
            },
        );
        Self {
            pipeline,
            layout,
            uniform: gpu::uniform_buffer::<BlitUniform>(device),
            sampler: gpu::linear_sampler(device),
            bind: None,
        }
    }

    /// `src_generation` must change whenever `src` is recreated so the bind group is rebuilt.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        src: &wgpu::TextureView,
        src_generation: u64,
        src_aspect: f32,
        dst: &wgpu::TextureView,
        dst_size: [u32; 2],
    ) {
        if self.bind.as_ref().map(|(g, _)| *g) != Some(src_generation) {
            let bg = gpu::bind_group(device, &self.layout, &self.uniform, Some((src, &self.sampler)));
            self.bind = Some((src_generation, bg));
        }
        let dst_aspect = dst_size[0] as f32 / dst_size[1].max(1) as f32;
        let scale =
            if dst_aspect > src_aspect { [src_aspect / dst_aspect, 1.0] } else { [1.0, dst_aspect / src_aspect] };
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&BlitUniform { scale: [scale[0], scale[1], 0.0, 0.0] }),
        );
        let mut pass = gpu::begin_pass(enc, dst, None, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind.as_ref().expect("set above").1, &[]);
        pass.draw(0..3, 0..1);
    }
}
