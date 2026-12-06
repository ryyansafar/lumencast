//! "Shadow outline": draws around the shadows people cast on a projector's wall. The host hands
//! over the people mask's distance field (camera space, from `people_mask_fx`), the homographies
//! both ways, the settings and the moving parts (sparks, past outlines for Echo, from
//! `shadow_outline_fx`). Drawn over a projector's output after the people mask and before the
//! guides, with an adding blend: it only ever adds light, and only outside the Grow margin.
//!
//! "From picture" colours read a copy of the output taken right after compositing (before the
//! people mask darkens it).

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use lumencast_core::people::Mask;
use lumencast_core::shadow_outline::{OutlineColor, OutlineStyle, ShadowOutline};
use lumencast_core::shadow_outline_fx::{Echo, Spark, ECHO_LAYERS, MAX_SPARKS};

use crate::gpu::{self, DepthMode, PipelineDesc, RenderTarget, COLOR_FORMAT};

/// One projector's outline for the next frames.
#[derive(Clone, Debug)]
pub struct ShadowOutlineInput {
    pub settings: ShadowOutline,
    /// Cells from the held body, 0..255 for 0..`range_cells` (`MaskFrame::field`).
    pub field: Mask,
    pub range_cells: f32,
    /// Projector image (0..1) → camera picture (0..1): `Homography::to_gpu`.
    pub cam_from_proj: [[f32; 4]; 4],
    /// Camera picture → projector image.
    pub proj_from_cam: [[f32; 4]; 4],
    /// 0..1: fades with the people mask's safety envelope.
    pub envelope: f32,
    /// Where the outline starts, in cells from the body (the mask's Grow margin).
    pub edge_cells: f32,
    /// Field cells per projector pixel at 1080 lines.
    pub cells_per_px: f32,
    pub sparks: Vec<Spark>,
    /// Newest first.
    pub echoes: Vec<Echo>,
}

impl ShadowOutlineInput {
    fn strength(&self) -> f32 {
        (self.settings.strength * self.envelope).clamp(0.0, 1.0)
    }

    fn wants_content(&self) -> bool {
        self.settings.color == OutlineColor::Content
    }
}

/// Outlines by projector id, set by the host each frame (empty: none).
pub type ShadowOutlines = HashMap<u32, ShadowOutlineInput>;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OutlineUniform {
    cam_from_proj: [[f32; 4]; 4],
    proj_from_cam: [[f32; 4]; 4],
    a: [f32; 4],
    b: [f32; 4],
    rgb: [f32; 4],
    size: [f32; 4],
    ages: [f32; 8],
}

/// One spark on the GPU: camera u, v, alpha, size; hue and padding.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SparkVertex {
    a: [f32; 4],
    b: [f32; 4],
}

const FIELD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

struct ProjectorOutline {
    grid: [u32; 2],
    field: wgpu::Texture,
    field_counter: u64,
    echoes: wgpu::Texture,
    /// The field counter each echo layer holds.
    echo_counters: [u64; ECHO_LAYERS],
    content: Option<RenderTarget>,
    uniform: wgpu::Buffer,
    sparks: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// The content texture the bind group was made with (its generation; 0: the placeholder).
    bound_content: u64,
}

pub struct ShadowOutlinePass {
    outline: wgpu::RenderPipeline,
    spark: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    placeholder: wgpu::TextureView,
    projectors: HashMap<u32, ProjectorOutline>,
}

/// Output = output + source: the outline only adds light.
const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

fn field_texture(device: &wgpu::Device, size: [u32; 2], layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadow outline field"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FIELD_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex = |binding, dim| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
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
        tex(1, wgpu::TextureViewDimension::D2),
        wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        tex(3, wgpu::TextureViewDimension::D2Array),
        tex(4, wgpu::TextureViewDimension::D2),
    ];
    device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("shadow outline"), entries: &entries })
}

fn placeholder(device: &wgpu::Device) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow outline placeholder"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn clamp_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("shadow outline"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

