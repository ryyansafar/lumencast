// Draws one surface onto the projector output. Geometry is the surface outline triangulated
// in output space; each fragment maps back into the surface's content texture through a 3x3
// matrix (an inverse homography for quads, a bounding-box mapping for drawn shapes), so quads
// are perspective-correct by construction. Soft edges (soft_edge.wgsl, appended) fade the opacity
// towards the outline.

struct SurfaceU {
    // Upper-left 3x3 = output uv -> homogeneous content uv.
    inv_h: mat4x4<f32>,
    // x = opacity, y = brightness (React to movement), z = 1 to mirror the content left to right
    params: vec4<f32>,
    // Soft edges, see soft_edge.wgsl.
    soft: vec4<f32>,
    scale: vec4<f32>,
    edges: array<vec4<f32>, 256>,
    corners: array<vec4<f32>, 512>,
};

@group(0) @binding(0) var<uniform> u: SurfaceU;
@group(0) @binding(1) var content: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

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

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let q = u.inv_h * vec4<f32>(in.uv, 1.0, 0.0);
    if q.z <= 1e-6 { discard; }
    var c = q.xy / q.z;
    if any(c < vec2<f32>(-0.001)) || any(c > vec2<f32>(1.001)) { discard; }
    if u.params.z > 0.5 { c.x = 1.0 - c.x; }
    let rgb = textureSampleLevel(content, samp, clamp(c, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
    return vec4<f32>(rgb * u.params.y, u.params.x * soft_level(in.uv));
}

// A Drawable wall's palette strip and hand cursors drawn again above "Don't light people": the
// overlay texture carries their coverage in alpha, so only they are drawn.
@fragment
fn fs_overlay(in: VOut) -> @location(0) vec4<f32> {
    let q = u.inv_h * vec4<f32>(in.uv, 1.0, 0.0);
    if q.z <= 1e-6 { discard; }
    var c = q.xy / q.z;
    if any(c < vec2<f32>(-0.001)) || any(c > vec2<f32>(1.001)) { discard; }
    if u.params.z > 0.5 { c.x = 1.0 - c.x; }
    let o = textureSampleLevel(content, samp, clamp(c, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
    let a = o.a * u.params.x * soft_level(in.uv);
    if a <= 0.0 { discard; }
    return vec4<f32>(o.rgb * u.params.y, a);
}
