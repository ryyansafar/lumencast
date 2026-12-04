//! The scan on the GPU: its vertices, indices and one bind group per material (colour,
//! texture, the room-from-scan placement), drawn by the room view's projector passes.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4};
use wgpu::util::DeviceExt;

use crate::gpu::{DepthMode, COLOR_FORMAT, DEPTH_FORMAT};
use crate::scan::{Part, ScanMesh, ScanVertex};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialUniform {
    model: [[f32; 4]; 4],
    normal_model: [[f32; 4]; 4],
    color: [f32; 4],
    flags: [f32; 4],
}

impl ScanVertex {
    const ATTRS: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2];

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

/// The scan pipelines: base and light passes, for triangles and for points.
pub struct ScanPipelines {
    material_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: wgpu::TextureView,
    base: wgpu::RenderPipeline,
    light: wgpu::RenderPipeline,
    base_points: wgpu::RenderPipeline,
    light_points: wgpu::RenderPipeline,
}

impl ScanPipelines {
    /// `scene_layout` is the room view's per-projector bind group layout (group 0).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, scene_layout: &wgpu::BindGroupLayout) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/scan.wgsl"));
        let material_layout = crate::gpu::bind_layout(device, true);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scan"),
            bind_group_layouts: &[Some(scene_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let make = |topology, depth: DepthMode, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scan"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_scan"),
                    compilation_options: Default::default(),
                    buffers: &[Some(ScanVertex::layout())],
                },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth == DepthMode::Write),
                    depth_compare: Some(if depth == DepthMode::Write {
                        wgpu::CompareFunction::Less
                    } else {
                        wgpu::CompareFunction::LessEqual
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_scan"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (tri, pts) = (wgpu::PrimitiveTopology::TriangleList, wgpu::PrimitiveTopology::PointList);
        Self {
            base: make(tri, DepthMode::Write, None),
            light: make(tri, DepthMode::TestEqual, Some(additive)),
            base_points: make(pts, DepthMode::Write, None),
            light_points: make(pts, DepthMode::TestEqual, Some(additive)),
            white: texture(device, queue, &image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]))),
            sampler: crate::gpu::linear_sampler(device),
            material_layout,
        }
    }
}

fn texture(device: &wgpu::Device, queue: &wgpu::Queue, img: &image::RgbaImage) -> wgpu::TextureView {
    let (w, h) = img.dimensions();
    let tex = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("scan texture"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        img.as_raw(),
    );
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

struct GpuPart {
    part: Part,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    color: [f32; 4],
    textured: bool,
}

/// A scan uploaded to the GPU.
pub struct GpuScan {
    vertices: wgpu::Buffer,
    indices: Option<wgpu::Buffer>,
    parts: Vec<GpuPart>,
}

impl GpuScan {
    /// Uploads the mesh and its textures (the CPU copies of the textures can go afterwards).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, pipes: &ScanPipelines, mesh: &ScanMesh) -> Self {
        let buffer = |label: &str, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        let views: Vec<Option<wgpu::TextureView>> =
            mesh.materials.iter().map(|m| m.texture.as_ref().map(|t| texture(device, queue, t))).collect();
        let parts = mesh
            .parts
            .iter()
            .filter(|p| p.count > 0)
            .map(|p| {
                let material = mesh.materials.get(p.material).cloned().unwrap_or_default();
                let view = views.get(p.material).and_then(Option::as_ref);
                let uniform = crate::gpu::uniform_buffer::<MaterialUniform>(device);
                let bind = crate::gpu::bind_group(
                    device,
                    &pipes.material_layout,
                    &uniform,
                    Some((view.unwrap_or(&pipes.white), &pipes.sampler)),
                );
                GpuPart { part: *p, uniform, bind, color: material.color, textured: view.is_some() }
            })
            .collect();
        Self {
            vertices: buffer("scan vertices", bytemuck::cast_slice(&mesh.vertices), wgpu::BufferUsages::VERTEX),
            indices: (!mesh.indices.is_empty())
                .then(|| buffer("scan indices", bytemuck::cast_slice(&mesh.indices), wgpu::BufferUsages::INDEX)),
            parts,
        }
    }

    /// Sets where the scan is (world from scan) and how brightly it lights itself.
    pub fn update(&self, queue: &wgpu::Queue, world_from_scan: Mat4, light: f32) {
        let normal = Mat4::from_mat3(Mat3::from_mat4(world_from_scan).inverse().transpose());
        for p in &self.parts {
            let u = MaterialUniform {
                model: world_from_scan.to_cols_array_2d(),
                normal_model: normal.to_cols_array_2d(),
                color: p.color,
                flags: [if p.textured { 1.0 } else { 0.0 }, light, 0.0, 0.0],
            };
            queue.write_buffer(&p.uniform, 0, bytemuck::bytes_of(&u));
        }
    }

    /// Draws every part with the projector's bind group already set at group 0; `first` is the
    /// pass that writes depth and adds the scan's own light.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipes: &ScanPipelines, first: bool) {
        let points = self.indices.is_none();
        pass.set_pipeline(match (points, first) {
            (false, true) => &pipes.base,
            (false, false) => &pipes.light,
            (true, true) => &pipes.base_points,
            (true, false) => &pipes.light_points,
        });
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        if let Some(ix) = &self.indices {
            pass.set_index_buffer(ix.slice(..), wgpu::IndexFormat::Uint32);
        }
        for p in &self.parts {
            pass.set_bind_group(1, &p.bind, &[]);
            let range = p.part.start..p.part.start + p.part.count;
            if points {
                pass.draw(range, 0..1);
            } else {
                pass.draw_indexed(range, 0, 0..1);
            }
        }
    }
}
