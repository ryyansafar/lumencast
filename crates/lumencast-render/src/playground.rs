//! 3D practice room: orbit camera, room geometry, and every projector casting its real output
//! texture onto the scene (one additive light pass per projector).

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};
use lumencast_core::{Project, Projector, RoomConfig};

use crate::gpu::{self, DepthMode, PipelineDesc, RenderTarget, COLOR_FORMAT};
use crate::projector_model::{ProjectorModel, NEAR};
use crate::raycast::raycast;
use crate::scene::{GpuMesh, LineVertex, MeshData, Vertex};

const MAX_LINE_VERTS: usize = 64 * lumencast_core::project::MAX_PROJECTORS;
const FRUSTUM_COLOR: [f32; 3] = [0.75, 0.62, 0.2];
const SELECTED_COLOR: [f32; 3] = [1.0, 0.85, 0.2];

pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
}

impl Default for OrbitCamera {
    /// The whole room in view (View > Zoom to Fit goes back to it).
    fn default() -> Self {
        Self { target: Vec3::new(0.0, 1.0, -1.0), yaw: 0.7, pitch: 0.35, dist: 8.5 }
    }
}

impl OrbitCamera {
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let dir = Vec3::new(self.pitch.cos() * self.yaw.sin(), self.pitch.sin(), self.pitch.cos() * self.yaw.cos());
        let eye = self.target + dir * self.dist;
        Mat4::perspective_rh(45f32.to_radians(), aspect, NEAR, 100.0) * Mat4::look_at_rh(eye, self.target, Vec3::Y)
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-0.2, 1.5);
    }

    pub fn zoom(&mut self, scroll: f32) {
        self.dist = (self.dist * (-scroll * 0.002).exp()).clamp(1.5, 30.0);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneUniform {
    cam_vp: [[f32; 4]; 4],
    proj_vp: [[f32; 4]; 4],
    proj_pos: [f32; 4],
    params: [f32; 4],
}

struct ProjectorGpu {
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    output_generation: u64,
}

pub struct Playground {
    pub camera: OrbitCamera,
    pub frustum_len: f32,
    pub target: RenderTarget,
    /// Projector whose frustum is highlighted.
    pub selected_projector: Option<u32>,
    loaded_model: Option<Option<String>>,
    cpu_mesh: MeshData,
    mesh: GpuMesh,
    lines: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    base_pipeline: wgpu::RenderPipeline,
    light_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    projectors: HashMap<u32, ProjectorGpu>,
}

impl Playground {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/scene.wgsl"));
        let layout = gpu::bind_layout(device, true);
        let make = |entries: [&str; 2], buffer: wgpu::VertexBufferLayout, topology, depth, blend| {
            gpu::pipeline(
                device,
                PipelineDesc {
                    label: entries[1],
                    module: &module,
                    entries,
                    layout: &layout,
                    buffers: &[Some(buffer)],
                    topology,
                    depth,
                    format: COLOR_FORMAT,
                    blend,
                    samples: 1,
                    constants: &[],
                },
            )
        };
        let tri = wgpu::PrimitiveTopology::TriangleList;
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let base_pipeline = make(["vs_scene", "fs_scene"], Vertex::layout(), tri, DepthMode::Write, None);
        let light_pipeline =
            make(["vs_scene", "fs_scene"], Vertex::layout(), tri, DepthMode::TestEqual, Some(additive));
        let line_pipeline = make(
            ["vs_line", "fs_line"],
            LineVertex::layout(),
            wgpu::PrimitiveTopology::LineList,
            DepthMode::Write,
            None,
        );
        let cpu_mesh = MeshData::room();
        Self {
            camera: OrbitCamera::default(),
            frustum_len: 5.0,
            target: RenderTarget::new(device, [640, 360], true),
            selected_projector: None,
            loaded_model: None,
            mesh: GpuMesh::new(device, &cpu_mesh),
            cpu_mesh,
            lines: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frustum lines"),
                size: (MAX_LINE_VERTS * std::mem::size_of::<LineVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: gpu::linear_sampler(device),
            layout,
            base_pipeline,
            light_pipeline,
            line_pipeline,
            projectors: HashMap::new(),
        }
    }

    /// Loads the room's 3D model if it changed. Returns a status message on change.
    pub fn sync_model(&mut self, device: &wgpu::Device, room: &RoomConfig) -> Option<Result<String, String>> {
        if self.loaded_model.as_ref() == Some(&room.model_path) {
            return None;
        }
        self.loaded_model = Some(room.model_path.clone());
        let mut data = MeshData::room();
        let result = match room.model_path.as_deref() {
            None => Ok("Room only".to_string()),
            Some(path) => data.append_glb(path).map(|t| format!("Loaded {t} triangles")),
        };
        self.mesh = GpuMesh::new(device, &data);
        self.cpu_mesh = data;
        Some(result)
    }

    pub fn camera_aspect(&self) -> f32 {
        self.target.aspect()
    }

    /// World ray under a point of the room view given in 0..1 view coordinates (y down).
    pub fn view_ray(&self, uv: Vec2) -> (Vec3, Vec3) {
        let inv = self.camera.view_proj(self.camera_aspect()).inverse();
        let ndc = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
        let near = inv.project_point3(ndc.extend(0.0));
        let far = inv.project_point3(ndc.extend(1.0));
        (near, (far - near).normalize())
    }

    /// Where a world point appears in the room view (0..1, y down), if in front of the camera.
    pub fn world_to_view(&self, world: Vec3) -> Option<Vec2> {
        let clip = self.camera.view_proj(self.camera_aspect()) * world.extend(1.0);
        (clip.w > 1e-6).then(|| {
            let ndc = clip.truncate() / clip.w;
            Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)
        })
    }

    /// First point of the room geometry along a ray.
    pub fn hit(&self, origin: Vec3, dir: Vec3) -> Option<Vec3> {
        raycast(&self.cpu_mesh, origin, dir).map(|t| origin + dir * t)
    }

    /// Where a projector's image point lands in the room.
    pub fn image_point_in_room(&self, projector: &Projector, uv: Vec2) -> Option<Vec3> {
        let model = ProjectorModel { placement: &projector.placement, aspect: projector.aspect() };
        let (o, d) = model.image_ray(uv);
        self.hit(o, d)
    }

    fn sync_projectors(&mut self, device: &wgpu::Device, project: &Project, outputs: &HashMap<u32, RenderTarget>) {
        self.projectors.retain(|id, _| project.projector(*id).is_some());
        for p in &project.projectors {
            let Some(out) = outputs.get(&p.id) else { continue };
            let stale = self.projectors.get(&p.id).is_none_or(|g| g.output_generation != out.generation);
            if stale {
                let uniform = gpu::uniform_buffer::<SceneUniform>(device);
                let bind = gpu::bind_group(device, &self.layout, &uniform, Some((&out.view, &self.sampler)));
                self.projectors.insert(p.id, ProjectorGpu { uniform, bind, output_generation: out.generation });
            }
        }
    }

    fn frustum_lines(&self, project: &Project) -> Vec<LineVertex> {
        let mut v = Vec::new();
        for p in &project.projectors {
            let model = ProjectorModel { placement: &p.placement, aspect: p.aspect() };
            let color = if self.selected_projector == Some(p.id) { SELECTED_COLOR } else { FRUSTUM_COLOR };
            let (near, far, pos) = (model.corners_at(0.25), model.corners_at(self.frustum_len), model.pos());
            let mut line = |a: Vec3, b: Vec3| {
                v.push(LineVertex::new(a, color));
                v.push(LineVertex::new(b, color));
            };
            for i in 0..4 {
                line(pos, far[i]);
                line(far[i], far[(i + 1) % 4]);
                line(near[i], near[(i + 1) % 4]);
            }
            let top = (near[0] + near[1]) * 0.5;
            line(top, top + (near[0] - near[3]).normalize_or_zero() * 0.1);
        }
        v.truncate(MAX_LINE_VERTS);
        v
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        project: &Project,
        outputs: &HashMap<u32, RenderTarget>,
    ) {
        self.sync_projectors(device, project, outputs);
        let cam_vp = self.camera.view_proj(self.camera_aspect()).to_cols_array_2d();
        for (i, p) in project.projectors.iter().enumerate() {
            let Some(g) = self.projectors.get(&p.id) else { continue };
            let model = ProjectorModel { placement: &p.placement, aspect: p.aspect() };
            let u = SceneUniform {
                cam_vp,
                proj_vp: model.view_proj().to_cols_array_2d(),
                proj_pos: model.pos().extend(p.placement.brightness).to_array(),
                // Only the first pass adds the room's ambient light.
                params: [if i == 0 { project.room.ambient } else { 0.0 }, 3.0, 0.0, 0.0],
            };
            queue.write_buffer(&g.uniform, 0, bytemuck::bytes_of(&u));
        }
        let lines = self.frustum_lines(project);
        queue.write_buffer(&self.lines, 0, bytemuck::cast_slice(&lines));

        let clear = wgpu::Color { r: 0.01, g: 0.01, b: 0.012, a: 1.0 };
        let mut pass = gpu::begin_pass(enc, &self.target.view, self.target.depth(), Some(clear));
        pass.set_vertex_buffer(0, self.mesh.vertices.slice(..));
        pass.set_index_buffer(self.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (i, p) in project.projectors.iter().enumerate() {
            let Some(g) = self.projectors.get(&p.id) else { continue };
            pass.set_pipeline(if i == 0 { &self.base_pipeline } else { &self.light_pipeline });
            pass.set_bind_group(0, &g.bind, &[]);
            pass.draw_indexed(0..self.mesh.count, 0, 0..1);
        }
        if let Some(first) = project.projectors.first().and_then(|p| self.projectors.get(&p.id)) {
            pass.set_pipeline(&self.line_pipeline);
            pass.set_bind_group(0, &first.bind, &[]);
            pass.set_vertex_buffer(0, self.lines.slice(..));
            pass.draw(0..lines.len() as u32, 0..1);
        }
    }
}
