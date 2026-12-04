//! A small PLY reader for scans: ASCII and binary (little or big endian), meshes (faces of any
//! size, split into triangles) and point clouds, with vertex normals, colours (bytes or floats)
//! and texture coordinates (`s t`, `u v` or `texture_u texture_v`, with the texture named by a
//! `comment TextureFile …` line, as MeshLab writes it). Other elements are skipped.

use std::path::Path;

use crate::scan::{Material, Part, ScanMesh, ScanVertex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Ty {
    fn parse(s: &str) -> Option<Ty> {
        Some(match s {
            "char" | "int8" => Ty::I8,
            "uchar" | "uint8" => Ty::U8,
            "short" | "int16" => Ty::I16,
            "ushort" | "uint16" => Ty::U16,
            "int" | "int32" => Ty::I32,
            "uint" | "uint32" => Ty::U32,
            "float" | "float32" => Ty::F32,
            "double" | "float64" => Ty::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Ty::I8 | Ty::U8 => 1,
            Ty::I16 | Ty::U16 => 2,
            Ty::I32 | Ty::U32 | Ty::F32 => 4,
            Ty::F64 => 8,
        }
    }
}

#[derive(Clone, Debug)]
enum Prop {
    Scalar { name: String, ty: Ty },
    List { name: String, count: Ty, item: Ty },
}

impl Prop {
    fn name(&self) -> &str {
        match self {
            Prop::Scalar { name, .. } | Prop::List { name, .. } => name,
        }
    }
}

#[derive(Clone, Debug)]
struct Element {
    name: String,
    count: usize,
    props: Vec<Prop>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Ascii,
    Little,
    Big,
}

/// Reads values one by one from the body.
struct Body<'a> {
    bytes: &'a [u8],
    at: usize,
    format: Format,
}

impl Body<'_> {
    fn value(&mut self, ty: Ty) -> Result<f64, String> {
        let short = || "the file is cut short".to_string();
        if self.format == Format::Ascii {
            while self.bytes.get(self.at).is_some_and(|b| b.is_ascii_whitespace()) {
                self.at += 1;
            }
            let start = self.at;
            while self.bytes.get(self.at).is_some_and(|b| !b.is_ascii_whitespace()) {
                self.at += 1;
            }
            let word = std::str::from_utf8(&self.bytes[start..self.at]).map_err(|_| "not a number".to_string())?;
            if word.is_empty() {
                return Err(short());
            }
            return word.parse::<f64>().map_err(|_| format!("'{word}' is not a number"));
        }
        let n = ty.size();
        let raw = self.bytes.get(self.at..self.at + n).ok_or_else(short)?;
        self.at += n;
        let mut b = [0u8; 8];
        b[..n].copy_from_slice(raw);
        if self.format == Format::Big {
            b[..n].reverse();
        }
        Ok(match ty {
            Ty::I8 => b[0] as i8 as f64,
            Ty::U8 => b[0] as f64,
            Ty::I16 => i16::from_le_bytes([b[0], b[1]]) as f64,
            Ty::U16 => u16::from_le_bytes([b[0], b[1]]) as f64,
            Ty::I32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            Ty::U32 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            Ty::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            Ty::F64 => f64::from_le_bytes(b),
        })
    }
}

/// The header: format, elements and the texture file named in a comment.
fn header(text: &str) -> Result<(Format, Vec<Element>, Option<String>), String> {
    let mut lines = text.lines().map(str::trim);
    if lines.next() != Some("ply") {
        return Err("not a PLY file".into());
    }
    let (mut format, mut elements, mut texture) = (None, Vec::<Element>::new(), None);
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["format", f, ..] => {
                format = Some(match *f {
                    "ascii" => Format::Ascii,
                    "binary_little_endian" => Format::Little,
                    "binary_big_endian" => Format::Big,
                    other => return Err(format!("unknown PLY format '{other}'")),
                })
            }
            ["comment", key, rest @ ..] if key.eq_ignore_ascii_case("texturefile") && !rest.is_empty() => {
                texture = Some(rest.join(" "));
            }
            ["element", name, count] => elements.push(Element {
                name: name.to_string(),
                count: count.parse().map_err(|_| format!("bad element count '{count}'"))?,
                props: Vec::new(),
            }),
            ["property", "list", count, item, name] => {
                let e = elements.last_mut().ok_or("a property before any element")?;
                let ty = |s: &str| Ty::parse(s).ok_or_else(|| format!("unknown PLY type '{s}'"));
                e.props.push(Prop::List { name: name.to_string(), count: ty(count)?, item: ty(item)? });
            }
            ["property", ty, name] => {
                let e = elements.last_mut().ok_or("a property before any element")?;
                let ty = Ty::parse(ty).ok_or_else(|| format!("unknown PLY type '{ty}'"))?;
                e.props.push(Prop::Scalar { name: name.to_string(), ty });
            }
            ["end_header"] => break,
            _ => {}
        }
    }
    Ok((format.ok_or("the PLY header has no format line")?, elements, texture))
}

