//! Small wgpu helpers shared by the generator, compositor, blit and playground passes.

use std::sync::atomic::{AtomicU64, Ordering};

use bytemuck::Pod;

/// sRGB storage: shaders write linear colour and sampling returns linear colour.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const MAX_TEXTURE_SIZE: u32 = 8192;

/// Offscreen colour (+ optional depth) target. `generation` is unique to each texture ever
/// created (it changes whenever the textures are recreated), so UI layers that cache a texture
/// handle know to re-register it.
pub struct RenderTarget {
    pub size: [u32; 2],
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub generation: u64,
    depth: Option<wgpu::TextureView>,
}

impl RenderTarget {
    pub fn new(device: &wgpu::Device, size: [u32; 2], with_depth: bool) -> Self {
        let size = clamp_size(size);
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        let texture = create_texture(device, size, COLOR_FORMAT, usage);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let depth = with_depth.then(|| {
            create_texture(device, size, DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT)
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
        let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        Self { size, texture, view, generation, depth }
    }

    /// Recreates the textures when the size changes. Returns true if they were recreated.
    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) -> bool {
        let size = clamp_size(size);
        if size == self.size {
            return false;
        }
        *self = Self::new(device, size, self.depth.is_some());
        true
    }

    pub fn depth(&self) -> Option<&wgpu::TextureView> {
        self.depth.as_ref()
    }

    pub fn aspect(&self) -> f32 {
        self.size[0] as f32 / self.size[1] as f32
    }
}

fn clamp_size(size: [u32; 2]) -> [u32; 2] {
    [size[0].clamp(1, MAX_TEXTURE_SIZE), size[1].clamp(1, MAX_TEXTURE_SIZE)]
}

fn create_texture(
    device: &wgpu::Device,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("render target"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub fn uniform_buffer<T: Pod>(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniforms"),
        size: std::mem::size_of::<T>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// binding 0 = uniform buffer; optionally binding 1 = texture, binding 2 = sampler.
pub fn bind_layout(device: &wgpu::Device, with_texture: bool) -> wgpu::BindGroupLayout {
    let mut entries = vec![wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }];
    if with_texture {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        });
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
}

pub fn linear_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

pub fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    texture: Option<(&wgpu::TextureView, &wgpu::Sampler)>,
) -> wgpu::BindGroup {
    let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }];
    if let Some((view, sampler)) = texture {
        entries.push(wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) });
        entries.push(wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) });
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthMode {
    None,
    /// Depth test `Less` and write depth (opaque geometry).
    Write,
    /// Depth test `LessEqual` without writing (extra light passes over the same geometry).
    TestEqual,
}

pub struct PipelineDesc<'a> {
    pub label: &'a str,
    pub module: &'a wgpu::ShaderModule,
    pub entries: [&'a str; 2],
    pub layout: &'a wgpu::BindGroupLayout,
    pub buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub topology: wgpu::PrimitiveTopology,
    pub depth: DepthMode,
    pub format: wgpu::TextureFormat,
    pub blend: Option<wgpu::BlendState>,
    /// MSAA sample count of the colour target (1 = no multisampling).
    pub samples: u32,
    /// Values for the shader's pipeline-overridable constants (`override` in WGSL).
    pub constants: &'a [(&'a str, f64)],
}

pub fn pipeline(device: &wgpu::Device, d: PipelineDesc) -> wgpu::RenderPipeline {
    let options = || wgpu::PipelineCompilationOptions { constants: d.constants, ..Default::default() };
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(d.label),
        bind_group_layouts: &[Some(d.layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(d.label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: d.module,
            entry_point: Some(d.entries[0]),
            compilation_options: options(),
            buffers: d.buffers,
        },
        primitive: wgpu::PrimitiveState { topology: d.topology, ..Default::default() },
        depth_stencil: match d.depth {
            DepthMode::None => None,
            mode => Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(mode == DepthMode::Write),
                depth_compare: Some(if mode == DepthMode::Write {
                    wgpu::CompareFunction::Less
                } else {
                    wgpu::CompareFunction::LessEqual
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
        },
        multisample: wgpu::MultisampleState { count: d.samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: d.module,
            entry_point: Some(d.entries[1]),
            compilation_options: options(),
            targets: &[Some(wgpu::ColorTargetState {
                format: d.format,
                blend: d.blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A multisampled colour texture to render into before resolving into a `size` target.
pub fn msaa_view(device: &wgpu::Device, size: [u32; 2], samples: u32) -> wgpu::TextureView {
    let size = clamp_size(size);
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("msaa colour"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Begins a pass that clears the multisampled `msaa` view to `clear` and resolves it into
/// `resolve` at the end (the multisampled samples themselves are not kept).
pub fn begin_resolve_pass<'e>(
    enc: &'e mut wgpu::CommandEncoder,
    msaa: &wgpu::TextureView,
    resolve: &wgpu::TextureView,
    clear: wgpu::Color,
) -> wgpu::RenderPass<'e> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("msaa"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: msaa,
            depth_slice: None,
            resolve_target: Some(resolve),
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Discard },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Begins a pass on `color`; clears to `clear` (or keeps existing contents when `None`).
pub fn begin_pass<'e>(
    enc: &'e mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    depth: Option<&wgpu::TextureView>,
    clear: Option<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    let load = clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear);
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
