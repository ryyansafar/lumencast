// "Don't light people": multiplies a projector's finished output by 1 - mask * strength, where
// the mask is a camera-space person mask warped onto the projector image by a homography. Drawn
// with a multiplying blend (dst * src), after every surface and before the guides.

struct MaskU {
    // Projector image (0..1) -> camera picture (0..1), as a column-major mat4 whose upper 3x3 is
    // the homography (see Homography::to_gpu).
    cam_from_proj: mat4x4<f32>,
    // x = strength (envelope * (1 for Black, 1 - level for Dim)), y = 1 to tint the mask instead
    // of darkening (unused by the output), zw unused.
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: MaskU;
@group(0) @binding(1) var mask_tex: texture_2d<f32>;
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
    let q = u.cam_from_proj * vec4<f32>(in.uv, 1.0, 0.0);
    var m = 0.0;
    if q.z > 1e-6 {
        let c = q.xy / q.z;
        if all(c >= vec2<f32>(0.0)) && all(c <= vec2<f32>(1.0)) {
            m = textureSampleLevel(mask_tex, samp, c, 0.0).r;
        }
    }
    let keep = 1.0 - clamp(m * u.params.x, 0.0, 1.0);
    return vec4<f32>(keep, keep, keep, 1.0);
}