impl ShadowOutlinePass {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/shadow_outline.wgsl"));
        let layout = bind_layout(device);
        let desc = |label, entries, buffers| PipelineDesc {
            label,
            module: &module,
            entries,
            layout: &layout,
            buffers,
            topology: wgpu::PrimitiveTopology::TriangleList,
            depth: DepthMode::None,
            format: COLOR_FORMAT,
            blend: Some(ADD),
            samples: 1,
            constants: &[],
        };
        let attributes = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 16, shader_location: 1 },
        ];
        let sparks = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SparkVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attributes,
        };
        let outline = gpu::pipeline(device, desc("shadow outline", ["vs_main", "fs_outline"], &[]));
        let spark = gpu::pipeline(device, desc("shadow outline sparks", ["vs_spark", "fs_spark"], &[Some(sparks)]));
        Self {
            outline,
            spark,
            layout,
            sampler: clamp_sampler(device),
            placeholder: placeholder(device),
            projectors: HashMap::new(),
        }
    }

    /// Drops the resources of projectors without an outline now.
    pub fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        self.projectors.retain(|id, _| keep(*id));
    }

    /// Before the people mask: keeps a copy of the composited `output` when the outline takes
    /// its colour from the picture.
    pub fn capture(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        projector: u32,
        output: &RenderTarget,
        input: &ShadowOutlineInput,
    ) {
        let Some(po) = self.projectors.get_mut(&projector).filter(|_| input.wants_content()) else { return };
        let target = po.content.get_or_insert_with(|| RenderTarget::new(device, output.size, false));
        target.resize(device, output.size);
        let extent = wgpu::Extent3d { width: output.size[0], height: output.size[1], depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(output.texture.as_image_copy(), target.texture.as_image_copy(), extent);
    }

    /// Makes sure `projector` has textures for `input`'s grid; false when the input is unusable.
    pub fn prepare(&mut self, device: &wgpu::Device, projector: u32, input: &ShadowOutlineInput) -> bool {
        let f = &input.field;
        let len = (f.width as usize) * (f.height as usize);
        if input.strength() <= 1e-3 || f.width == 0 || f.height == 0 || f.alpha.len() < len {
            return false;
        }
        let grid = [f.width, f.height];
        if self.projectors.get(&projector).is_none_or(|p| p.grid != grid) {
            let po = self.new_projector(device, grid);
            self.projectors.insert(projector, po);
        }
        if !input.wants_content() {
            if let Some(po) = self.projectors.get_mut(&projector) {
                po.content = None;
            }
        }
        true
    }

    fn new_projector(&self, device: &wgpu::Device, grid: [u32; 2]) -> ProjectorOutline {
        let uniform = gpu::uniform_buffer::<OutlineUniform>(device);
        let field = field_texture(device, grid, 1);
        let echoes = field_texture(device, grid, ECHO_LAYERS as u32);
        let sparks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow outline sparks"),
            size: (MAX_SPARKS * std::mem::size_of::<SparkVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = self.bind_group(device, &uniform, &field, &echoes, &self.placeholder);
        ProjectorOutline {
            grid,
            field,
            field_counter: u64::MAX,
            echoes,
            echo_counters: [u64::MAX; ECHO_LAYERS],
            content: None,
            uniform,
            sparks,
            bind,
            bound_content: 0,
        }
    }

    fn bind_group(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        field: &wgpu::Texture,
        echoes: &wgpu::Texture,
        content: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let field = field.create_view(&wgpu::TextureViewDescriptor::default());
        let echoes = echoes.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let entries = [
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&field) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&echoes) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(content) },
        ];
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow outline"),
            layout: &self.layout,
            entries: &entries,
        })
    }

    /// Draws `input`'s outline into `output` (call [`Self::prepare`] first).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        projector: u32,
        output: &RenderTarget,
        input: &ShadowOutlineInput,
        time: f32,
    ) {
        let content = self.projectors.get(&projector).map(|p| p.content.as_ref().map_or(0, |c| c.generation));
        let Some(content) = content else { return };
        if self.projectors[&projector].bound_content != content {
            let po = &self.projectors[&projector];
            let view = po.content.as_ref().map_or(&self.placeholder, |c| &c.view);
            let bind = self.bind_group(device, &po.uniform, &po.field, &po.echoes, view);
            let po = self.projectors.get_mut(&projector).expect("checked above");
            po.bind = bind;
            po.bound_content = content;
        }
        let po = self.projectors.get_mut(&projector).expect("checked above");
        upload_field(queue, po, &input.field);
        let ages = upload_echoes(queue, po, &input.echoes);
        let u = uniform(input, output.size, time, ages);
        queue.write_buffer(&po.uniform, 0, bytemuck::bytes_of(&u));
        let sparks: Vec<SparkVertex> = if input.settings.style == OutlineStyle::Sparks {
            input.sparks.iter().take(MAX_SPARKS).map(spark_vertex).collect()
        } else {
            Vec::new()
        };
        if !sparks.is_empty() {
            queue.write_buffer(&po.sparks, 0, bytemuck::cast_slice(&sparks));
        }
        let mut pass = gpu::begin_pass(enc, &output.view, None, None);
        pass.set_bind_group(0, &po.bind, &[]);
        pass.set_pipeline(&self.outline);
        pass.draw(0..3, 0..1);
        if !sparks.is_empty() {
            pass.set_pipeline(&self.spark);
            pass.set_vertex_buffer(0, po.sparks.slice(..));
            pass.draw(0..6, 0..sparks.len() as u32);
        }
    }
}

