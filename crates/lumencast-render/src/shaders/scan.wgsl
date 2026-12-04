// A 3D scan in the room view: its own colours and textures, lit softly so it can be seen and
// clicked, plus the light of every projector (one additive pass per projector, like the room).

struct Scene {
    cam_vp: mat4x4<f32>,
    proj_vp: mat4x4<f32>,
    proj_pos: vec4<f32>, // xyz = projector position, w = brightness
    params: vec4<f32>,   // x = ambient, y = falloff reference distance, z = 1 on the first pass
};

struct Material {
    model: mat4x4<f32>,
    normal_model: mat4x4<f32>,
    color: vec4<f32>,
    flags: vec4<f32>, // x = has a texture, y = the scan's own light
};

@group(0) @binding(0) var<uniform> u: Scene;
@group(0) @binding(1) var projected: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(1) @binding(0) var<uniform> m: Material;
@group(1) @binding(1) var albedo_tex: texture_2d<f32>;
@group(1) @binding(2) var albedo_samp: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
};

@vertex
fn vs_scan(v: VIn) -> VOut {
    var out: VOut;
    let world = (m.model * vec4<f32>(v.pos, 1.0)).xyz;
    out.clip = u.cam_vp * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = (m.normal_model * vec4<f32>(v.normal, 0.0)).xyz;
    out.color = v.color;
    out.uv = v.uv;
    return out;
}

@fragment
fn fs_scan(in: VOut) -> @location(0) vec4<f32> {
    var albedo = in.color * m.color.rgb;
    let tex = textureSample(albedo_tex, albedo_samp, in.uv).rgb;
    if m.flags.x > 0.5 {
        albedo = albedo * tex;
    }
    // Points without normals are lit from every side.
    let has_normal = length(in.normal) > 0.5;
    let n = select(vec3<f32>(0.0, 1.0, 0.0), normalize(in.normal), has_normal);
    let key = normalize(vec3<f32>(0.35, 1.0, 0.55));
    let shade = select(0.85, 0.55 + 0.45 * max(dot(n, key), 0.0), has_normal);
    let base = albedo * m.flags.y * shade * u.params.z;

    var light = vec3<f32>(0.0);
    let pc = u.proj_vp * vec4<f32>(in.world, 1.0);
    if pc.w > 0.0 {
        let ndc = pc.xyz / pc.w;
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && ndc.z >= 0.0 && ndc.z <= 1.0;
        let to_proj = u.proj_pos.xyz - in.world;
        let dist = length(to_proj);
        let facing = select(1.0, dot(n, to_proj / dist), has_normal);
        if inside && facing > 0.0 {
            let beam = textureSampleLevel(projected, samp, uv, 0.0).rgb;
            let falloff = min(1.0, (u.params.y * u.params.y) / (dist * dist));
            light = beam * albedo * facing * falloff * u.proj_pos.w;
        }
    }
    return vec4<f32>(base + light, 1.0);
}
