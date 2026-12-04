//! A 3D scan of the venue for the Room view: an iPhone/iPad LiDAR room scan exported as GLB or
//! glTF (Polycam, Scaniverse, 3D Scanner App, RoomPlan apps), OBJ (+ MTL) or PLY (a mesh or a
//! point cloud). Vertex colours and textures are kept, so the scan looks like the room and its
//! features can be clicked. Big scans are reduced to [`MAX_TRIANGLES`] triangles (vertex
//! clustering) or [`MAX_POINTS`] points, and textures to [`MAX_TEXTURE`] pixels a side; the
//! [`ScanStats`] say what was reduced. Coordinates stay in the scan's own units; the room-from-
//! scan transform is applied when drawing and picking.

use std::collections::HashMap;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

/// Most triangles drawn and picked; bigger scans are decimated.
pub const MAX_TRIANGLES: usize = 1_500_000;
/// Most points of a point cloud; bigger clouds are thinned evenly.
pub const MAX_POINTS: usize = 2_000_000;
/// Largest texture side kept; bigger textures are scaled down.
pub const MAX_TEXTURE: u32 = 4096;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ScanVertex {
    pub pos: [f32; 3],
    /// Zero for points without normals (lit from every side).
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
}

/// A material: a colour, times a texture when it has one.
#[derive(Clone, Debug)]
pub struct Material {
    pub color: [f32; 4],
    pub texture: Option<image::RgbaImage>,
}

impl Default for Material {
    fn default() -> Self {
        Self { color: [1.0; 4], texture: None }
    }
}

/// A run of indices (triangles) or vertices (points) drawn with one material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub start: u32,
    pub count: u32,
    pub material: usize,
}

/// What a scan file held and what was kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScanStats {
    pub triangles_in_file: usize,
    pub triangles: usize,
    pub points_in_file: usize,
    pub points: usize,
    pub textures: usize,
    pub textures_scaled_down: usize,
    pub vertex_colors: bool,
}

impl ScanStats {
    /// One line for the editor, e.g. "412 345 triangles, 1 texture" or "decimated from …".
    pub fn describe(&self) -> String {
        let n = |v: usize| {
            let s = v.to_string();
            let mut out = String::new();
            for (i, c) in s.chars().enumerate() {
                if i > 0 && (s.len() - i).is_multiple_of(3) {
                    out.push(' ');
                }
                out.push(c);
            }
            out
        };
        let mut parts = Vec::new();
        if self.points_in_file > 0 {
            parts.push(format!("{} points", n(self.points)));
            if self.points < self.points_in_file {
                parts.push(format!("thinned from {} (limit {})", n(self.points_in_file), n(MAX_POINTS)));
            }
        } else {
            parts.push(format!("{} triangles", n(self.triangles)));
            if self.triangles < self.triangles_in_file {
                parts.push(format!("decimated from {} (limit {})", n(self.triangles_in_file), n(MAX_TRIANGLES)));
            }
        }
        match self.textures {
            0 if self.vertex_colors => parts.push("vertex colours".into()),
            0 => {}
            1 => parts.push("1 texture".into()),
            t => parts.push(format!("{t} textures")),
        }
        if self.textures_scaled_down > 0 {
            parts.push(format!("{} scaled down to {MAX_TEXTURE} px", self.textures_scaled_down));
        }
        parts.join(", ")
    }
}

/// A loaded scan, in its own coordinates.
#[derive(Clone, Debug, Default)]
pub struct ScanMesh {
    pub vertices: Vec<ScanVertex>,
    /// Triangle indices; empty for a point cloud.
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    pub materials: Vec<Material>,
    pub stats: ScanStats,
}

