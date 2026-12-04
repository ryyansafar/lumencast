// Copies the output texture to a window surface, letterboxed to keep its aspect ratio.

struct BlitU {
    // xy = scale of the image inside the window (0..1), zw unused.
    scale: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: BlitU;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: VOut;
    out.pos = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let s = max(u.scale.xy, vec2<f32>(1e-4));
    let c = (in.uv - 0.5) / s + 0.5;
    if any(c < vec2<f32>(0.0)) || any(c > vec2<f32>(1.0)) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return vec4<f32>(textureSampleLevel(src, samp, c, 0.0).rgb, 1.0);
}