fn spark_vertex(s: &Spark) -> SparkVertex {
    SparkVertex { a: [s.uv.x, s.uv.y, s.alpha, s.size], b: [s.hue, 0.0, 0.0, 0.0] }
}

fn uniform(input: &ShadowOutlineInput, size: [u32; 2], time: f32, ages: [f32; 8]) -> OutlineUniform {
    let s = &input.settings;
    let fill = if s.fill { 1.0 } else { 0.0 };
    OutlineUniform {
        cam_from_proj: input.cam_from_proj,
        proj_from_cam: input.proj_from_cam,
        a: [time, s.style.index() as f32, s.color.index() as f32, input.strength()],
        b: [input.edge_cells.max(0.5), input.cells_per_px, s.thickness, s.speed],
        rgb: [s.rgb[0], s.rgb[1], s.rgb[2], fill],
        size: [size[0] as f32, size[1] as f32, size[1] as f32 / 1080.0, input.range_cells],
        ages,
    }
}

fn write_layer(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: u32, m: &Mask) {
    let len = (m.width * m.height) as usize;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
            aspect: wgpu::TextureAspect::All,
        },
        &m.alpha[..len],
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(m.width), rows_per_image: Some(m.height) },
        wgpu::Extent3d { width: m.width, height: m.height, depth_or_array_layers: 1 },
    );
}

fn upload_field(queue: &wgpu::Queue, po: &mut ProjectorOutline, field: &Mask) {
    if po.field_counter != field.counter {
        write_layer(queue, &po.field, 0, field);
        po.field_counter = field.counter;
    }
}

/// Puts every echo in a layer (keeping the ones already there) and returns the layers' ages.
fn upload_echoes(queue: &wgpu::Queue, po: &mut ProjectorOutline, echoes: &[Echo]) -> [f32; 8] {
    let mut ages = [-1.0; 8];
    let usable = |e: &&Echo| {
        [e.field.width, e.field.height] == po.grid && e.field.alpha.len() >= (e.field.width * e.field.height) as usize
    };
    let wanted: Vec<&Echo> = echoes.iter().filter(usable).take(ECHO_LAYERS).collect();
    for e in &wanted {
        let layer = match po.echo_counters.iter().position(|c| *c == e.field.counter) {
            Some(l) => l,
            None => {
                let free = po.echo_counters.iter().position(|c| !wanted.iter().any(|w| w.field.counter == *c));
                let Some(l) = free else { continue };
                write_layer(queue, &po.echoes, l as u32, &e.field);
                po.echo_counters[l] = e.field.counter;
                l
            }
        };
        ages[layer] = e.age;
    }
    ages
}
