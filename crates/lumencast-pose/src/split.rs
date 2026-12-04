//! Edits ONNX models in memory, without an ONNX library: splits a model in two at chosen
//! tensors ([`split_after_convs`]) and sets its NMS thresholds ([`patch_nms`]).
//!
//! Why: the OpenMMLab RTMO exports end in non-maximum suppression and per-person keypoint
//! decoding, whose tensor sizes depend on how many people were found. CoreML cannot run those
//! (it fails outright on a picture with nobody in it) and splits the model into many small
//! pieces around them. Cut at the head's last convolutions, the network part has static shapes
//! only and runs entirely on CoreML; the small dynamic tail runs on the CPU.
//!
//! Only the few protobuf fields needed are understood; everything else is copied byte for
//! byte. Nodes keep their original (topological) order. Constant nodes needed by both parts are
//! copied into both.

use std::collections::{HashMap, HashSet};

/// Wire-format field: its number and payload (empty for varints, which are skipped); `raw` is
/// the whole field including its key, for copying it unchanged.
struct Field<'a> {
    number: u64,
    bytes: &'a [u8],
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
        let mut bytes = &buf[0..0];
        match wire {
            0 => {
                varint(buf, &mut pos).ok_or("truncated varint")?;
            }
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
        out.push(Field { number, bytes, raw: &buf[start..pos] });
    }
    Ok(out)
}

fn string(f: &Field<'_>) -> Result<String, String> {
    String::from_utf8(f.bytes.to_vec()).map_err(|_| "invalid UTF-8 name".to_string())
}

/// The value of string field `number` in a message.
fn name_of(msg: &[u8], number: u64) -> Result<String, String> {
    for f in fields(msg)? {
        if f.number == number {
            return string(&f);
        }
    }
    Ok(String::new())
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

/// `ValueInfoProto { name, type: TypeProto { tensor_type: { elem_type: FLOAT } } }`, shape
/// left unknown.
fn float_value_info(name: &str) -> Vec<u8> {
    let tensor_type = [0x08, 0x01]; // elem_type (1) = FLOAT (1)
    let mut type_proto = Vec::new();
    put_bytes(&mut type_proto, 1, &tensor_type);
    let mut v = Vec::new();
    put_bytes(&mut v, 1, name.as_bytes());
    put_bytes(&mut v, 2, &type_proto);
    v
}

struct Node<'a> {
    raw: &'a [u8],
    name: String,
    op: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    /// For finding the cut: names of the node's inputs that are initializers.
    weights: Vec<String>,
}

impl<'a> Node<'a> {
    fn parse(f: &Field<'a>) -> Result<Self, String> {
        let mut n = Node {
            raw: f.raw,
            name: String::new(),
            op: String::new(),
            inputs: vec![],
            outputs: vec![],
            weights: vec![],
        };
        for nf in fields(f.bytes)? {
            match nf.number {
                1 => n.inputs.push(string(&nf)?),
                2 => n.outputs.push(string(&nf)?),
                3 => n.name = string(&nf)?,
                4 => n.op = string(&nf)?,
                _ => {}
            }
        }
        Ok(n)
    }
}

/// A `Constant` node (as a `GraphProto.node` field) producing a float tensor of shape `[1]`.
fn constant_node(name: &str, output: &str, value: f32) -> Vec<u8> {
    let mut tensor = Vec::new();
    put_varint(&mut tensor, 1 << 3); // dims (1) = [1]
    put_varint(&mut tensor, 1);
    put_varint(&mut tensor, 2 << 3); // data_type (2) = FLOAT (1)
    put_varint(&mut tensor, 1);
    put_bytes(&mut tensor, 9, &value.to_le_bytes()); // raw_data (9)
    let mut attr = Vec::new();
    put_bytes(&mut attr, 1, b"value");
    put_bytes(&mut attr, 5, &tensor); // t (5)
    put_varint(&mut attr, 20 << 3); // type (20) = TENSOR (4)
    put_varint(&mut attr, 4);
    let mut node = Vec::new();
    put_bytes(&mut node, 2, output.as_bytes());
    put_bytes(&mut node, 3, name.as_bytes());
    put_bytes(&mut node, 4, b"Constant");
    put_bytes(&mut node, 5, &attr);
    let mut field = Vec::new();
    put_bytes(&mut field, 1, &node);
    field
}

