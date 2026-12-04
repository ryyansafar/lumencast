// Copies an image or camera texture into a surface's small content texture, stretched to fill
// it (optionally mirrored), so the editor's preview shows what the surface shows.

struct MediaU {
    // x = 1 to mirror left to right
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: MediaU;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// Fullscreen triangle, uv (0,0) = top-left.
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
    var c = in.uv;
    if u.params.x > 0.5 { c.x = 1.0 - c.x; }
    return vec4<f32>(textureSampleLevel(picture, samp, c, 0.0).rgb, 1.0);
}