impl ScanMesh {
    /// Loads a GLB/glTF, OBJ or PLY file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let mut mesh = match ext.as_str() {
            "glb" | "gltf" => load_gltf(path)?,
            "obj" => load_obj(path)?,
            "ply" => crate::ply::load(path)?,
            "usdz" | "usd" => {
                return Err("USDZ is not read yet: convert it to GLB (Reality Converter or Blender), or export \
                            GLB from the scanning app"
                    .into())
            }
            _ => return Err(format!("'{ext}' scans are not supported: use GLB, glTF, OBJ or PLY")),
        };
        if mesh.vertices.is_empty() {
            return Err("the file has no triangles or points".into());
        }
        mesh.finish();
        Ok(mesh)
    }

    pub fn is_points(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// The smallest box around every vertex (scan units).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for v in &self.vertices {
            lo = lo.min(Vec3::from(v.pos));
            hi = hi.max(Vec3::from(v.pos));
        }
        if lo.x > hi.x {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        (lo, hi)
    }

    /// Fills in what loaders leave out: normals, a default material and part, the limits.
    pub(crate) fn finish(&mut self) {
        if self.materials.is_empty() {
            self.materials.push(Material::default());
        }
        let total = if self.is_points() { self.vertices.len() } else { self.indices.len() } as u32;
        if self.parts.is_empty() {
            self.parts.push(Part { start: 0, count: total, material: 0 });
        }
        if self.is_points() {
            self.stats.points_in_file = self.stats.points_in_file.max(self.vertices.len());
            thin_points(self, MAX_POINTS);
            self.stats.points = self.vertices.len();
        } else {
            self.stats.triangles_in_file = self.stats.triangles_in_file.max(self.triangle_count());
            if self.vertices.iter().all(|v| v.normal == [0.0; 3]) {
                compute_normals(self);
            }
            if self.triangle_count() > MAX_TRIANGLES {
                decimate(self, MAX_TRIANGLES);
            }
            self.stats.triangles = self.triangle_count();
        }
        for m in &mut self.materials {
            if let Some(t) = m.texture.take() {
                let (w, h) = t.dimensions();
                m.texture = Some(if w.max(h) > MAX_TEXTURE {
                    self.stats.textures_scaled_down += 1;
                    let s = MAX_TEXTURE as f32 / w.max(h) as f32;
                    let size = ((w as f32 * s).round().max(1.0) as u32, (h as f32 * s).round().max(1.0) as u32);
                    image::imageops::resize(&t, size.0, size.1, image::imageops::FilterType::Triangle)
                } else {
                    t
                });
            }
        }
        self.stats.textures = self.materials.iter().filter(|m| m.texture.is_some()).count();
    }
}

/// Area-weighted vertex normals from the triangles.
pub(crate) fn compute_normals(m: &mut ScanMesh) {
    let mut acc = vec![Vec3::ZERO; m.vertices.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.vertices[i as usize].pos));
        let n = (b - a).cross(c - a);
        for i in t {
            acc[*i as usize] += n;
        }
    }
    for (v, n) in m.vertices.iter_mut().zip(acc) {
        v.normal = n.normalize_or(Vec3::Y).to_array();
    }
}

/// Keeps every k-th point so at most `max` remain.
fn thin_points(m: &mut ScanMesh, max: usize) {
    if m.vertices.len() <= max {
        return;
    }
    let step = m.vertices.len().div_ceil(max);
    let mut parts = Vec::new();
    let mut kept = Vec::with_capacity(max);
    for p in &m.parts {
        let start = kept.len() as u32;
        let range = p.start as usize..(p.start + p.count) as usize;
        kept.extend(m.vertices[range].iter().step_by(step).copied());
        parts.push(Part { start, count: kept.len() as u32 - start, material: p.material });
    }
    m.vertices = kept;
    m.parts = parts;
}

/// Vertex clustering: vertices in the same grid cell (and part) become one, at their average;
/// triangles that collapse are dropped. The cell size grows until at most `max` triangles are
/// left. Texture coordinates are averaged too, so textures smear a little at their seams.
pub fn decimate(m: &mut ScanMesh, max: usize) {
    let (lo, hi) = m.bounds();
    let extent = (hi - lo).max(Vec3::splat(1e-6));
    // Start from the cell size that would leave about `max / 2` vertices on a surface.
    let area = 2.0 * (extent.x * extent.y + extent.y * extent.z + extent.z * extent.x);
    let mut cell = (area / (max as f32 * 0.5)).sqrt().max(extent.max_element() * 1e-6);
    for _ in 0..12 {
        let (vertices, indices, parts) = cluster(m, lo, cell);
        if indices.len() / 3 <= max {
            m.vertices = vertices;
            m.indices = indices;
            m.parts = parts;
            return;
        }
        cell *= 1.4;
    }
}

