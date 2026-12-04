// Editing guides over a projector's output: antialiased line segments and rings, boxes with
// exact pixel coverage (crosshair lines, label glyphs) or rounded corners (label pills), and
// flat triangles (translucent fills). One instance per primitive, drawn as a quad around it
// (a triangle uses three of its six vertices); all positions are in output pixels, y down.

struct GuidesU {
    // Output size in pixels.
    size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: GuidesU;

struct Prim {
    // Segment: end points. Ring: a = centre. Box: a = min corner, b = max corner.
    // Triangle: a, b and `size` are its corners.
    @location(0) a: vec2<f32>,
    @location(1) b: vec2<f32>,
    // Segment, ring: x = half the line width, y = ring radius. Box: x = corner radius.
    @location(2) size: vec2<f32>,
    // x = kind: 0 segment, 1 ring, 2 box, 3 triangle.
    @location(3) kind: vec2<f32>,
    // Linear colour, straight alpha.
    @location(4) color: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) a: vec2<f32>,
    @location(1) @interpolate(flat) b: vec2<f32>,
    @location(2) @interpolate(flat) size: vec2<f32>,
    @location(3) @interpolate(flat) kind: f32,
    @location(4) @interpolate(flat) color: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, p: Prim) -> VOut {
    var lo: vec2<f32>;
    var hi: vec2<f32>;
    let pad = p.size.x + 2.0;
    if p.kind.x < 0.5 {
        lo = min(p.a, p.b) - vec2<f32>(pad);
        hi = max(p.a, p.b) + vec2<f32>(pad);
    } else if p.kind.x < 1.5 {
        lo = p.a - vec2<f32>(p.size.y + pad);
        hi = p.a + vec2<f32>(p.size.y + pad);
    } else {
        lo = p.a - vec2<f32>(1.0);
        hi = p.b + vec2<f32>(1.0);
    }
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    var px = mix(lo, hi, corners[vi]);
    if p.kind.x > 2.5 {
        var tri = array<vec2<f32>, 3>(p.a, p.b, p.size);
        px = tri[min(vi, 2u)];
        if vi > 2u {
            px = p.a;
        }
    }
    var out: VOut;
    out.pos = vec4<f32>(px.x / u.size.x * 2.0 - 1.0, 1.0 - px.y / u.size.y * 2.0, 0.0, 1.0);
    out.a = p.a;
    out.b = p.b;
    out.size = p.size;
    out.kind = p.kind.x;
    out.color = p.color;
    return out;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    // Pixel centre, in the same pixel coordinates as the primitives.
    let p = in.pos.xy;
    var cover: f32;
    if in.kind < 0.5 {
        let pa = p - in.a;
        let ba = in.b - in.a;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
        cover = clamp(in.size.x + 0.5 - length(pa - ba * h), 0.0, 1.0);
    } else if in.kind < 1.5 {
        cover = clamp(in.size.x + 0.5 - abs(length(p - in.a) - in.size.y), 0.0, 1.0);
    } else if in.kind < 2.5 {
        if in.size.x > 0.0 {
            let half = (in.b - in.a) * 0.5;
            let r = min(in.size.x, min(half.x, half.y));
            let q = abs(p - (in.a + half)) - half + vec2<f32>(r);
            let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
            cover = clamp(0.5 - d, 0.0, 1.0);
        } else {
            let lo = max(p - vec2<f32>(0.5), in.a);
            let hi = min(p + vec2<f32>(0.5), in.b);
            let o = clamp(hi - lo, vec2<f32>(0.0), vec2<f32>(1.0));
            cover = o.x * o.y;
        }
    } else {
        cover = 1.0;
    }
    if cover <= 0.0 { discard; }
    return vec4<f32>(in.color.rgb, in.color.a * cover);
}
