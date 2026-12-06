// Projector edge fade: black over the image's border ring, from opaque at the border (fade 0) to
// clear a fade width in (fade 1), along the Smooth curve, so the image melts into black.

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) fade: f32,
};

@vertex
fn vs_main(@location(0) p: vec2<f32>, @location(1) fade: f32) -> VOut {
    var out: VOut;
    out.pos = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    out.fade = fade;
    return out;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0 - smoothstep(0.0, 1.0, in.fade));
}