fn cluster(m: &ScanMesh, lo: Vec3, cell: f32) -> (Vec<ScanVertex>, Vec<u32>, Vec<Part>) {
    let mut key_of_vertex: HashMap<(u32, usize), u32> = HashMap::new();
    let mut cells: HashMap<(i32, i32, i32, usize), u32> = HashMap::new();
    let mut sums: Vec<(ScanVertex, f32)> = Vec::new();
    let mut new_indices: Vec<u32> = Vec::with_capacity(m.indices.len() / 2);
    let mut parts: Vec<Part> = Vec::new();
    for (pi, p) in m.parts.iter().enumerate() {
        let start = new_indices.len() as u32;
        for t in m.indices[p.start as usize..(p.start + p.count) as usize].as_chunks::<3>().0 {
            let ids = [t[0], t[1], t[2]].map(|vi| {
                *key_of_vertex.entry((vi, pi)).or_insert_with(|| {
                    let v = m.vertices[vi as usize];
                    let c = ((Vec3::from(v.pos) - lo) / cell).floor();
                    let key = (c.x as i32, c.y as i32, c.z as i32, pi);
                    let id = *cells.entry(key).or_insert_with(|| {
                        sums.push((ScanVertex::default(), 0.0));
                        sums.len() as u32 - 1
                    });
                    let s = &mut sums[id as usize];
                    for k in 0..3 {
                        s.0.pos[k] += v.pos[k];
                        s.0.normal[k] += v.normal[k];
                        s.0.color[k] += v.color[k];
                    }
                    s.0.uv[0] += v.uv[0];
                    s.0.uv[1] += v.uv[1];
                    s.1 += 1.0;
                    id
                })
            });
            if ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2] {
                new_indices.extend(ids);
            }
        }
        parts.push(Part { start, count: new_indices.len() as u32 - start, material: p.material });
    }
    let vertices = sums
        .into_iter()
        .map(|(s, n)| {
            let k = 1.0 / n.max(1.0);
            ScanVertex {
                pos: (Vec3::from(s.pos) * k).to_array(),
                normal: Vec3::from(s.normal).normalize_or(Vec3::Y).to_array(),
                color: (Vec3::from(s.color) * k).to_array(),
                uv: (Vec2::from(s.uv) * k).to_array(),
            }
        })
        .collect();
    (vertices, new_indices, parts)
}

fn rgba_from_gltf(data: &gltf::image::Data) -> Option<image::RgbaImage> {
    use gltf::image::Format;
    let px = &data.pixels;
    let rgba: Vec<u8> = match data.format {
        Format::R8G8B8A8 => px.clone(),
        Format::R8G8B8 => px.as_chunks::<3>().0.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        Format::R8 => px.iter().flat_map(|v| [*v, *v, *v, 255]).collect(),
        Format::R8G8 => px.as_chunks::<2>().0.iter().flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        _ => return None,
    };
    image::RgbaImage::from_raw(data.width, data.height, rgba)
}

