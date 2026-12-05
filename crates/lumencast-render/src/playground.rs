//! 3D practice room: orbit camera, room geometry, and every projector casting its real output
//! texture onto the scene (one additive light pass per projector).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec2, Vec3};
use lumencast_core::project::RoomBox;
use lumencast_core::space::ScanRef;
use lumencast_core::{Project, Projector, RoomConfig};

use crate::bvh::{self, Bvh};
use crate::gpu::{self, DepthMode, PipelineDesc, RenderTarget, COLOR_FORMAT};
use crate::projector_model::{ProjectorModel, NEAR};
use crate::raycast::raycast;
use crate::scan::{ScanMesh, ScanStats};
use crate::scan_gpu::{GpuScan, ScanPipelines};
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
    /// The room's box (xyz min, w = 1 when there is one) and max: it throws a shadow, so light
    /// that lands on it never also reaches the wall behind it.
    box_min: [f32; 4],
    box_max: [f32; 4],
}

struct ProjectorGpu {
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    output_generation: u64,
}

/// A scan read and prepared on a helper thread: the mesh and its picking hierarchy.
struct Prepared {
    mesh: ScanMesh,
    positions: Vec<Vec3>,
    bvh: Bvh,
}

fn prepare(path: &Path) -> Result<Prepared, String> {
    let mesh = ScanMesh::load(path)?;
    let positions: Vec<Vec3> = mesh.vertices.iter().map(|v| Vec3::from(v.pos)).collect();
    let bvh = Bvh::build(&positions, &mesh.indices);
    Ok(Prepared { mesh, positions, bvh })
}

/// The scan in the room view: what is needed to draw it and to click on it.
pub struct LoadedScan {
    pub path: PathBuf,
    pub stats: ScanStats,
    /// Bounds in scan units.
    pub bounds: (Vec3, Vec3),
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
    bvh: Bvh,
    gpu: GpuScan,
}

impl LoadedScan {
    pub fn is_points(&self) -> bool {
        self.indices.is_empty()
    }

    /// The middle of the scan, in scan units.
    pub fn centre(&self) -> Vec3 {
        (self.bounds.0 + self.bounds.1) * 0.5
    }
}

/// A click on the scan: where (world), the surface's normal there (facing the viewer) and the
/// triangle (or point) index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScanHit {
    pub world: Vec3,
    pub normal: Vec3,
    pub index: u32,
}