/// Sets the IoU and score thresholds of the model's `NonMaxSuppression` nodes (inputs 3 and 4,
/// which must come from `Constant` nodes). The OpenMMLab RTMO exports bake in a score threshold
/// of 0.05 and decode keypoints for every box above it, which costs CPU time for boxes that are
/// dropped afterwards anyway.
pub(crate) fn patch_nms(model: &[u8], iou: f32, score: f32) -> Result<Vec<u8>, String> {
    let top = fields(model)?;
    let graph_field = top.iter().find(|f| f.number == 7).ok_or("no graph in the model")?;
    let graph = fields(graph_field.bytes)?;
    let nodes: Vec<(usize, Node<'_>)> = graph
        .iter()
        .enumerate()
        .filter(|(_, f)| f.number == 1)
        .map(|(i, f)| Ok((i, Node::parse(f)?)))
        .collect::<Result<_, String>>()?;
    let mut values: HashMap<&str, f32> = HashMap::new();
    for (_, n) in nodes.iter().filter(|(_, n)| n.op == "NonMaxSuppression") {
        for (input, v) in [(3, iou), (4, score)] {
            let name = n.inputs.get(input).ok_or("NonMaxSuppression without thresholds")?;
            values.insert(name.as_str(), v);
        }
    }
    if values.is_empty() {
        return Err("no NonMaxSuppression node".into());
    }
    let mut replace: HashMap<usize, Vec<u8>> = HashMap::new();
    for (&tensor, &v) in &values {
        let (i, n) = nodes
            .iter()
            .find(|(_, n)| n.outputs.iter().any(|o| o == tensor))
            .ok_or_else(|| format!("'{tensor}' is not produced by a node"))?;
        if n.op != "Constant" || !n.inputs.is_empty() {
            return Err(format!("'{tensor}' comes from a {} node, not a Constant", n.op));
        }
        replace.insert(*i, constant_node(&n.name, tensor, v));
    }
    let mut g = Vec::with_capacity(graph_field.bytes.len());
    for (i, f) in graph.iter().enumerate() {
        g.extend_from_slice(replace.get(&i).map_or(f.raw, Vec::as_slice));
    }
    let mut m = Vec::with_capacity(model.len());
    for f in &top {
        if f.number == 7 {
            put_bytes(&mut m, 7, &g);
        } else {
            m.extend_from_slice(f.raw);
        }
    }
    Ok(m)
}

/// Graph entries by name, with their raw bytes.
type Named<'a> = Vec<(String, &'a [u8])>;

/// The two halves of a split model, as serialized ONNX models.
#[derive(Debug)]
pub(crate) struct Split {
    /// From the original inputs to the cut tensors.
    pub head: Vec<u8>,
    /// From the cut tensors to the original outputs.
    pub tail: Vec<u8>,
    /// The cut tensors: outputs of `head`, inputs of `tail`, in order.
    pub cut: Vec<String>,
}