fn load_gltf(path: &Path) -> Result<ScanMesh, String> {
    let (doc, buffers, images) = gltf::import(path).map_err(|e| e.to_string())?;
    let scene = doc.default_scene().or_else(|| doc.scenes().next()).ok_or("the file has no scene")?;
    let mut tri = ScanMesh::default();
    let mut points = ScanMesh::default();
    let mut materials: HashMap<Option<usize>, usize> = HashMap::new();
    let mut stack: Vec<(gltf::Node, Mat4)> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        stack.extend(node.children().map(|c| (c, world)));
        let Some(mesh) = node.mesh() else { continue };
        let normal_mat = glam::Mat3::from_mat4(world).inverse().transpose();
        for prim in mesh.primitives() {
            let is_points = prim.mode() == gltf::mesh::Mode::Points;
            if prim.mode() != gltf::mesh::Mode::Triangles && !is_points {
                continue;
            }
            let reader = prim.reader(|b| Some(buffers[b.index()].0.as_slice()));
            let Some(positions) = reader.read_positions() else { continue };
            let normals: Vec<[f32; 3]> = reader.read_normals().map(|n| n.collect()).unwrap_or_default();
            let colors: Vec<[f32; 4]> = reader.read_colors(0).map(|c| c.into_rgba_f32().collect()).unwrap_or_default();
            let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default();
            let out = if is_points { &mut points } else { &mut tri };
            out.stats.vertex_colors |= !colors.is_empty();
            let mat = prim.material();
            let key = mat.index();
            let material = *materials.entry(key).or_insert_with(|| {
                let pbr = mat.pbr_metallic_roughness();
                let texture = pbr
                    .base_color_texture()
                    .and_then(|t| images.get(t.texture().source().index()))
                    .and_then(rgba_from_gltf);
                tri.materials.push(Material { color: pbr.base_color_factor(), texture });
                tri.materials.len() - 1
            });
            let out = if is_points { &mut points } else { &mut tri };
            let base = out.vertices.len() as u32;
            for (i, p) in positions.enumerate() {
                let n = normals.get(i).map_or(Vec3::ZERO, |n| (normal_mat * Vec3::from(*n)).normalize_or_zero());
                let c = colors.get(i).copied().unwrap_or([1.0; 4]);
                out.vertices.push(ScanVertex {
                    pos: world.transform_point3(Vec3::from(p)).to_array(),
                    normal: n.to_array(),
                    color: [c[0], c[1], c[2]],
                    uv: uvs.get(i).copied().unwrap_or_default(),
                });
            }
            let end = out.vertices.len() as u32;
            if is_points {
                out.parts.push(Part { start: base, count: end - base, material });
            } else {
                let start = out.indices.len() as u32;
                match reader.read_indices() {
                    Some(idx) => out.indices.extend(idx.into_u32().map(|i| base + i)),
                    None => out.indices.extend(base..end),
                }
                let count = out.indices.len() as u32 - start;
                out.parts.push(Part { start, count: count - count % 3, material });
            }
        }
    }
    if tri.indices.is_empty() && !points.vertices.is_empty() {
        points.materials = std::mem::take(&mut tri.materials);
        return Ok(points);
    }
    // Normals the file left out are computed per vertex later.
    if tri.vertices.iter().any(|v| v.normal == [0.0; 3]) && !tri.vertices.iter().all(|v| v.normal == [0.0; 3]) {
        compute_normals(&mut tri);
    }
    Ok(tri)
}

