//! Reading GLB/glTF and OBJ (+ MTL) scans into a [`ScanMesh`] (PLY is in `ply`).

use super::*;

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

pub(super) fn load_gltf(path: &Path) -> Result<ScanMesh, String> {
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

pub(super) fn load_obj(path: &Path) -> Result<ScanMesh, String> {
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