/// Reads a PLY file. `folder` is where a texture named in the header is looked for.
pub fn parse(bytes: &[u8], folder: Option<&Path>) -> Result<ScanMesh, String> {
    let end = bytes.windows(10).position(|w| w == b"end_header").ok_or("the PLY header has no end_header")?;
    let body_start = bytes[end..].iter().position(|b| *b == b'\n').map_or(bytes.len(), |i| end + i + 1);
    let text = std::str::from_utf8(&bytes[..body_start]).map_err(|_| "the PLY header is not text".to_string())?;
    let (format, elements, texture) = header(text)?;
    let mut body = Body { bytes: &bytes[body_start..], at: 0, format };
    let mut mesh = ScanMesh::default();
    let mut has_uv = false;
    for e in &elements {
        // A count larger than the bytes left could ever hold is a broken file, not an allocation.
        let least: usize = e.props.iter().map(|p| if let Prop::Scalar { ty, .. } = p { ty.size() } else { 1 }).sum();
        if e.count.saturating_mul(least.max(1)) > body.bytes.len().saturating_sub(body.at) + 1 {
            return Err(format!("the file is cut short ({} {}s announced)", e.count, e.name));
        }
        let find = |names: &[&str]| e.props.iter().position(|p| names.contains(&p.name()));
        let (x, y, z) = (find(&["x"]), find(&["y"]), find(&["z"]));
        let (nx, ny, nz) = (find(&["nx"]), find(&["ny"]), find(&["nz"]));
        let (r, g, b) = (
            find(&["red", "r", "diffuse_red"]),
            find(&["green", "g", "diffuse_green"]),
            find(&["blue", "b", "diffuse_blue"]),
        );
        let (u, v) = (find(&["s", "u", "texture_u", "texture_s"]), find(&["t", "v", "texture_v", "texture_t"]));
        let faces = find(&["vertex_indices", "vertex_index"]);
        let vertex = e.name == "vertex";
        if vertex {
            mesh.vertices.reserve(e.count);
            mesh.stats.vertex_colors = r.is_some();
            has_uv = u.is_some() && v.is_some();
        }
        let mut row: Vec<f64> = Vec::with_capacity(e.props.len());
        let mut list: Vec<f64> = Vec::new();
        for _ in 0..e.count {
            row.clear();
            for (i, p) in e.props.iter().enumerate() {
                match p {
                    Prop::Scalar { ty, .. } => row.push(body.value(*ty)?),
                    Prop::List { count, item, .. } => {
                        let n = body.value(*count)? as usize;
                        list.clear();
                        for _ in 0..n {
                            list.push(body.value(*item)?);
                        }
                        row.push(0.0);
                        if e.name == "face" && Some(i) == faces {
                            for k in 1..list.len().saturating_sub(1) {
                                mesh.indices.extend([list[0], list[k], list[k + 1]].map(|i| i as u32));
                            }
                        }
                    }
                }
            }
            if vertex {
                let at = |i: Option<usize>| i.map_or(0.0, |i| row[i] as f32);
                let colour = |i: Option<usize>, ty: Option<Ty>| {
                    let c = at(i);
                    match (i, ty) {
                        (None, _) => 1.0,
                        (_, Some(Ty::F32 | Ty::F64)) if c <= 1.0 => c,
                        _ => c / 255.0,
                    }
                };
                let ty_of = |i: Option<usize>| {
                    i.and_then(|i| if let Prop::Scalar { ty, .. } = &e.props[i] { Some(*ty) } else { None })
                };
                mesh.vertices.push(ScanVertex {
                    pos: [at(x), at(y), at(z)],
                    normal: [at(nx), at(ny), at(nz)],
                    color: [colour(r, ty_of(r)), colour(g, ty_of(g)), colour(b, ty_of(b))],
                    uv: [at(u), 1.0 - at(v)],
                });
            }
        }
    }
    let n = mesh.vertices.len() as u32;
    if mesh.indices.iter().any(|i| *i >= n) {
        return Err("a face uses a vertex that does not exist".into());
    }
    let texture = texture
        .filter(|_| has_uv && !mesh.indices.is_empty())
        .and_then(|t| image::open(folder.unwrap_or(Path::new(".")).join(t)).ok())
        .map(|i| i.to_rgba8());
    mesh.materials.push(Material { color: [1.0; 4], texture });
    let total = if mesh.indices.is_empty() { mesh.vertices.len() } else { mesh.indices.len() };
    mesh.parts.push(Part { start: 0, count: total as u32, material: 0 });
    if !mesh.indices.is_empty() && mesh.vertices.iter().all(|v| v.normal == [0.0; 3]) {
        crate::scan::compute_normals(&mut mesh);
    }
    Ok(mesh)
}