fn load_obj(path: &Path) -> Result<ScanMesh, String> {
    let options = tobj::LoadOptions { single_index: true, triangulate: true, ignore_points: true, ignore_lines: true };
    let (models, mtl) = tobj::load_obj(path, &options).map_err(|e| e.to_string())?;
    let folder = path.parent().unwrap_or(Path::new("."));
    let mut out = ScanMesh::default();
    let mut used: HashMap<Option<usize>, usize> = HashMap::new();
    let materials = mtl.unwrap_or_default();
    for model in models {
        let m = &model.mesh;
        let material = *used.entry(m.material_id).or_insert_with(|| {
            let src = m.material_id.and_then(|i| materials.get(i));
            let d = src.and_then(|s| s.diffuse).unwrap_or([1.0; 3]);
            let texture = src
                .and_then(|s| s.diffuse_texture.as_ref())
                .and_then(|t| image::open(folder.join(t.replace('\\', "/"))).ok())
                .map(|i| i.to_rgba8());
            out.materials.push(Material { color: [d[0], d[1], d[2], 1.0], texture });
            out.materials.len() - 1
        });
        let base = out.vertices.len() as u32;
        let n = m.positions.len() / 3;
        out.stats.vertex_colors |= m.vertex_color.len() >= n * 3 && n > 0;
        for i in 0..n {
            let get3 = |v: &Vec<f32>| (v.len() >= 3 * (i + 1)).then(|| [v[3 * i], v[3 * i + 1], v[3 * i + 2]]);
            let uv = (m.texcoords.len() >= 2 * (i + 1)).then(|| [m.texcoords[2 * i], 1.0 - m.texcoords[2 * i + 1]]);
            out.vertices.push(ScanVertex {
                pos: get3(&m.positions).unwrap_or_default(),
                normal: get3(&m.normals).map(|v| Vec3::from(v).normalize_or_zero().to_array()).unwrap_or_default(),
                color: get3(&m.vertex_color).unwrap_or([1.0; 3]),
                uv: uv.unwrap_or_default(),
            });
        }
        let start = out.indices.len() as u32;
        out.indices.extend(m.indices.iter().map(|i| base + i));
        out.parts.push(Part { start, count: out.indices.len() as u32 - start, material });
    }
    if out.vertices.iter().any(|v| v.normal == [0.0; 3]) {
        compute_normals(&mut out);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str, text: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lumencast-scan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn obj_with_a_material_and_a_texture() {
        let tex = std::env::temp_dir().join(format!("lumencast-scan-{}", std::process::id())).join("wall.png");
        std::fs::create_dir_all(tex.parent().unwrap()).unwrap();
        image::RgbaImage::from_pixel(8, 4, image::Rgba([200, 100, 50, 255])).save(&tex).unwrap();
        temp("room.mtl", "newmtl wall\nKd 0.8 0.7 0.6\nmap_Kd wall.png\n");
        let obj = temp(
            "room.obj",
            "mtllib room.mtl\nv 0 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n\
             usemtl wall\nf 1/1 2/2 3/3 4/4\n",
        );
        let m = ScanMesh::load(&obj).unwrap();
        assert_eq!(m.triangle_count(), 2, "the quad is split in two");
        assert_eq!(m.stats.textures, 1);
        assert_eq!(m.materials[0].color, [0.8, 0.7, 0.6, 1.0]);
        assert_eq!(m.materials[0].texture.as_ref().unwrap().dimensions(), (8, 4));
        let (lo, hi) = m.bounds();
        assert_eq!((lo, hi), (Vec3::ZERO, Vec3::new(2.0, 1.0, 0.0)));
        assert!(m.vertices.iter().all(|v| (Vec3::from(v.normal).z.abs() - 1.0).abs() < 1e-5), "normals computed");
        assert!(m.vertices.iter().any(|v| v.uv == [1.0, 0.0]), "v flipped to texture rows (top first)");
        assert!(m.stats.describe().contains("2 triangles, 1 texture"), "{}", m.stats.describe());
    }

    #[test]
    fn unknown_formats_say_what_to_do() {
        let e = ScanMesh::load(Path::new("room.usdz")).unwrap_err();
        assert!(e.contains("GLB"), "{e}");
        assert!(ScanMesh::load(Path::new("room.fbx")).unwrap_err().contains("not supported"));
    }

    /// A grid of `n` × `n` squares (2 n² triangles) on the floor.
    pub(crate) fn grid(n: u32) -> ScanMesh {
        let mut m = ScanMesh::default();
        for j in 0..=n {
            for i in 0..=n {
                let pos = [i as f32 / n as f32 * 4.0, 0.0, j as f32 / n as f32 * 3.0];
                m.vertices.push(ScanVertex { pos, normal: [0.0, 1.0, 0.0], color: [0.5; 3], uv: [0.0; 2] });
            }
        }
        for j in 0..n {
            for i in 0..n {
                let a = j * (n + 1) + i;
                m.indices.extend([a, a + 1, a + n + 2, a, a + n + 2, a + n + 1]);
            }
        }
        m.parts.push(Part { start: 0, count: m.indices.len() as u32, material: 0 });
        m.materials.push(Material::default());
        m
    }

    #[test]
    fn decimation_keeps_the_shape_under_the_limit() {
        let mut m = grid(200);
        assert_eq!(m.triangle_count(), 80_000);
        decimate(&mut m, 5_000);
        assert!(m.triangle_count() <= 5_000 && m.triangle_count() > 1_000, "{}", m.triangle_count());
        let (lo, hi) = m.bounds();
        assert!(lo.distance(Vec3::ZERO) < 0.1 && hi.distance(Vec3::new(4.0, 0.0, 3.0)) < 0.1, "{lo} {hi}");
        assert_eq!(m.parts[0].count as usize, m.indices.len());
        assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
    }

    #[test]
    fn big_point_clouds_are_thinned() {
        let mut m = ScanMesh {
            vertices: (0..1000).map(|i| ScanVertex { pos: [i as f32, 0.0, 0.0], ..Default::default() }).collect(),
            parts: vec![Part { start: 0, count: 1000, material: 0 }],
            ..Default::default()
        };
        thin_points(&mut m, 300);
        assert!(m.vertices.len() <= 300 && m.vertices.len() >= 250, "{}", m.vertices.len());
        assert_eq!(m.parts[0].count as usize, m.vertices.len());
    }
}
