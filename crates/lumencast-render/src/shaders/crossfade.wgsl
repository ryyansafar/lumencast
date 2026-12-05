// Draws one surface during a cue crossfade: its outgoing look (a) and incoming look (b), each with
// its own opacity, brightness and mirror, mixed by `mix`. The result over what is below equals
// (1 - mix) x (a drawn alone) + mix x (b drawn alone), so a crossfade never dips or flashes.

struct CrossfadeU {
    // Upper-left 3x3 = output uv -> homogeneous content uv (as in surface.wgsl).
    inv_h: mat4x4<f32>,
    // x = opacity, y = brightness, z = 1 to mirror
    a: vec4<f32>,
    b: vec4<f32>,
    // x = mix (0 = a, 1 = b)
    mix: vec4<f32>,
    // Soft edges, see soft_edge.wgsl (appended).
    soft: vec4<f32>,
    scale: vec4<f32>,
    edges: array<vec4<f32>, 256>,
    corners: array<vec4<f32>, 512>,
};

@group(0) @binding(0) var<uniform> u: CrossfadeU;
@group(0) @binding(1) var tex_a: texture_2d<f32>;
@group(0) @binding(2) var tex_b: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@location(0) p: vec2<f32>) -> VOut {
    var out: VOut;
    out.pos = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    out.uv = p;
    return out;
}

fn sample_layer(t: texture_2d<f32>, c: vec2<f32>, params: vec4<f32>) -> vec3<f32> {
    var uv = c;
    if params.z > 0.5 { uv.x = 1.0 - uv.x; }
    return textureSampleLevel(t, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb * params.y;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let q = u.inv_h * vec4<f32>(in.uv, 1.0, 0.0);
    if q.z <= 1e-6 { discard; }
    let c = q.xy / q.z;
    if any(c < vec2<f32>(-0.001)) || any(c > vec2<f32>(1.001)) { discard; }
    let k = clamp(u.mix.x, 0.0, 1.0);
    let wa = (1.0 - k) * u.a.x;
    let wb = k * u.b.x;
    let alpha = wa + wb;
    if alpha <= 1e-5 { discard; }
    let rgb = (sample_layer(tex_a, c, u.a) * wa + sample_layer(tex_b, c, u.b) * wb) / alpha;
    return vec4<f32>(rgb, alpha * soft_level(in.uv));
}