pub fn load(path: &Path) -> Result<ScanMesh, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    parse(&bytes, path.parent())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASCII_MESH: &str = "ply\nformat ascii 1.0\ncomment made by hand\nelement vertex 4\n\
        property float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\n\
        property uchar blue\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n\
        0 0 0 255 0 0\n1 0 0 0 255 0\n1 1 0 0 0 255\n0 1 0 255 255 255\n4 0 1 2 3\n";

    #[test]
    fn ascii_quad_with_vertex_colours() {
        let m = parse(ASCII_MESH.as_bytes(), None).unwrap();
        assert_eq!(m.vertices.len(), 4);
        assert_eq!(m.indices, vec![0, 1, 2, 0, 2, 3], "the quad is a fan of two triangles");
        assert_eq!(m.vertices[1].color, [0.0, 1.0, 0.0]);
        assert!(m.stats.vertex_colors);
        assert!((m.vertices[0].normal[2].abs() - 1.0).abs() < 1e-6, "normals computed from the faces");
    }

    /// A binary point cloud like Polycam's: float xyz and byte colours, little or big endian,
    /// with an extra element that is skipped.
    fn binary_cloud(big: bool) -> Vec<u8> {
        let fmt = if big { "binary_big_endian" } else { "binary_little_endian" };
        let mut out = format!(
            "ply\nformat {fmt} 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\n\
             property uchar red\nproperty uchar green\nproperty uchar blue\nelement camera 1\n\
             property list uchar float view\nend_header\n"
        )
        .into_bytes();
        for (i, p) in [[0.5f32, 1.0, -2.0], [1.5, 0.25, 3.0], [-1.0, 2.0, 0.0]].iter().enumerate() {
            for v in p {
                out.extend(if big { v.to_be_bytes() } else { v.to_le_bytes() });
            }
            out.extend([10 * i as u8, 20, 30]);
        }
        out.push(2);
        for v in [7.0f32, 8.0] {
            out.extend(if big { v.to_be_bytes() } else { v.to_le_bytes() });
        }
        out
    }

    #[test]
    fn binary_point_clouds_in_both_byte_orders() {
        for big in [false, true] {
            let m = parse(&binary_cloud(big), None).unwrap();
            assert!(m.indices.is_empty(), "a point cloud");
            assert_eq!(m.vertices.len(), 3);
            assert_eq!(m.vertices[1].pos, [1.5, 0.25, 3.0]);
            assert_eq!(m.vertices[2].color, [20.0 / 255.0, 20.0 / 255.0, 30.0 / 255.0]);
            assert_eq!(m.parts[0].count, 3);
        }
    }

    #[test]
    fn broken_files_are_refused() {
        assert!(parse(b"not a ply", None).is_err());
        let full = binary_cloud(false);
        assert!(parse(&full[..full.len() - 10], None).unwrap_err().contains("cut short"));
        let huge = "ply\nformat binary_little_endian 1.0\nelement vertex 4000000000\nproperty float x\nend_header\n";
        assert!(parse(huge.as_bytes(), None).unwrap_err().contains("cut short"), "no giant allocation");
        let bad_index = ASCII_MESH.replace("4 0 1 2 3", "3 0 1 9");
        assert!(parse(bad_index.as_bytes(), None).unwrap_err().contains("does not exist"));
    }
}
