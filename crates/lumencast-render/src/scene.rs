//! CPU-side scene geometry: primitive room and optional .glb import.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

impl Vertex {
    const ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
}

impl LineVertex {
    const ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];

    pub fn new(pos: Vec3, color: [f32; 3]) -> Self {
        Self { pos: pos.to_array(), color }
    }

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

#[derive(Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    /// Floor (y = 0), back wall (z = -3) and left wall (x = -4). Units: metres. Objects the
    /// project has (its box) are added with [`Self::add_box`].
    pub fn room() -> Self {
        let mut m = Self::default();
        let wall = [0.85, 0.85, 0.82];
        m.quad(Vec3::new(-4.0, 0.0, 3.0), Vec3::X * 8.0, Vec3::NEG_Z * 6.0, Vec3::Y, [0.55; 3]);
        m.quad(Vec3::new(-4.0, 0.0, -3.0), Vec3::X * 8.0, Vec3::Y * 3.5, Vec3::Z, wall);
        m.quad(Vec3::new(-4.0, 0.0, 3.0), Vec3::NEG_Z * 6.0, Vec3::Y * 3.5, Vec3::X, wall);
        m
    }

    /// The room with the project's box, if it has one.
    pub fn room_with(room_box: Option<&lumencast_core::project::RoomBox>) -> Self {
        let mut m = Self::room();
        if let Some(b) = room_box {
            m.add_box(b);
        }
        m
    }

    /// A box standing on the floor: six faces, each once, each on its own plane.
    pub fn add_box(&mut self, b: &lumencast_core::project::RoomBox) {
        let (lo, hi) = b.world_bounds();
        self.cuboid((lo + hi) * 0.5, (hi - lo) * 0.5, [0.9; 3]);
    }

    fn quad(&mut self, corner: Vec3, u: Vec3, v: Vec3, n: Vec3, color: [f32; 3]) {
        let base = self.vertices.len() as u32;
        for p in [corner, corner + u, corner + u + v, corner + v] {
            self.vertices.push(Vertex { pos: p.to_array(), normal: n.to_array(), color });
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    fn cuboid(&mut self, center: Vec3, half: Vec3, color: [f32; 3]) {
        for axis in 0..3 {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let u = Vec3::AXES[a] * 2.0 * half[a];
            let v = Vec3::AXES[b] * 2.0 * half[b];
            for sign in [-1.0f32, 1.0] {
                let n = Vec3::AXES[axis] * sign;
                self.quad(center + n * half[axis] - 0.5 * (u + v), u, v, n, color);
            }
        }
    }

    /// Imports all triangle primitives of the default scene, rescales the model to ~1.6 m and
    /// places it on the floor left of the box. Returns the number of triangles added.
    pub fn append_glb(&mut self, path: &str) -> Result<usize, String> {
        let (doc, buffers, _images) = gltf::import(path).map_err(|e| e.to_string())?;
        let scene = doc.default_scene().or_else(|| doc.scenes().next()).ok_or("file has no scene")?;
        let mut glb = MeshData::default();
        for node in scene.nodes() {
            glb.add_node(node, Mat4::IDENTITY, &buffers);
        }
        if glb.vertices.is_empty() {
            return Err("no triangle meshes found".into());
        }

        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in &glb.vertices {
            lo = lo.min(Vec3::from(v.pos));
            hi = hi.max(Vec3::from(v.pos));
        }
        let scale = 1.6 / (hi - lo).max_element().max(1e-6);
        let anchor = Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5);
        let offset = Vec3::new(-1.6, 0.0, -1.8) - anchor * scale;
        for v in &mut glb.vertices {
            v.pos = (Vec3::from(v.pos) * scale + offset).to_array();
        }

        let base = self.vertices.len() as u32;
        self.vertices.extend(glb.vertices);
        self.indices.extend(glb.indices.iter().map(|i| base + i));
        Ok(glb.indices.len() / 3)
    }

    fn add_node(&mut self, node: gltf::Node, parent: Mat4, buffers: &[gltf::buffer::Data]) {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            let normal_mat = Mat3::from_mat4(world).inverse().transpose();
            for prim in mesh.primitives().filter(|p| p.mode() == gltf::mesh::Mode::Triangles) {
                let reader = prim.reader(|b| Some(buffers[b.index()].0.as_slice()));
                let Some(positions) = reader.read_positions() else { continue };
                let normals: Vec<[f32; 3]> = reader.read_normals().map(|n| n.collect()).unwrap_or_default();
                let c = prim.material().pbr_metallic_roughness().base_color_factor();
                let base = self.vertices.len() as u32;
                for (i, p) in positions.enumerate() {
                    let n = normals.get(i).map_or(Vec3::Y, |n| (normal_mat * Vec3::from(*n)).normalize_or_zero());
                    self.vertices.push(Vertex {
                        pos: world.transform_point3(Vec3::from(p)).to_array(),
                        normal: n.to_array(),
                        color: [c[0], c[1], c[2]],
                    });
                }
                let end = self.vertices.len() as u32;
                match reader.read_indices() {
                    Some(idx) => self.indices.extend(idx.into_u32().map(|i| base + i)),
                    None => self.indices.extend(base..end),
                }
            }
        }
        for child in node.children() {
            self.add_node(child, world, buffers);
        }
    }
}

pub struct GpuMesh {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
}

impl GpuMesh {
    pub fn new(device: &wgpu::Device, data: &MeshData) -> Self {
        let buffer = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        Self {
            vertices: buffer("scene vertices", bytemuck::cast_slice(&data.vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer("scene indices", bytemuck::cast_slice(&data.indices), wgpu::BufferUsages::INDEX),
            count: data.indices.len() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::project::RoomBox;

    #[test]
    fn the_room_has_only_the_box_the_project_has_with_each_face_once_on_its_plane() {
        let walls = MeshData::room();
        assert_eq!(walls.vertices.len(), 12, "floor and two walls, no box of its own");
        let b = RoomBox { x: -0.5, z: 2.0, size: [1.2, 0.8, 0.6] };
        let m = MeshData::room_with(Some(&b));
        let faces = &m.vertices[12..];
        assert_eq!(faces.len(), 24, "six faces, four corners each");
        let (lo, hi) = b.world_bounds();
        assert!((lo - Vec3::new(-1.1, 0.0, -1.3)).length() < 1e-6 && (hi - Vec3::new(0.1, 0.8, -0.7)).length() < 1e-6);
        let centre = (lo + hi) * 0.5;
        for face in faces.chunks(4) {
            let n = Vec3::from(face[0].normal);
            let axis = n.abs().max_position();
            let plane = if n[axis] > 0.0 { hi[axis] } else { lo[axis] };
            for v in face {
                assert!((v.pos[axis] - plane).abs() < 1e-6, "every corner on the face's own plane");
            }
            let mid = face.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / 4.0;
            assert!((mid - centre).dot(n) > 0.0, "the normal points out of the box");
        }
        let mut planes: Vec<(usize, bool)> = faces
            .chunks(4)
            .map(|f| {
                let n = Vec3::from(f[0].normal);
                (n.abs().max_position(), n.max_element() > 0.0)
            })
            .collect();
        planes.sort();
        planes.dedup();
        assert_eq!(planes.len(), 6, "no face drawn twice");
    }
}
