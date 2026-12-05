// 3D playground: projective texture mapping of the projector output onto scene geometry,
// plus unlit lines for the projector frustum.

struct Scene {
    cam_vp: mat4x4<f32>,
    proj_vp: mat4x4<f32>,
    proj_pos: vec4<f32>, // xyz = projector position, w = brightness
    params: vec4<f32>,   // x = ambient, y = falloff reference distance (full brightness)
    box_min: vec4<f32>,  // the room's box: xyz min corner, w = 1 when there is a box
    box_max: vec4<f32>,
};

// True if the segment from `p` to the projector at `q` passes through the room's box (slab
// test), so `p` is in its shadow. Points on the box's own faces start just off them.
fn in_box_shadow(p: vec3<f32>, q: vec3<f32>) -> bool {
    if u.box_min.w < 0.5 { return false; }
    let d = q - p;
    let inv = 1.0 / select(d, vec3<f32>(1e-6), abs(d) < vec3<f32>(1e-6));
    let t0 = (u.box_min.xyz - p) * inv;
    let t1 = (u.box_max.xyz - p) * inv;
    let near = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let far = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    return near < far && far > 1e-3 && near < 1.0 && near > 1e-3;
}

@group(0) @binding(0) var<uniform> u: Scene;
@group(0) @binding(1) var projected: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

@vertex
fn vs_scene(v: VIn) -> VOut {
    var out: VOut;
    out.clip = u.cam_vp * vec4<f32>(v.pos, 1.0);
    out.world = v.pos;
    out.normal = v.normal;
    out.color = v.color;
    return out;
}

@fragment
fn fs_scene(in: VOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let ambient = in.color * u.params.x * (0.6 + 0.4 * n.y);

    var light = vec3<f32>(0.0);
    let pc = u.proj_vp * vec4<f32>(in.world, 1.0);
    if pc.w > 0.0 {
        let ndc = pc.xyz / pc.w;
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && ndc.z >= 0.0 && ndc.z <= 1.0;
        let to_proj = u.proj_pos.xyz - in.world;
        let dist = length(to_proj);
        let facing = dot(n, to_proj / dist);
        if inside && facing > 0.0 && !in_box_shadow(in.world, u.proj_pos.xyz) {
            let tex = textureSampleLevel(projected, samp, uv, 0.0).rgb;
            let falloff = min(1.0, (u.params.y * u.params.y) / (dist * dist));
            light = tex * in.color * facing * falloff * u.proj_pos.w;
        }
    }
    return vec4<f32>(ambient + light, 1.0);
}

struct LIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
};

struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
};

@vertex
fn vs_line(v: LIn) -> LOut {
    var out: LOut;
    out.clip = u.cam_vp * vec4<f32>(v.pos, 1.0);
    out.color = v.color;
    return out;
}

@fragment
fn fs_line(in: LOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color, 1.0);
}
