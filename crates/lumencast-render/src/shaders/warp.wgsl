// Corner-pin warp: for every output pixel apply the inverse homography (output -> content)
// per fragment. This is perspective-correct by construction (no affine triangle split).

struct Warp {
    // Upper-left 3x3 = inverse homography, output uv -> homogeneous content uv.
    inv_h: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> u: Warp;
@group(0) @binding(1) var content: texture_2d<f32>;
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
    let black = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let q = u.inv_h * vec4<f32>(in.uv, 1.0, 0.0);
    // w <= 0: beyond the quad's horizon (or the matrix is zero because the quad is degenerate).
    if q.z <= 1e-6 { return black; }
    let c = q.xy / q.z;
    if any(c < vec2<f32>(0.0)) || any(c > vec2<f32>(1.0)) { return black; }
    // Explicit LOD: sampling inside non-uniform control flow.
    return vec4<f32>(textureSampleLevel(content, samp, c, 0.0).rgb, 1.0);
}
