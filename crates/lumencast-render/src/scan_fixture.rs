//! A tiny stand-in for a phone scan, for tests and demos: a corner of a room (floor, main wall,
//! left wall), a box on the floor and a textured poster on the wall, written as a GLB file the
//! way scanning apps export them (metres, y up), but placed like a raw scan: turned and shifted
//! so the floor is not at y = 0 and the wall is not along x. [`room_point`] says where a room
//! point ended up in the file, so tests can click known spots.

use glam::{Mat4, Quat, Vec3};

/// Main wall width and height, floor depth, metres.
pub const WALL: (f32, f32) = (4.0, 2.6);
pub const FLOOR_DEPTH: f32 = 3.0;
/// The poster on the wall: from (x0, y0) to (x1, y1) metres, along the wall.
pub const POSTER: [f32; 4] = [1.0, 1.0, 2.2, 1.8];

/// Where the fixture's room frame sits in the file (a raw scan's own coordinates).
pub fn scan_from_room() -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(25f32.to_radians()), Vec3::new(-1.7, -1.35, -2.4))
}

/// A room point (metres, room frame) in the file's coordinates.
pub fn room_point(p: Vec3) -> Vec3 {
    scan_from_room().transform_point3(p)
}

struct Prim {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Prim {
    fn new() -> Self {
        Self { positions: Vec::new(), normals: Vec::new(), colors: Vec::new(), uvs: Vec::new(), indices: Vec::new() }
    }

