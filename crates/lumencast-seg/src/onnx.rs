//! Edits ONNX models in memory, without an ONNX library (the same approach as
//! `lumencast-pose`'s `split.rs`): gives graph inputs fixed shapes, turns an input into a
//! constant, and drops outputs.
//!
//! Why: CoreML only runs layers whose shapes are known when the model is compiled. The RVM
//! export has symbolic sizes on every input, all named `height` / `width` (so ONNX Runtime's
//! dimension overrides cannot tell the picture from the recurrent states apart), and takes its
//! downsample ratio as an input tensor, so the size of every inner layer depends on a runtime
//! value. With fixed shapes and a constant ratio, ONNX Runtime folds all of that away and the
//! whole network runs on CoreML.
//!
//! Only the few protobuf fields needed are understood; everything else is copied byte for byte.

/// Wire-format field: its number, its payload (length-delimited and fixed fields) or value
/// (varints), and the whole field including its key, for copying it unchanged.
struct Field<'a> {
    number: u64,
    bytes: &'a [u8],
    value: u64,
    raw: &'a [u8],
}

fn varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *buf.get(*pos)?;
        *pos += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn fields(buf: &[u8]) -> Result<Vec<Field<'_>>, String> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < buf.len() {
        let start = pos;
        let key = varint(buf, &mut pos).ok_or("truncated field key")?;
        let (number, wire) = (key >> 3, key & 7);
        let (mut bytes, mut value) = (&buf[0..0], 0);
        match wire {
            0 => value = varint(buf, &mut pos).ok_or("truncated varint")?,
            1 | 5 => {
                let n = if wire == 1 { 8 } else { 4 };
                bytes = buf.get(pos..pos + n).ok_or("truncated fixed field")?;
                pos += n;
            }
            2 => {
                let len = varint(buf, &mut pos).ok_or("truncated length")? as usize;
                bytes = buf.get(pos..pos.checked_add(len).ok_or("bad length")?).ok_or("truncated field")?;
                pos += len;
            }
            w => return Err(format!("unsupported wire type {w}")),
        }
        out.push(Field { number, bytes, value, raw: &buf[start..pos] });
    }
    Ok(out)
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_bytes(out: &mut Vec<u8>, number: u64, payload: &[u8]) {
    put_varint(out, (number << 3) | 2);
    put_varint(out, payload.len() as u64);
    out.extend_from_slice(payload);
}

fn put_value(out: &mut Vec<u8>, number: u64, v: u64) {
    put_varint(out, number << 3);
    put_varint(out, v);
}

/// One dimension of a graph input: a size, a symbol, or unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Dim {
    Fixed(i64),
    Symbol(String),
    Unknown,
}

/// A graph input as declared in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Input {
    pub name: String,
    /// ONNX `TensorProto.DataType`: 1 = float, 10 = float16.
    pub elem_type: u64,
    pub dims: Vec<Dim>,
}

pub(crate) const FLOAT: u64 = 1;
pub(crate) const FLOAT16: u64 = 10;

fn graph(model: &[u8]) -> Result<(Vec<Field<'_>>, &[u8]), String> {
    let top = fields(model)?;
    let g = top.iter().find(|f| f.number == 7).ok_or("no graph in the model")?.bytes;
    Ok((top, g))
}