pub struct Playground {
    pub camera: OrbitCamera,
    pub frustum_len: f32,
    pub target: RenderTarget,
    /// Projector whose frustum is highlighted.
    pub selected_projector: Option<u32>,
    loaded_model: Option<(Option<String>, Option<RoomBox>)>,
    cpu_mesh: MeshData,
    mesh: GpuMesh,
    lines: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    base_pipeline: wgpu::RenderPipeline,
    light_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    projectors: HashMap<u32, ProjectorGpu>,
    /// The venue scan, once loaded; it replaces the practice room while shown.
    scan: Option<LoadedScan>,
    scan_pipes: Option<ScanPipelines>,
    scan_loading: Option<Receiver<Result<Prepared, String>>>,
    /// The scan file last asked for (resolved against the project folder).
    scan_path: Option<PathBuf>,
    world_from_scan: Mat4,
    /// "Loading…", what was loaded, or why it failed (empty without a scan).
    pub scan_status: String,
    /// How brightly the scan lights itself (0: only the projectors light it).
    pub scan_light: f32,
    /// Show the scan instead of the practice room (when there is one).
    pub show_scan: bool,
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
            scan: None,
            scan_pipes: None,
            scan_loading: None,
            scan_path: None,
            world_from_scan: Mat4::IDENTITY,
            scan_status: String::new(),
            scan_light: 0.55,
            show_scan: true,
        }
    }

    /// Loads the project's scan when it changes (on a helper thread unless `blocking`), and
    /// keeps its placement up to date. `root` is the folder relative scan paths start from.
    pub fn sync_scan(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scan: Option<&ScanRef>,
        root: Option<&Path>,
        blocking: bool,
    ) {
        let wanted = scan.map(|s| lumencast_core::source::resolve_media(root, &s.path));
        if wanted != self.scan_path {
            self.scan_path = wanted.clone();
            self.scan = None;
            self.scan_loading = None;
            self.scan_status.clear();
            if let Some(path) = wanted {
                let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                self.scan_status = format!("Loading {name}…");
                if blocking {
                    self.finish_scan(device, queue, path.clone(), prepare(&path));
                } else {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let p = path.clone();
                    let spawned = std::thread::Builder::new().name("scan-load".into()).spawn(move || {
                        let _ = tx.send(prepare(&p));
                    });
                    match spawned {
                        Ok(_) => self.scan_loading = Some(rx),
                        Err(e) => self.scan_status = format!("Could not load the scan: {e}"),
                    }
                }
            }
        }
        if let Some(rx) = &self.scan_loading {
            match rx.try_recv() {
                Ok(result) => {
                    self.scan_loading = None;
                    if let Some(path) = self.scan_path.clone() {
                        self.finish_scan(device, queue, path, result);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.scan_loading = None;
                    self.scan_status = "Could not load the scan: the loader stopped".into();
                }
            }
        }
        if let (Some(s), Some(r)) = (&self.scan, scan) {
            self.world_from_scan = r.world_from_scan();
            s.gpu.update(queue, self.world_from_scan, self.scan_light);
        }
    }

    fn finish_scan(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, path: PathBuf, r: Result<Prepared, String>) {
        match r {
            Ok(p) => {
                let pipes = self.scan_pipes.get_or_insert_with(|| ScanPipelines::new(device, queue, &self.layout));
                let gpu = GpuScan::new(device, queue, pipes, &p.mesh);
                self.scan_status = format!("Scan: {}", p.mesh.stats.describe());
                self.scan = Some(LoadedScan {
                    path,
                    bounds: p.mesh.bounds(),
                    stats: p.mesh.stats.clone(),
                    indices: p.mesh.indices,
                    positions: p.positions,
                    bvh: p.bvh,
                    gpu,
                });
            }
            Err(e) => {
                log::warn!("scan {}: {e}", path.display());
                self.scan_status = format!("Could not load the scan: {e}");
            }
        }
    }

    /// The loaded scan, if any.
    pub fn scan(&self) -> Option<&LoadedScan> {
        self.scan.as_ref()
    }

    /// True while a scan file is being read.
    pub fn scan_loading(&self) -> bool {
        self.scan_loading.is_some()
    }

    /// True if the room view shows the scan (rather than the practice room).
    pub fn scan_visible(&self) -> bool {
        self.show_scan && self.scan.is_some()
    }

    /// The scan's placement in the world this frame.
    pub fn world_from_scan(&self) -> Mat4 {
        self.world_from_scan
    }

    /// The point of the scan under a world ray.
    pub fn hit_scan(&self, origin: Vec3, dir: Vec3) -> Option<ScanHit> {
        let s = self.scan.as_ref()?;
        let inv = self.world_from_scan.inverse();
        let (o, d) = (inv.transform_point3(origin), inv.transform_vector3(dir));
        let normal_to_world = Mat3::from_mat4(self.world_from_scan).inverse().transpose();
        let (t, index, normal) = if s.is_points() {
            let (t, i) = bvh::pick_point(&s.positions, o, d, 0.006)?;
            (t, i, -dir)
        } else {
            let (t, tri) = s.bvh.raycast(&s.positions, &s.indices, o, d)?;
            let k = 3 * tri as usize;
            let [a, b, c] = [s.indices[k], s.indices[k + 1], s.indices[k + 2]].map(|i| s.positions[i as usize]);
            (t, tri, normal_to_world * (b - a).cross(c - a))
        };
        let world = self.world_from_scan.transform_point3(o + d * t);
        let mut normal = normal.normalize_or(Vec3::Y);
        if normal.dot(dir) > 0.0 {
            normal = -normal;
        }
        Some(ScanHit { world, normal, index })
    }

    /// The flat region of the scan around a hit: a point on its plane and its normal (world),
    /// fitted to the triangles within `radius` metres that face the same way.
    pub fn scan_plane(&self, hit: &ScanHit, radius: f32) -> Option<(Vec3, Vec3)> {
        let s = self.scan.as_ref().filter(|s| !s.is_points())?;
        let inv = self.world_from_scan.inverse();
        let scale = self.world_from_scan.x_axis.truncate().length().max(1e-9);
        let n_scan = (Mat3::from_mat4(inv).inverse().transpose() * hit.normal).normalize_or(Vec3::Y);
        let at = inv.transform_point3(hit.world);
        let (p, n) = bvh::fit_region(&s.positions, &s.indices, at, n_scan, radius / scale)?;
        let to_world = Mat3::from_mat4(self.world_from_scan).inverse().transpose();
        Some((self.world_from_scan.transform_point3(p), (to_world * n).normalize_or(hit.normal)))
    }

    /// Loads the room's 3D model if it changed. Returns a status message on change.
    pub fn sync_model(&mut self, device: &wgpu::Device, room: &RoomConfig) -> Option<Result<String, String>> {
        let wanted = (room.model_path.clone(), room.room_box);
        if self.loaded_model.as_ref() == Some(&wanted) {
            return None;
        }
        self.loaded_model = Some(wanted);
        let mut data = MeshData::room_with(room.room_box.as_ref());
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

    /// First point of the room along a ray: the scan when it is shown, else the practice room.
    pub fn hit(&self, origin: Vec3, dir: Vec3) -> Option<Vec3> {
        if self.scan_visible() {
            return self.hit_scan(origin, dir).map(|h| h.world);
        }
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
            let (box_min, box_max) = match &project.room.room_box {
                Some(b) => {
                    let (lo, hi) = b.world_bounds();
                    (lo.extend(1.0), hi.extend(0.0))
                }
                None => (glam::Vec4::ZERO, glam::Vec4::ZERO),
            };
            let u = SceneUniform {
                cam_vp,
                proj_vp: model.view_proj().to_cols_array_2d(),
                proj_pos: model.pos().extend(p.placement.brightness).to_array(),
                // Only the first pass adds the room's ambient light (and the scan's own light).
                params: [if i == 0 { project.room.ambient } else { 0.0 }, 3.0, if i == 0 { 1.0 } else { 0.0 }, 0.0],
                box_min: box_min.to_array(),
                box_max: box_max.to_array(),
            };
            queue.write_buffer(&g.uniform, 0, bytemuck::bytes_of(&u));
        }
        let lines = self.frustum_lines(project);
        queue.write_buffer(&self.lines, 0, bytemuck::cast_slice(&lines));

        let clear = wgpu::Color { r: 0.01, g: 0.01, b: 0.012, a: 1.0 };
        let mut pass = gpu::begin_pass(enc, &self.target.view, self.target.depth(), Some(clear));
        let scan = self.scan.as_ref().zip(self.scan_pipes.as_ref()).filter(|_| self.show_scan);
        if let Some((scan, pipes)) = scan {
            for (i, p) in project.projectors.iter().enumerate() {
                let Some(g) = self.projectors.get(&p.id) else { continue };
                pass.set_bind_group(0, &g.bind, &[]);
                scan.gpu.draw(&mut pass, pipes, i == 0);
            }
        } else {
            pass.set_vertex_buffer(0, self.mesh.vertices.slice(..));
            pass.set_index_buffer(self.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            for (i, p) in project.projectors.iter().enumerate() {
                let Some(g) = self.projectors.get(&p.id) else { continue };
                pass.set_pipeline(if i == 0 { &self.base_pipeline } else { &self.light_pipeline });
                pass.set_bind_group(0, &g.bind, &[]);
                pass.draw_indexed(0..self.mesh.count, 0, 0..1);
            }
        }
        if let Some(first) = project.projectors.first().and_then(|p| self.projectors.get(&p.id)) {
            pass.set_pipeline(&self.line_pipeline);
            pass.set_bind_group(0, &first.bind, &[]);
            pass.set_vertex_buffer(0, self.lines.slice(..));
            pass.draw(0..lines.len() as u32, 0..1);
        }
    }
}