    /// A quad from `c` along `u` and `v`, split into `n` × `n` cells.
    fn quad(&mut self, c: Vec3, u: Vec3, v: Vec3, color: [f32; 3], n: u32) {
        let normal = u.cross(v).normalize().to_array();
        let base = self.positions.len() as u32;
        for j in 0..=n {
            for i in 0..=n {
                let (a, b) = (i as f32 / n as f32, j as f32 / n as f32);
                self.positions.push((c + u * a + v * b).to_array());
                self.normals.push(normal);
                self.colors.push([color[0], color[1], color[2], 1.0]);
                self.uvs.push([a, 1.0 - b]);
            }
        }
        for j in 0..n {
            for i in 0..n {
                let k = base + j * (n + 1) + i;
                self.indices.extend([k, k + 1, k + n + 2, k, k + n + 2, k + n + 1]);
            }
        }
    }
}

/// The poster's picture: colour bands with a white arrow pointing up (64 × 32).
fn poster_png() -> Vec<u8> {
    let img = image::RgbaImage::from_fn(64, 32, |x, y| {
        let arrow = (x as i32 - 32).abs() < (y as i32 - 4) / 2 && y < 28 && y > 4;
        if arrow {
            image::Rgba([250, 250, 250, 255])
        } else {
            let bands = [[230, 70, 50], [240, 190, 20], [40, 170, 90], [30, 110, 220]];
            let c = bands[(x / 16) as usize];
            image::Rgba([c[0], c[1], c[2], 255])
        }
    });
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode the poster");
    out
}

/// The fixture as GLB bytes.
pub fn room_glb() -> Vec<u8> {
    let (w, h) = WALL;
    let mut shell = Prim::new();
    shell.quad(Vec3::ZERO, Vec3::Z * FLOOR_DEPTH, Vec3::X * w, [0.42, 0.38, 0.34], 8);
    shell.quad(Vec3::ZERO, Vec3::X * w, Vec3::Y * h, [0.86, 0.84, 0.8], 8);
    shell.quad(Vec3::ZERO, Vec3::Y * h, Vec3::Z * FLOOR_DEPTH, [0.78, 0.8, 0.84], 6);
    let (bx, bz, s, bh) = (2.8, 1.0, 0.6, 0.8);
    let b = Vec3::new(bx, 0.0, bz);
    shell.quad(b + Vec3::Z * s, Vec3::X * s, Vec3::Y * bh, [0.2, 0.35, 0.8], 2);
    shell.quad(b + Vec3::X * s, Vec3::NEG_Z * s, Vec3::Y * bh, [0.2, 0.35, 0.8], 2);
    shell.quad(b + Vec3::Y * bh + Vec3::Z * s, Vec3::X * s, Vec3::NEG_Z * s, [0.25, 0.4, 0.85], 2);
    shell.quad(b, Vec3::Z * s, Vec3::Y * bh, [0.2, 0.35, 0.8], 2);
    let mut poster = Prim::new();
    let [x0, y0, x1, y1] = POSTER;
    poster.quad(Vec3::new(x0, y0, 0.01), Vec3::X * (x1 - x0), Vec3::Y * (y1 - y0), [1.0; 3], 1);

    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<String> = Vec::new();
    let mut accessors: Vec<String> = Vec::new();
    let mut push = |bytes: &[u8], target: Option<u32>| -> usize {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        let target = target.map_or(String::new(), |t| format!(",\"target\":{t}"));
        views.push(format!("{{\"buffer\":0,\"byteOffset\":{offset},\"byteLength\":{}{target}}}", bytes.len()));
        views.len() - 1
    };
    let mut prims = Vec::new();
    for (prim, material) in [(&shell, 0), (&poster, 1)] {
        let f = |v: &[f32]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
        let flat3: Vec<f32> = prim.positions.iter().flatten().copied().collect();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &prim.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let n = prim.positions.len();
        let mut acc = |view: usize, count: usize, kind: &str, comp: u32, extra: String| {
            accessors.push(format!(
                "{{\"bufferView\":{view},\"componentType\":{comp},\"count\":{count},\"type\":\"{kind}\"{extra}}}"
            ));
            accessors.len() - 1
        };
        let pos_view = push(&f(&flat3), Some(34962));
        let pos = acc(pos_view, n, "VEC3", 5126, format!(",\"min\":{lo:?},\"max\":{hi:?}"));
        let nrm_view = push(&f(&prim.normals.iter().flatten().copied().collect::<Vec<_>>()), Some(34962));
        let nrm = acc(nrm_view, n, "VEC3", 5126, String::new());
        let col_view = push(&f(&prim.colors.iter().flatten().copied().collect::<Vec<_>>()), Some(34962));
        let col = acc(col_view, n, "VEC4", 5126, String::new());
        let uv_view = push(&f(&prim.uvs.iter().flatten().copied().collect::<Vec<_>>()), Some(34962));
        let uv = acc(uv_view, n, "VEC2", 5126, String::new());
        let idx_bytes: Vec<u8> = prim.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let idx_view = push(&idx_bytes, Some(34963));
        let idx = acc(idx_view, prim.indices.len(), "SCALAR", 5125, String::new());
        prims.push(format!(
            "{{\"attributes\":{{\"POSITION\":{pos},\"NORMAL\":{nrm},\"COLOR_0\":{col},\"TEXCOORD_0\":{uv}}},\
             \"indices\":{idx},\"material\":{material}}}"
        ));
    }
    let image_view = push(&poster_png(), None);
    let m = scan_from_room();
    let (_, rotation, translation) = m.to_scale_rotation_translation();
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"lumencast scan fixture\"}},\"scene\":0,\
         \"scenes\":[{{\"nodes\":[0]}}],\
         \"nodes\":[{{\"mesh\":0,\"rotation\":{:?},\"translation\":{:?}}}],\
         \"meshes\":[{{\"primitives\":[{}]}}],\
         \"materials\":[{{\"pbrMetallicRoughness\":{{\"baseColorFactor\":[1,1,1,1]}}}},\
         {{\"pbrMetallicRoughness\":{{\"baseColorTexture\":{{\"index\":0}}}}}}],\
         \"textures\":[{{\"source\":0,\"sampler\":0}}],\"samplers\":[{{}}],\
         \"images\":[{{\"bufferView\":{image_view},\"mimeType\":\"image/png\"}}],\
         \"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        rotation.to_array(),
        translation.to_array(),
        prims.join(","),
        accessors.join(","),
        views.join(","),
        bin.len().next_multiple_of(4),
    );
    let mut json = json.into_bytes();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(&json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(&bin);
    out
}

/// Writes the fixture to `path`.
pub fn write_room_glb(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::write(path, room_glb())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::ScanMesh;

    #[test]
    fn the_fixture_loads_as_a_textured_scan() {
        let path = std::env::temp_dir().join(format!("lumencast-fixture-{}.glb", std::process::id()));
        write_room_glb(&path).unwrap();
        let m = ScanMesh::load(&path).unwrap();
        assert_eq!(m.stats.textures, 1, "{}", m.stats.describe());
        assert!(m.stats.vertex_colors);
        assert!(m.triangle_count() > 300, "{}", m.triangle_count());
        let (lo, _) = m.bounds();
        assert!((lo.y - -1.35).abs() < 1e-3, "the floor is where a raw scan has it: {lo}");
        let corner = room_point(Vec3::new(WALL.0, 0.0, 0.0));
        assert!(m.vertices.iter().any(|v| Vec3::from(v.pos).distance(corner) < 1e-4), "the wall's right end");
        std::fs::remove_file(path).ok();
    }
}