fn parse_input(msg: &[u8]) -> Result<Input, String> {
    let mut input = Input { name: String::new(), elem_type: 0, dims: Vec::new() };
    for f in fields(msg)? {
        match f.number {
            1 => input.name = String::from_utf8(f.bytes.to_vec()).map_err(|_| "invalid UTF-8 name")?,
            2 => {
                let tensor = fields(f.bytes)?.into_iter().find(|t| t.number == 1).ok_or("input is not a tensor")?;
                for t in fields(tensor.bytes)? {
                    match t.number {
                        1 => input.elem_type = t.value,
                        2 => {
                            for d in fields(t.bytes)?.into_iter().filter(|d| d.number == 1) {
                                let mut dim = Dim::Unknown;
                                for v in fields(d.bytes)? {
                                    match v.number {
                                        1 => dim = Dim::Fixed(v.value as i64),
                                        2 => dim = Dim::Symbol(String::from_utf8_lossy(v.bytes).into_owned()),
                                        _ => {}
                                    }
                                }
                                input.dims.push(dim);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(input)
}

/// The graph inputs, in order (initializers listed as inputs by old exporters included).
pub(crate) fn inputs(model: &[u8]) -> Result<Vec<Input>, String> {
    let (_, g) = graph(model)?;
    fields(g)?.iter().filter(|f| f.number == 11).map(|f| parse_input(f.bytes)).collect()
}

/// `ValueInfoProto { name, type: { tensor_type: { elem_type, shape: dims } } }`.
fn value_info(name: &str, elem_type: u64, dims: &[i64]) -> Vec<u8> {
    let mut shape = Vec::new();
    for &d in dims {
        let mut dim = Vec::new();
        put_value(&mut dim, 1, d as u64);
        put_bytes(&mut shape, 1, &dim);
    }
    let mut tensor = Vec::new();
    put_value(&mut tensor, 1, elem_type);
    put_bytes(&mut tensor, 2, &shape);
    let mut type_proto = Vec::new();
    put_bytes(&mut type_proto, 1, &tensor);
    let mut v = Vec::new();
    put_bytes(&mut v, 1, name.as_bytes());
    put_bytes(&mut v, 2, &type_proto);
    v
}

/// A `Constant` node producing a float tensor of shape `[values.len()]`.
fn constant_node(output: &str, values: &[f32]) -> Vec<u8> {
    let mut tensor = Vec::new();
    put_value(&mut tensor, 1, values.len() as u64); // dims
    put_value(&mut tensor, 2, FLOAT); // data_type
    let raw: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    put_bytes(&mut tensor, 9, &raw); // raw_data
    let mut attr = Vec::new();
    put_bytes(&mut attr, 1, b"value");
    put_bytes(&mut attr, 5, &tensor); // t
    put_value(&mut attr, 20, 4); // type = TENSOR
    let mut node = Vec::new();
    put_bytes(&mut node, 2, output.as_bytes());
    put_bytes(&mut node, 3, format!("lumencast_const_{output}").as_bytes());
    put_bytes(&mut node, 4, b"Constant");
    put_bytes(&mut node, 5, &attr);
    node
}

/// What to change in a model.
#[derive(Clone, Debug, Default)]
pub(crate) struct Patch {
    /// Graph inputs that get these fixed dimensions (their element type is kept).
    pub shapes: Vec<(String, Vec<i64>)>,
    /// Graph inputs that become constant float tensors.
    pub constants: Vec<(String, Vec<f32>)>,
    /// Graph outputs to drop.
    pub drop_outputs: Vec<String>,
}

/// Applies `patch`. Every input and output it names must exist.
pub(crate) fn apply(model: &[u8], patch: &Patch) -> Result<Vec<u8>, String> {
    let (top, g) = graph(model)?;
    let graph_fields = fields(g)?;
    let mut seen = Vec::new();
    let mut out_graph = Vec::with_capacity(g.len() + 256);
    for (name, values) in &patch.constants {
        put_bytes(&mut out_graph, 1, &constant_node(name, values));
    }
    for f in &graph_fields {
        match f.number {
            11 => {
                let input = parse_input(f.bytes)?;
                if patch.constants.iter().any(|(n, _)| *n == input.name) {
                    seen.push(input.name);
                } else if let Some((_, dims)) = patch.shapes.iter().find(|(n, _)| *n == input.name) {
                    if dims.len() != input.dims.len() {
                        return Err(format!(
                            "'{}' has {} dimensions, not {}",
                            input.name,
                            input.dims.len(),
                            dims.len()
                        ));
                    }
                    put_bytes(&mut out_graph, 11, &value_info(&input.name, input.elem_type, dims));
                    seen.push(input.name);
                } else {
                    out_graph.extend_from_slice(f.raw);
                }
            }
            12 => {
                let name = parse_input(f.bytes).map(|i| i.name).unwrap_or_default();
                if patch.drop_outputs.contains(&name) {
                    seen.push(name);
                } else {
                    out_graph.extend_from_slice(f.raw);
                }
            }
            _ => out_graph.extend_from_slice(f.raw),
        }
    }
    let wanted = patch.shapes.iter().map(|(n, _)| n).chain(patch.constants.iter().map(|(n, _)| n));
    if let Some(missing) = wanted.chain(&patch.drop_outputs).find(|n| !seen.contains(n)) {
        return Err(format!("the model has no input or output named '{missing}'"));
    }
    let mut m = Vec::with_capacity(model.len() + 256);
    for f in &top {
        if f.number == 7 {
            put_bytes(&mut m, 7, &out_graph);
        } else {
            m.extend_from_slice(f.raw);
        }
    }
    Ok(m)
}

/// Adds `COREML_CACHE_KEY` metadata: a hash of the (patched) model bytes, which ONNX Runtime's CoreML
/// provider uses to name its compiled-model cache. Without it, a model loaded from memory is
/// cached under a hash of its tensor names only, so a changed input size or ratio would load a
/// stale compiled model.
pub(crate) fn with_cache_key(mut model: Vec<u8>) -> Vec<u8> {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a
    for &b in &model {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let mut entry = Vec::new();
    put_bytes(&mut entry, 1, b"COREML_CACHE_KEY");
    put_bytes(&mut entry, 2, format!("lumencastseg{hash:016x}").as_bytes());
    put_bytes(&mut model, 14, &entry); // ModelProto.metadata_props
    model
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbolic_input(name: &str, elem_type: u64, dims: &[&str]) -> Vec<u8> {
        let mut shape = Vec::new();
        for d in dims {
            let mut dim = Vec::new();
            put_bytes(&mut dim, 2, d.as_bytes());
            put_bytes(&mut shape, 1, &dim);
        }
        let mut tensor = Vec::new();
        put_value(&mut tensor, 1, elem_type);
        put_bytes(&mut tensor, 2, &shape);
        let mut ty = Vec::new();
        put_bytes(&mut ty, 1, &tensor);
        let mut v = Vec::new();
        put_bytes(&mut v, 1, name.as_bytes());
        put_bytes(&mut v, 2, &ty);
        v
    }

    fn model() -> Vec<u8> {
        let mut g = Vec::new();
        let mut node = Vec::new();
        put_bytes(&mut node, 1, b"src");
        put_bytes(&mut node, 2, b"pha");
        put_bytes(&mut node, 4, b"Identity");
        put_bytes(&mut g, 1, &node);
        put_bytes(&mut g, 11, &symbolic_input("src", FLOAT16, &["batch", "c", "height", "width"]));
        put_bytes(&mut g, 11, &symbolic_input("ratio", FLOAT, &[""]));
        put_bytes(&mut g, 12, &symbolic_input("pha", FLOAT16, &["batch", "c", "height", "width"]));
        put_bytes(&mut g, 12, &symbolic_input("fgr", FLOAT16, &["batch", "c", "height", "width"]));
        let mut m = vec![0x08, 0x08]; // ir_version 8
        put_bytes(&mut m, 7, &g);
        m
    }

    #[test]
    fn reads_inputs_and_fixes_shapes_constants_and_outputs() {
        let m = model();
        let ins = inputs(&m).unwrap();
        assert_eq!(ins.len(), 2);
        assert_eq!((ins[0].name.as_str(), ins[0].elem_type), ("src", FLOAT16));
        assert_eq!(ins[0].dims[2], Dim::Symbol("height".into()));
        let patch = Patch {
            shapes: vec![("src".into(), vec![1, 3, 360, 640])],
            constants: vec![("ratio".into(), vec![0.5])],
            drop_outputs: vec!["fgr".into()],
        };
        let p = apply(&m, &patch).unwrap();
        assert_eq!(&p[..2], &[0x08, 0x08], "other fields are kept");
        let ins = inputs(&p).unwrap();
        assert_eq!(ins.len(), 1, "the ratio is no longer an input");
        assert_eq!(ins[0].elem_type, FLOAT16, "the element type is kept");
        assert_eq!(ins[0].dims, vec![Dim::Fixed(1), Dim::Fixed(3), Dim::Fixed(360), Dim::Fixed(640)]);
        let (_, g) = graph(&p).unwrap();
        let g = fields(g).unwrap();
        let outs: Vec<String> =
            g.iter().filter(|f| f.number == 12).map(|f| parse_input(f.bytes).unwrap().name).collect();
        assert_eq!(outs, vec!["pha"]);
        let nodes: Vec<&Field<'_>> = g.iter().filter(|f| f.number == 1).collect();
        assert_eq!(nodes.len(), 2, "a Constant node was added");
        let ops: Vec<Vec<u8>> = nodes
            .iter()
            .map(|n| fields(n.bytes).unwrap().into_iter().find(|f| f.number == 4).unwrap().bytes.to_vec())
            .collect();
        assert_eq!(ops[0], b"Constant");
    }

    #[test]
    fn the_cache_key_follows_the_model_bytes() {
        let a = with_cache_key(model());
        let top = fields(&a).unwrap();
        let entry = top.iter().find(|f| f.number == 14).expect("metadata");
        let kv = fields(entry.bytes).unwrap();
        assert_eq!(kv[0].bytes, b"COREML_CACHE_KEY");
        let key = std::str::from_utf8(kv[1].bytes).unwrap();
        assert!(key.len() < 64 && key.chars().all(|c| c.is_ascii_alphanumeric()), "{key}");
        let p = Patch { shapes: vec![("src".into(), vec![1, 3, 10, 10])], ..Default::default() };
        let b = with_cache_key(apply(&model(), &p).unwrap());
        assert_ne!(fields(&b).unwrap().iter().find(|f| f.number == 14).unwrap().bytes, entry.bytes);
        assert_eq!(inputs(&a).unwrap(), inputs(&model()).unwrap(), "the graph is untouched");
    }

    #[test]
    fn unknown_names_and_garbage_are_errors() {
        let m = model();
        let p = Patch { drop_outputs: vec!["nope".into()], ..Default::default() };
        assert!(apply(&m, &p).unwrap_err().contains("nope"));
        let p = Patch { shapes: vec![("src".into(), vec![1, 3])], ..Default::default() };
        assert!(apply(&m, &p).unwrap_err().contains("dimensions"));
        assert!(inputs(&[0xff]).is_err());
        assert!(apply(&[0x0a], &Patch::default()).is_err());
    }
}
