// Draws a mask: black whose opacity comes from each vertex (1 inside, 0 at the outer edge of the
// feather), so a soft edge is a smooth ramp. The group-0 bindings of the surface pass are bound
// but not used here.

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) alpha: f32,
};

@vertex
fn vs_main(@location(0) p: vec2<f32>, @location(1) alpha: f32) -> VOut {
    var out: VOut;
    out.pos = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    out.alpha = alpha;
    return out;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, clamp(in.alpha, 0.0, 1.0));
}