/// Splits `model` at the outputs of the convolutions whose weight name starts with
/// `weight_prefix` (for RTMO: `head.head_module.out_`).
pub(crate) fn split_after_convs(model: &[u8], weight_prefix: &str) -> Result<Split, String> {
    let top = fields(model)?;
    let graph_field = top.iter().find(|f| f.number == 7).ok_or("no graph in the model")?;
    let graph = fields(graph_field.bytes)?;

    let mut nodes = Vec::new();
    let mut initializers: Vec<(String, &[u8])> = Vec::new();
    let (mut inputs, mut outputs): (Named<'_>, Named<'_>) = (Vec::new(), Vec::new());
    let mut other: Vec<&[u8]> = Vec::new();
    for f in &graph {
        match f.number {
            1 => nodes.push(Node::parse(f)?),
            5 => initializers.push((name_of(f.bytes, 8)?, f.raw)),
            11 => inputs.push((name_of(f.bytes, 1)?, f.raw)),
            12 => outputs.push((name_of(f.bytes, 1)?, f.raw)),
            // value_info: dropped (ONNX Runtime infers shapes itself); a sparse initializer
            // would be lost, so refuse those.
            13 => {}
            15 => return Err("sparse initializers are not supported".into()),
            _ => other.push(f.raw),
        }
    }
    let init_names: HashSet<&str> = initializers.iter().map(|(n, _)| n.as_str()).collect();
    for n in &mut nodes {
        n.weights = n.inputs.iter().filter(|i| init_names.contains(i.as_str())).cloned().collect();
    }

    let cut: Vec<String> = nodes
        .iter()
        .filter(|n| n.op == "Conv" && n.weights.iter().any(|w| w.starts_with(weight_prefix)))
        .filter_map(|n| n.outputs.first().cloned())
        .collect();
    if cut.is_empty() {
        return Err(format!("no convolution with weights named {weight_prefix}*"));
    }

    // Head = every node the cut tensors depend on.
    let producer: HashMap<&str, usize> =
        nodes.iter().enumerate().flat_map(|(i, n)| n.outputs.iter().map(move |o| (o.as_str(), i))).collect();
    let mut in_head = vec![false; nodes.len()];
    let mut stack: Vec<&str> = cut.iter().map(String::as_str).collect();
    while let Some(t) = stack.pop() {
        if let Some(&i) = producer.get(t) {
            if !in_head[i] {
                in_head[i] = true;
                stack.extend(nodes[i].inputs.iter().map(String::as_str));
            }
        }
    }
    // Tail = the rest, plus copies of head constants it reads.
    let tail_reads: HashSet<&str> = nodes
        .iter()
        .zip(&in_head)
        .filter(|(_, &h)| !h)
        .flat_map(|(n, _)| n.inputs.iter().map(String::as_str))
        .chain(outputs.iter().map(|(n, _)| n.as_str()))
        .collect();
    let mut in_tail: Vec<bool> = in_head.iter().map(|h| !h).collect();
    for (i, n) in nodes.iter().enumerate() {
        if in_head[i]
            && n.inputs.is_empty()
            && n.op == "Constant"
            && n.outputs.iter().any(|o| tail_reads.contains(o.as_str()))
        {
            in_tail[i] = true;
        }
    }
    // Everything the tail reads from the head must be a cut tensor.
    for (i, n) in nodes.iter().enumerate().filter(|(i, _)| in_head[*i] && !in_tail[*i]) {
        for o in &n.outputs {
            if tail_reads.contains(o.as_str()) && !cut.contains(o) {
                return Err(format!("the tail also needs '{o}' (from node {i}, {})", n.op));
            }
        }
    }

    let part = |members: &[bool], part_inputs: Vec<Vec<u8>>, part_outputs: Vec<Vec<u8>>| -> Vec<u8> {
        let used: HashSet<&str> = nodes
            .iter()
            .zip(members)
            .filter(|(_, &m)| m)
            .flat_map(|(n, _)| n.inputs.iter().map(String::as_str))
            .collect();
        let mut g = Vec::new();
        for (n, _) in nodes.iter().zip(members).filter(|(_, &m)| m) {
            g.extend_from_slice(n.raw);
        }
        for raw in &other {
            g.extend_from_slice(raw);
        }
        for (_, raw) in initializers.iter().filter(|(name, _)| used.contains(name.as_str())) {
            g.extend_from_slice(raw);
        }
        for raw in part_inputs.iter().chain(&part_outputs) {
            g.extend_from_slice(raw);
        }
        let mut m = Vec::new();
        for f in &top {
            if f.number == 7 {
                put_bytes(&mut m, 7, &g);
            } else {
                m.extend_from_slice(f.raw);
            }
        }
        m
    };
    let wrap = |number: u64, payload: &[u8]| {
        let mut v = Vec::new();
        put_bytes(&mut v, number, payload);
        v
    };
    let head_reads: HashSet<&str> =
        nodes.iter().zip(&in_head).filter(|(_, &h)| h).flat_map(|(n, _)| n.inputs.iter().map(String::as_str)).collect();
    let head_inputs = inputs.iter().filter(|(n, _)| head_reads.contains(n.as_str())).map(|(_, r)| r.to_vec()).collect();
    let tail_inputs: Vec<Vec<u8>> = inputs
        .iter()
        .filter(|(n, _)| tail_reads.contains(n.as_str()))
        .map(|(_, r)| r.to_vec())
        .chain(cut.iter().map(|c| wrap(11, &float_value_info(c))))
        .collect();
    let head_outputs = cut.iter().map(|c| wrap(12, &float_value_info(c))).collect();
    let tail_outputs = outputs.iter().map(|(_, r)| r.to_vec()).collect();
    Ok(Split { head: part(&in_head, head_inputs, head_outputs), tail: part(&in_tail, tail_inputs, tail_outputs), cut })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(fields: &[(u64, &[u8])]) -> Vec<u8> {
        let mut v = Vec::new();
        for (n, p) in fields {
            put_bytes(&mut v, *n, p);
        }
        v
    }

    fn node(op: &str, inputs: &[&str], outputs: &[&str]) -> Vec<u8> {
        let mut f: Vec<(u64, &[u8])> = inputs.iter().map(|i| (1, i.as_bytes())).collect();
        f.extend(outputs.iter().map(|o| (2u64, o.as_bytes())));
        f.push((4, op.as_bytes()));
        msg(&f)
    }

    #[test]
    fn varints_round_trip() {
        for v in [0u64, 1, 127, 128, 300, 1 << 35, u64::MAX] {
            let mut buf = Vec::new();
            put_varint(&mut buf, v);
            let mut pos = 0;
            assert_eq!(varint(&buf, &mut pos), Some(v));
            assert_eq!(pos, buf.len());
        }
        assert_eq!(varint(&[0x80], &mut 0), None, "truncated");
    }

    /// x → Conv(w_body) → a → Conv(head.out_w) → c → Relu → y, plus a Constant k used by the
    /// tail's Add.
    fn model() -> Vec<u8> {
        let nodes = [
            node("Constant", &[], &["k"]),
            node("Conv", &["x", "w_body"], &["a"]),
            node("Conv", &["a", "head.out_w"], &["c"]),
            node("Add", &["c", "k"], &["d"]),
            node("Relu", &["d"], &["y"]),
        ];
        let init = |name: &str| msg(&[(8, name.as_bytes())]);
        let vi = |name: &str| msg(&[(1, name.as_bytes())]);
        let mut graph: Vec<(u64, Vec<u8>)> = nodes.iter().map(|n| (1, n.clone())).collect();
        graph.push((2, b"g".to_vec()));
        graph.push((5, init("w_body")));
        graph.push((5, init("head.out_w")));
        graph.push((11, vi("x")));
        graph.push((12, vi("y")));
        let graph: Vec<(u64, &[u8])> = graph.iter().map(|(n, v)| (*n, v.as_slice())).collect();
        let mut m = Vec::new();
        put_varint(&mut m, 1 << 3);
        put_varint(&mut m, 8); // ir_version
        put_bytes(&mut m, 7, &msg(&graph));
        m
    }

    fn parts(model: &[u8]) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
        let top = fields(model).unwrap();
        assert_eq!(top[0].raw, [0x08, 0x08], "other fields are kept as they were");
        let g = fields(top.iter().find(|f| f.number == 7).unwrap().bytes).unwrap();
        let names = |n: u64, inner: u64| -> Vec<String> {
            g.iter().filter(|f| f.number == n).map(|f| name_of(f.bytes, inner).unwrap()).collect()
        };
        let ops = g.iter().filter(|f| f.number == 1).map(|f| name_of(f.bytes, 4).unwrap()).collect();
        (ops, names(5, 8), names(11, 1), names(12, 1))
    }

    #[test]
    fn splits_after_the_named_convolutions() {
        let s = split_after_convs(&model(), "head.out_").unwrap();
        assert_eq!(s.cut, vec!["c"]);
        let (ops, inits, ins, outs) = parts(&s.head);
        assert_eq!(ops, vec!["Conv", "Conv"]);
        assert_eq!(inits, vec!["w_body", "head.out_w"]);
        assert_eq!((ins, outs), (vec!["x".to_string()], vec!["c".to_string()]));
        let (ops, inits, ins, outs) = parts(&s.tail);
        assert_eq!(ops, vec!["Constant", "Add", "Relu"]);
        assert!(inits.is_empty());
        assert_eq!((ins, outs), (vec!["c".to_string()], vec!["y".to_string()]));
    }

    #[test]
    fn sets_the_nms_thresholds() {
        let nodes = [
            node("Constant", &[], &["max"]),
            node("Constant", &[], &["iou"]),
            node("Constant", &[], &["score"]),
            node("NonMaxSuppression", &["boxes", "scores", "max", "iou", "score"], &["selected"]),
        ];
        let mut graph = Vec::new();
        for n in &nodes {
            put_bytes(&mut graph, 1, n);
        }
        put_bytes(&mut graph, 12, &msg(&[(1, b"selected")]));
        let mut m = vec![0x08, 0x08];
        put_bytes(&mut m, 7, &graph);
        let patched = patch_nms(&m, 0.6, 0.4).unwrap();
        let top = fields(&patched).unwrap();
        assert_eq!(top[0].raw, [0x08, 0x08]);
        let g = fields(top[1].bytes).unwrap();
        let value_of = |output: &str| -> Option<f32> {
            let node = g.iter().find(|f| f.number == 1 && Node::parse(f).unwrap().outputs == [output])?;
            let attr = fields(node.bytes).unwrap().into_iter().find(|f| f.number == 5)?;
            let tensor = fields(attr.bytes).unwrap().into_iter().find(|f| f.number == 5)?;
            let raw = fields(tensor.bytes).unwrap().into_iter().find(|f| f.number == 9)?;
            Some(f32::from_le_bytes(raw.bytes.try_into().ok()?))
        };
        assert_eq!((value_of("iou"), value_of("score")), (Some(0.6), Some(0.4)));
        assert_eq!(value_of("max"), None, "the box limit is left alone");
        assert_eq!(g.len(), 5, "same nodes and outputs");
        assert!(patch_nms(&model(), 0.5, 0.5).is_err(), "no NMS in the model");
    }

    #[test]
    fn refuses_cuts_that_leave_other_dependencies() {
        // The tail also reads `a`, which is not a cut tensor.
        let nodes = [
            node("Conv", &["x", "w"], &["a"]),
            node("Conv", &["a", "head.out_w"], &["c"]),
            node("Add", &["c", "a"], &["y"]),
        ];
        let mut graph = Vec::new();
        for n in &nodes {
            put_bytes(&mut graph, 1, n);
        }
        put_bytes(&mut graph, 5, &msg(&[(8, b"head.out_w")]));
        put_bytes(&mut graph, 12, &msg(&[(1, b"y")]));
        let mut m = Vec::new();
        put_bytes(&mut m, 7, &graph);
        assert!(split_after_convs(&m, "head.out_").unwrap_err().contains("'a'"));
        assert!(split_after_convs(&m, "nothing.").is_err());
        assert!(split_after_convs(&[0xff], "x").is_err(), "garbage is an error, not a panic");
    }
}
