// The people effects: Silhouette (Liquid colour, Rainbow echoes, Neon outline, Ripples,
// Reveal / cut-out, Particles, with optional echo and outline layers), Follow spot, Footsteps and
// Drawable wall. Every pass is a fullscreen triangle with the same bindings; `u` holds every
// setting of one surface for this frame.
//
// Simulation textures (512x288, rgba16float):
//   sil:   r = smoothed person mask, g = mask last frame, b = motion (smoothed |change|),
//          a = wide blur of the mask (outlines, glow)
//   wave:  r = height now, g = height before
//   parts: rgb = glowing particles, a = unused
//   draw:  rgb = paint, a = coverage
// Black is no light: everything outside the effect is pure black, so a cheap projector in a dark
// room shows only the effect.

struct U {
    to_cam0: vec4<f32>,
    to_cam1: vec4<f32>,
    to_cam2: vec4<f32>,
    // time, dt, style, palette
    p0: vec4<f32>,
    // threshold, feather, smoothing, has_mask
    p1: vec4<f32>,
    // flow_speed, flow_scale, motion_boost, hue_shift
    p2: vec4<f32>,
    // echo_fade, thickness, glow, cycle
    p3: vec4<f32>,
    // lines, wave_speed, damping, strength
    p4: vec4<f32>,
    // distort, cutout, edge_glow, amount
    p5: vec4<f32>,
    // size, drift, echo layer, outline layer
    p6: vec4<f32>,
    // colour A, brightness
    color_a: vec4<f32>,
    // colour B, surface aspect (width / height)
    color_b: vec4<f32>,
    // echo copy ages in seconds (negative = empty), 12 copies
    ages: array<vec4<f32>, 3>,
    // trail seconds, frame, fx texel x, fx texel y
    p7: vec4<f32>,
    // spots, prints, segments, decay per frame
    counts: vec4<f32>,
    // Drawable wall: brush style (0 marker, 1 spray), spread, drips (0/1), palette swatch count
    draw0: vec4<f32>,
    // Drawable wall: palette position (0 bottom, 1 top), palette on (0/1), frame, unused
    draw1: vec4<f32>,
    items: array<vec4<f32>, 128>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex_a: texture_2d<f32>;
@group(0) @binding(2) var tex_b: texture_2d<f32>;
@group(0) @binding(3) var tex_c: texture_2d<f32>;
@group(0) @binding(4) var tex_d: texture_2d<f32>;
@group(0) @binding(5) var echoes: texture_2d_array<f32>;
@group(0) @binding(6) var samp: sampler;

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

const TAU: f32 = 6.28318530718;

// ---------------------------------------------------------------- noise and colour

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 5; i++) {
        v += a * noise(p);
        p = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * p;
        a *= 0.5;
    }
    return v;
}

fn hsv(h: f32, s: f32, v: f32) -> vec3<f32> {
    let k = vec3<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0);
    let p = abs(fract(vec3<f32>(h) + k) * 6.0 - 3.0);
    return v * mix(vec3<f32>(1.0), clamp(p - 1.0, vec3<f32>(0.0), vec3<f32>(1.0)), s);
}

// A looping gradient through four colours (t wraps every 1).
fn ramp4(t: f32, c0: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>) -> vec3<f32> {
    let x = fract(t) * 4.0;
    let f = smoothstep(0.0, 1.0, fract(x));
    let k = u32(x);
    switch k {
        case 0u: { return mix(c0, c1, f); }
        case 1u: { return mix(c1, c2, f); }
        case 2u: { return mix(c2, c3, f); }
        default: { return mix(c3, c0, f); }
    }
}

// The chosen palette at t (wraps around every 1): deep, saturated colours that stay colour on a
// cheap projector instead of washing out to white.
fn palette(t: f32) -> vec3<f32> {
    let i = u32(u.p0.w);
    switch i {
        // Neon: hot pink, violet, electric blue, cyan
        case 0u: { return ramp4(t, vec3<f32>(1.0, 0.08, 0.55), vec3<f32>(0.55, 0.1, 1.0), vec3<f32>(0.1, 0.35, 1.0), vec3<f32>(0.0, 0.95, 1.0)); }
        // Aurora: green, teal, violet, magenta
        case 1u: { return ramp4(t, vec3<f32>(0.1, 1.0, 0.45), vec3<f32>(0.0, 0.75, 0.8), vec3<f32>(0.45, 0.2, 1.0), vec3<f32>(0.9, 0.15, 0.7)); }
        // Lava: deep red, orange, gold, crimson
        case 2u: { return ramp4(t, vec3<f32>(0.75, 0.02, 0.0), vec3<f32>(1.0, 0.35, 0.0), vec3<f32>(1.0, 0.75, 0.1), vec3<f32>(0.95, 0.12, 0.05)); }
        // Ocean: deep blue, turquoise, aqua, indigo
        case 3u: { return ramp4(t, vec3<f32>(0.0, 0.2, 0.85), vec3<f32>(0.0, 0.7, 0.85), vec3<f32>(0.35, 1.0, 0.9), vec3<f32>(0.15, 0.1, 0.75)); }
        case 4u: { return hsv(t, 0.95, 1.0); }
        case 5u: { return vec3<f32>(0.3 + 0.7 * (0.5 + 0.5 * cos(TAU * t))); }
        default: { return mix(u.color_a.rgb, u.color_b.rgb, 0.5 + 0.5 * cos(TAU * t)); }
    }
}

// ---------------------------------------------------------------- helpers

fn to_camera(uv: vec2<f32>) -> vec2<f32> {
    let m = mat3x3<f32>(u.to_cam0.xyz, u.to_cam1.xyz, u.to_cam2.xyz);
    let q = m * vec3<f32>(uv, 1.0);
    return q.xy / max(abs(q.z), 1e-6) * sign(q.z);
}

fn texel() -> vec2<f32> {
    return u.p7.zw;
}

// Content uv scaled so distances are equal in x and y (height = 1).
fn aspect_uv(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x * u.color_b.w, uv.y);
}

fn sil(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(tex_a, samp, uv, 0.0);
}

// The silhouette's edge: a thin line where the mask crosses 0.5, `w` wide in texels.
fn edge_line(uv: vec2<f32>, level: f32, w: f32, wide: bool) -> f32 {
    let t = texel();
    let m = select(sil(uv).r, sil(uv).a, wide);
    let mx = select(sil(uv + vec2<f32>(t.x, 0.0)).r, sil(uv + vec2<f32>(t.x, 0.0)).a, wide)
        - select(sil(uv - vec2<f32>(t.x, 0.0)).r, sil(uv - vec2<f32>(t.x, 0.0)).a, wide);
    let my = select(sil(uv + vec2<f32>(0.0, t.y)).r, sil(uv + vec2<f32>(0.0, t.y)).a, wide)
        - select(sil(uv - vec2<f32>(0.0, t.y)).r, sil(uv - vec2<f32>(0.0, t.y)).a, wide);
    let g = length(vec2<f32>(mx, my)) * 0.5 + 1e-4;
    let d = abs(m - level) / g;
    return d / max(w, 0.5);
}

// ---------------------------------------------------------------- simulation passes

// Camera mask -> content-space silhouette, smoothed over time, with motion and a wide blur.
// tex_b: previous sil, tex_c: camera mask (r).
@fragment
fn fs_mask(in: VOut) -> @location(0) vec4<f32> {
    let prev = textureSampleLevel(tex_b, samp, in.uv, 0.0);
    var raw = 0.0;
    if u.p1.w > 0.5 {
        let c = to_camera(in.uv);
        if all(c >= vec2<f32>(0.0)) && all(c <= vec2<f32>(1.0)) {
            // 5 taps: smooths the camera mask's pixels on big surfaces.
            let dc = vec2<f32>(0.6) / vec2<f32>(textureDimensions(tex_c));
            raw = textureSampleLevel(tex_c, samp, c, 0.0).r * 0.4;
            raw += textureSampleLevel(tex_c, samp, c + vec2<f32>(dc.x, 0.0), 0.0).r * 0.15;
            raw += textureSampleLevel(tex_c, samp, c - vec2<f32>(dc.x, 0.0), 0.0).r * 0.15;
            raw += textureSampleLevel(tex_c, samp, c + vec2<f32>(0.0, dc.y), 0.0).r * 0.15;
            raw += textureSampleLevel(tex_c, samp, c - vec2<f32>(0.0, dc.y), 0.0).r * 0.15;
        }
    }
    let feather = 0.02 + 0.3 * u.p1.y;
    let m = smoothstep(u.p1.x - feather, u.p1.x + feather, raw);
    let k = u.p1.z;
    let smoothed = mix(m, prev.r, k);
    let motion = mix(abs(smoothed - prev.r) * 12.0, prev.b, 0.85);
    // Wide blur of the smoothed mask (for glow and the offset outlines).
    let t = texel() * 6.0;
    var wide = 0.0;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * TAU / 8.0;
        wide += textureSampleLevel(tex_b, samp, in.uv + vec2<f32>(cos(a), sin(a)) * t, 0.0).r;
    }
    wide = mix(wide / 8.0, smoothed, 0.3);
    return vec4<f32>(smoothed, prev.r, min(motion, 4.0), wide);
}

// Copies the silhouette into one echo layer. tex_a: sil.
@fragment
fn fs_echo_copy(in: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(sil(in.uv).r, 0.0, 0.0, 1.0);
}

// One step of the 2D wave equation. tex_b: previous wave, tex_a: sil (sources).
@fragment
fn fs_wave(in: VOut) -> @location(0) vec4<f32> {
    let t = texel();
    let w = textureSampleLevel(tex_b, samp, in.uv, 0.0);
    let n = textureSampleLevel(tex_b, samp, in.uv + vec2<f32>(0.0, -t.y), 0.0).r
        + textureSampleLevel(tex_b, samp, in.uv + vec2<f32>(0.0, t.y), 0.0).r
        + textureSampleLevel(tex_b, samp, in.uv + vec2<f32>(-t.x, 0.0), 0.0).r
        + textureSampleLevel(tex_b, samp, in.uv + vec2<f32>(t.x, 0.0), 0.0).r;
    let c2 = 0.12 + 0.36 * u.p4.y;
    var h = 2.0 * w.r - w.g + c2 * (n - 4.0 * w.r);
    let damping = 0.975 + 0.023 * u.p4.z;
    h *= damping;
    // People push the water: where a body arrives the surface rises, where it leaves it falls
    // (blurred, so bodies make smooth swells rather than noise).
    var push = 0.0;
    for (var i = 0; i < 9; i++) {
        let o = vec2<f32>(f32(i % 3) - 1.0, f32(i / 3) - 1.0) * t * 2.5;
        let si = sil(in.uv + o);
        push += si.r - si.g;
    }
    h += push / 9.0 * (0.03 + 0.17 * u.p4.w);
    // Keep the edges of the surface calm.
    let border = smoothstep(0.0, 0.02, min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y)));
    return vec4<f32>(clamp(h * border, -2.0, 2.0), w.r, 0.0, 1.0);
}

fn curl(p: vec2<f32>) -> vec2<f32> {
    let e = 0.02;
    let n1 = noise(p + vec2<f32>(0.0, e));
    let n2 = noise(p - vec2<f32>(0.0, e));
    let n3 = noise(p + vec2<f32>(e, 0.0));
    let n4 = noise(p - vec2<f32>(e, 0.0));
    return vec2<f32>(n1 - n2, n4 - n3) / (2.0 * e);
}

// Particles: the last frame carried along a flow field, fading, plus sparks thrown off moving
// edges. tex_b: previous particles, tex_a: sil.
@fragment
fn fs_particles(in: VOut) -> @location(0) vec4<f32> {
    let time = u.p0.x;
    let dt = clamp(u.p0.y, 0.0, 0.1);
    let p = aspect_uv(in.uv);
    let flow = curl(p * 3.0 + vec2<f32>(0.0, time * 0.15)) * (0.03 + 0.12 * u.p6.y) + vec2<f32>(0.0, -0.06 * u.p6.y);
    let back = in.uv - vec2<f32>(flow.x / u.color_b.w, flow.y) * dt;
    var c = textureSampleLevel(tex_b, samp, back, 0.0).rgb * pow(0.04, dt);
    // Round sparks on a jittered grid where the silhouette's edge moves.
    let s = sil(in.uv);
    let cells = mix(70.0, 200.0, u.p6.x);
    let gp = p * cells;
    let cell = floor(gp);
    let tick = floor(time * 30.0);
    let r = hash12(cell + tick);
    let edge = clamp(1.0 - edge_line(in.uv, 0.5, 3.0, true), 0.0, 1.0);
    let spawn = edge * s.b * 3.0 * (0.2 + 1.3 * u.p5.w);
    if r < spawn * 0.06 {
        let centre = cell + vec2<f32>(hash12(cell + tick + 17.0), hash12(cell - tick + 3.0));
        let d = distance(gp, centre);
        let dot = exp(-d * d * 6.0);
        let hue = hash12(cell * 1.7) * 0.25 + time * 0.05 + in.uv.x * 0.3;
        c += palette(hue) * 3.0 * dot;
    }
    return vec4<f32>(min(c, vec3<f32>(4.0)), 1.0);
}

// ---------------------------------------------------------------- Silhouette

fn echo_layer(uv: vec2<f32>, i: i32) -> f32 {
    return textureSampleLevel(echoes, samp, uv, i, 0.0).r;
}

fn age(i: i32) -> f32 {
    return u.ages[i / 4][i % 4];
}

// The rainbow echo trail behind the person (oldest drawn first).
fn echo_trail(uv: vec2<f32>, strength: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let trail = max(u.p7.x, 0.1);
    for (var k = 0; k < 12; k++) {
        let a = age(k);
        if a < 0.0 || a > trail {
            continue;
        }
        let m = smoothstep(0.35, 0.65, echo_layer(uv, k));
        let life = 1.0 - a / trail;
        let fade = pow(life, 0.5 + 3.0 * u.p3.x);
        let col = palette(u.p2.w * a / trail * 2.5 + u.p0.x * 0.05);
        c = mix(c, col * (0.35 + 0.65 * fade), m * fade * strength);
    }
    return c;
}

fn liquid(uv: vec2<f32>, s: vec4<f32>) -> vec3<f32> {
    let time = u.p0.x;
    let speed = 0.05 + 0.6 * u.p2.x;
    let boost = 1.0 + 6.0 * u.p2.z * s.b;
    let scale = mix(6.0, 1.2, u.p2.y);
    let p = aspect_uv(uv) * scale;
    let t = time * speed;
    let q = vec2<f32>(fbm(p + vec2<f32>(0.0, t)), fbm(p + vec2<f32>(5.2, 1.3) - t * 0.7));
    let r = vec2<f32>(fbm(p + 3.5 * q + vec2<f32>(1.7, 9.2) + t * boost * 0.6), fbm(p + 3.5 * q + vec2<f32>(8.3, 2.8)));
    let v = fbm(p + 3.0 * r);
    var col = palette(v * 1.8 + length(q) * 0.7 + t * 0.15);
    // Dark troughs and bright veins make it read as flowing liquid, not a flat fill.
    let shade = smoothstep(0.2, 0.75, v);
    col *= 0.25 + 1.05 * shade;
    col += palette(v * 1.8 + 0.5) * pow(clamp(1.0 - abs(v - 0.55) * 7.0, 0.0, 1.0), 4.0) * 0.6;
    return col;
}

fn neon(uv: vec2<f32>, strength: f32) -> vec3<f32> {
    let time = u.p0.x;
    let width = 0.6 + 4.0 * u.p3.y;
    let glow = u.p3.z;
    let lines = i32(u.p4.x);
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) {
        if k >= lines {
            break;
        }
        let level = select(0.5, select(0.3, 0.07, k == 2), k > 0);
        let d = edge_line(uv, level, width, k > 0);
        let core = clamp(1.0 - d, 0.0, 1.0);
        let halo = exp(-d * mix(1.2, 0.18, glow)) * glow;
        let hue = f32(k) * 0.18 + uv.y * 0.35 + uv.x * 0.15 - time * (0.05 + 0.5 * u.p3.w);
        let col = palette(hue);
        c += col * (core * 1.4 + halo * 0.9) + vec3<f32>(core * core * 0.5);
    }
    return c * strength;
}

fn backdrop(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(tex_d, samp, uv, 0.0).rgb;
}

// The Silhouette's final picture. tex_a: sil, tex_b: wave, tex_c: particles, tex_d: backdrop.
@fragment
fn fs_silhouette(in: VOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let s = sil(uv);
    let m = s.r;
    let style = u32(u.p0.z);
    var c = vec3<f32>(0.0);
    if u.p6.z > 0.5 && style != 1u {
        c = echo_trail(uv, 0.8);
    }
    switch style {
        // Liquid colour
        case 0u: {
            let rim = clamp(1.0 - edge_line(uv, 0.5, 1.5, false), 0.0, 1.0);
            c = mix(c, liquid(uv, s), m) + palette(u.p0.x * 0.1) * rim * 0.5;
        }
        // Rainbow echoes
        case 1u: {
            c = echo_trail(uv, 1.0);
            let body = palette(u.p0.x * 0.08) * 0.35 + vec3<f32>(0.65);
            c = mix(c, body, m * 0.92);
        }
        // Neon outline
        case 2u: {
            c += neon(uv, 1.0);
        }
        // Ripples
        case 3u: {
            let t = texel();
            let w = textureSampleLevel(tex_b, samp, uv, 0.0).r;
            let gx = textureSampleLevel(tex_b, samp, uv + vec2<f32>(t.x, 0.0), 0.0).r
                - textureSampleLevel(tex_b, samp, uv - vec2<f32>(t.x, 0.0), 0.0).r;
            let gy = textureSampleLevel(tex_b, samp, uv + vec2<f32>(0.0, t.y), 0.0).r
                - textureSampleLevel(tex_b, samp, uv - vec2<f32>(0.0, t.y), 0.0).r;
            let g = vec2<f32>(gx, gy);
            if u.p5.x > 0.5 {
                let bent = backdrop(uv + g * 0.04);
                c += bent * (0.85 + 0.6 * clamp(w, -1.0, 1.0)) + vec3<f32>(pow(length(g) * 2.0, 2.0)) * 0.3;
            } else {
                // Caustic-like light: bright where the surface folds.
                // Caustic-like light: thin bright crests on dark water.
                let light = smoothstep(0.03, 0.35, length(g)) * 1.2;
                let col = palette(w * 0.8 + u.p0.x * 0.03 + uv.x * 0.25);
                c += col * light * light * 1.4 + vec3<f32>(pow(light, 6.0)) * 0.15;
            }
            let rim = clamp(1.0 - edge_line(uv, 0.5, 1.2, false), 0.0, 1.0);
            c += palette(0.1 + u.p0.x * 0.05) * (rim * 0.5 + m * 0.08);
        }
        // Reveal / cut-out
        case 4u: {
            let b = backdrop(uv);
            let inside = select(m, 1.0 - m, u.p5.y > 0.5);
            var trail = 0.0;
            if u.p6.z > 0.5 {
                for (var k = 0; k < 12; k++) {
                    let a = age(k);
                    if a >= 0.0 && a < u.p7.x {
                        trail = max(trail, smoothstep(0.35, 0.65, echo_layer(uv, k)) * (1.0 - a / u.p7.x) * 0.6);
                    }
                }
                trail = select(trail, 0.0, u.p5.y > 0.5);
            }
            c = b * max(inside, trail);
            let rim = clamp(1.0 - edge_line(uv, 0.5, 1.5 + 4.0 * u.p5.z, false), 0.0, 1.0);
            c += palette(u.p0.x * 0.1 + uv.y * 0.3) * rim * u.p5.z * 1.2;
        }
        // Particles
        default: {
            // Cut the haze the feedback leaves so the sparks stay sparks.
            let pc = textureSampleLevel(tex_c, samp, uv, 0.0).rgb;
            c += max(pc - vec3<f32>(0.12), vec3<f32>(0.0)) * 1.5;
            let rim = clamp(1.0 - edge_line(uv, 0.5, 1.2, false), 0.0, 1.0);
            c += palette(u.p0.x * 0.07) * (rim * 0.35 + m * 0.05);
        }
    }
    if u.p6.w > 0.5 && style != 2u {
        c += neon(uv, 0.9);
    }
    // Soft shoulder: keeps bright colour from clipping into flat white on a cheap projector.
    c = c / (1.0 + 0.25 * max(max(c.r, c.g), c.b));
    return vec4<f32>(c * u.color_a.w * 1.25, 1.0);
}

// ---------------------------------------------------------------- Follow spot, Footsteps, Drawing

// Follow spot: items[i] = (x, y, radius, unused) in content units (radius in height units).
@fragment
fn fs_spots(in: VOut) -> @location(0) vec4<f32> {
    let p = aspect_uv(in.uv);
    var light = 0.0;
    var col = vec3<f32>(0.0);
    let n = i32(u.counts.x);
    let soft = u.p2.x;
    for (var i = 0; i < n; i++) {
        let it = u.items[i];
        let d = distance(p, vec2<f32>(it.x * u.color_b.w, it.y)) / max(it.z, 1e-3);
        let a = 1.0 - smoothstep(1.0 - max(soft, 0.02), 1.0, d);
        let glow = exp(-d * d * 2.0) * soft * 0.6;
        let v = clamp(a + glow, 0.0, 1.0);
        let c = mix(u.color_a.rgb, u.color_b.rgb, clamp(d * 0.8, 0.0, 1.0) * 0.5);
        col = col + c * v;
        light = max(light, v);
    }
    return vec4<f32>(min(col, vec3<f32>(1.0)) * u.p2.y * u.color_a.w, 1.0);
}

// A footprint (sole and toes) in its own frame: x across, y along (toes at +y), unit length.
fn foot(q: vec2<f32>, left: f32) -> f32 {
    let mirrored = vec2<f32>(q.x * left, q.y);
    let heel = length((mirrored - vec2<f32>(0.0, -0.3)) / vec2<f32>(0.11, 0.15));
    let ball = length((mirrored - vec2<f32>(0.035, 0.13)) / vec2<f32>(0.14, 0.17));
    let arch = length((mirrored - vec2<f32>(0.07, -0.08)) / vec2<f32>(0.06, 0.16));
    var d = min(min(heel, ball), arch);
    for (var t = 0; t < 5; t++) {
        let ft = f32(t);
        let toe = vec2<f32>(-0.075 + ft * 0.05, 0.39 - abs(ft - 0.6) * 0.03);
        let r = 0.045 - ft * 0.005;
        d = min(d, length(mirrored - toe) / r);
    }
    return 1.0 - smoothstep(0.85, 1.05, d);
}

// Footsteps: items[2i] = (x, y, dir x, dir y) and items[2i+1] = (length, alpha, left, unused).
@fragment
fn fs_steps(in: VOut) -> @location(0) vec4<f32> {
    let p = aspect_uv(in.uv);
    var c = vec3<f32>(0.0);
    let n = i32(u.counts.y);
    for (var i = 0; i < n; i++) {
        let a = u.items[2 * i];
        let b = u.items[2 * i + 1];
        let dir = normalize(vec2<f32>(a.z * u.color_b.w, a.w) + vec2<f32>(1e-5, 0.0));
        let side = vec2<f32>(-dir.y, dir.x);
        let d = p - vec2<f32>(a.x * u.color_b.w, a.y);
        let q = vec2<f32>(dot(d, side), dot(d, dir)) / max(b.x, 1e-3);
        let f = foot(q, select(-1.0, 1.0, b.z > 0.5));
        let col = select(u.color_b.rgb, u.color_a.rgb, b.z > 0.5);
        // Fresh prints glow white-hot, then cool to their colour.
        let hot = smoothstep(0.85, 1.0, b.y);
        c = max(c, mix(col, vec3<f32>(1.0), hot * 0.6) * f * b.y);
    }
    return vec4<f32>(c * u.color_a.w, 1.0);
}

fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
    return distance(p, a + ab * t);
}

// How opaque one spray segment lays paint on pixel `uv` this frame, like a spray can held at
// normal distance: a solid, near-opaque core; a grainy speckled rim where the hash stipple lives;
// and a faint sparse overspray just beyond the cone. The grain shifts each frame, so holding the
// can on one spot keeps filling speckles and the whole blob builds to solid over time.
fn spray_dab(p: vec2<f32>, uv: vec2<f32>, a: vec2<f32>, b: vec2<f32>, w: f32, spread: f32, i: i32, frame: f32) -> f32 {
    let d = segment_distance(p, a, b);
    let radius = w * (1.2 + 1.5 * spread);
    let inner = radius * 0.55;
    let halo = radius * 1.5;
    let cell = floor(uv / texel() * 0.9) + vec2<f32>(frame * 1.7, f32(i) * 0.37);
    let g = hash12(cell);
    if d <= inner {
        // Flat, opaque core: one confident pass already reads as a bold tag.
        return 0.95;
    }
    // Beyond the core: a solid shoulder that fades smoothly out (no seam), with grainy spray
    // speckle on top — dense just past the core, sparse overspray particles near the halo.
    let t = clamp((d - inner) / max(halo - inner, 1e-4), 0.0, 1.0);
    let base = 0.95 * (1.0 - smoothstep(0.0, 0.45, t));
    let density = pow(1.0 - t, 1.4);
    let speckle = select(0.0, 0.85 * density, g < density);
    return max(base, speckle);
}

// Drawable wall canvas: the old paint (faded) plus this frame's segments. tex_b: old canvas.
// items[2i] = (ax, ay, bx, by), items[2i+1] = (width, r, g, b) — the stroke's colour.
// draw0 = (style, spread, drips, palette count).
@fragment
fn fs_draw(in: VOut) -> @location(0) vec4<f32> {
    let p = aspect_uv(in.uv);
    var c = textureSampleLevel(tex_b, samp, in.uv, 0.0) * u.counts.w;
    let n = i32(u.counts.z);
    let spray = u.draw0.x > 0.5;
    let spread = u.draw0.y;
    let frame = u.draw1.z;
    for (var i = 0; i < n; i++) {
        let a = u.items[2 * i];
        let b = u.items[2 * i + 1];
        let pa = vec2<f32>(a.x * u.color_b.w, a.y);
        let pb = vec2<f32>(a.z * u.color_b.w, a.w);
        let w = max(b.x, 1e-3);
        let col = b.yzw;
        if spray {
            // A bold core in one pass; the speckled rim and overspray still build up over passes.
            let add = spray_dab(p, in.uv, pa, pb, w, spread, i, frame);
            c = vec4<f32>(mix(c.rgb, col, add), min(c.a + add, 1.0));
        } else {
            let d = segment_distance(p, pa, pb);
            let ink = 1.0 - smoothstep(w * 0.7, w, d);
            c = vec4<f32>(mix(c.rgb, col, ink), max(c.a, ink));
        }
    }
    // Drips: where spray paint has pooled, let it trickle down a few thin runs and thin out. Each
    // frame a pixel inherits the heavier paint just above it, so a run creeps down and tapers.
    // Only a few narrow columns ever run (so it reads as organic runs, not fixed stripes); only
    // genuinely pooled paint starts one; the <1 taper self-limits the run length even when the
    // canvas never fades; colour and alpha blend by the SAME factor so a run keeps its hue.
    if spray && u.draw0.z > 0.5 {
        let up = textureSampleLevel(tex_b, samp, in.uv - vec2<f32>(0.0, texel().y * 1.5), 0.0);
        let colsel = hash12(vec2<f32>(floor(in.uv.x / (texel().x * 3.0)), 7.0));
        let narrow = step(0.90, colsel);
        if narrow > 0.5 && up.a > 0.55 && up.a > c.a + 0.02 {
            let keep = up.a * 0.97;
            c = vec4<f32>(mix(c.rgb, up.rgb, keep), keep);
        }
    }
    return c;
}

// The hand cursors of a Drawable wall with a drawing camera (up to 9), kept in slots the
// drawing passes do not use: (x, y, radius, drawing). Radius in content heights.
fn cursor(i: i32) -> vec4<f32> {
    switch i {
        case 0: { return u.p1; }
        case 1: { return u.p2; }
        case 2: { return u.p3; }
        case 3: { return u.p4; }
        case 4: { return u.p5; }
        case 5: { return u.p6; }
        case 6: { return u.ages[0]; }
        case 7: { return u.ages[1]; }
        default: { return u.ages[2]; }
    }
}

// Never the white and gold of the editor's guides; of magenta, cyan and orange the host picks
// the one furthest from both paint colours (counts.y), so a cursor is never mistaken for paint.
fn cursor_colour(i: f32) -> vec3<f32> {
    if i < 0.5 {
        return vec3<f32>(1.0, 0.2, 0.85);
    }
    if i < 1.5 {
        return vec3<f32>(0.1, 0.95, 1.0);
    }
    return vec3<f32>(1.0, 0.55, 0.05);
}

// The on-wall palette strip and the hand cursors over a Drawable wall, as colour and coverage
// (alpha 0 where neither is). Shared by the picture (fs_draw_show) and the overlay drawn above
// "Don't light people" (fs_draw_overlay), so a hand reaching for a swatch never erases it.
fn draw_overlay(uv: vec2<f32>) -> vec4<f32> {
    var col = vec3<f32>(0.0);
    var cover = 0.0;
    // The on-wall palette strip: a row of swatches along one edge, the picked one framed in white.
    // The band height matches PALETTE_BAND in the core so a hand picks the swatch it is over.
    if u.draw1.y > 0.5 {
        let sw_n = i32(u.draw0.w);
        let band = 0.11;
        let top = u.draw1.x > 0.5;
        var inband = false;
        var v = 0.0;
        if top {
            inband = uv.y <= band;
            v = uv.y / band;
        } else {
            inband = uv.y >= 1.0 - band;
            v = (uv.y - (1.0 - band)) / band;
        }
        if inband && sw_n > 0 {
            let fx = uv.x * f32(sw_n);
            let idx = clamp(i32(fx), 0, sw_n - 1);
            // Swatches live in the reserved tail of `items` (last 16 slots), away from segments.
            let sw = u.items[112 + idx];
            let edgex = min(fract(fx), 1.0 - fract(fx));
            let inside = step(0.06, edgex);
            var sc = sw.rgb * inside;
            // Every swatch gets a thin frame that contrasts with it (light on dark colours, dark
            // on light ones), so a black swatch still shows on a black wall.
            let luma = dot(sw.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let thin = vec3<f32>(select(0.12, 0.62, luma < 0.4));
            let rim = inside * f32(edgex < 0.1 || v < 0.08 || v > 0.92);
            sc = mix(sc, thin, rim);
            // The picked swatch gets a bold white frame so you can see which colour is active.
            if sw.w > 0.5 {
                let frame = f32(edgex < 0.14 || v < 0.22 || v > 0.9);
                sc = mix(sc, vec3<f32>(1.0), frame);
            }
            col = sc;
            cover = 1.0;
        }
    }
    let p = aspect_uv(uv);
    let n = min(i32(u.counts.x), 9);
    for (var i = 0; i < n; i++) {
        let k = cursor(i);
        let d = distance(p, vec2<f32>(k.x * u.color_b.w, k.y));
        let r = max(k.z, 1e-3);
        let ring = 1.0 - smoothstep(r * 0.12, r * 0.22, abs(d - r));
        let disc = 1.0 - smoothstep(r * 0.85, r, d);
        // The cursor over what is covered so far (straight alpha "over").
        let a = select(ring, disc, k.w > 0.5);
        let next = a + cover * (1.0 - a);
        if next > 1e-5 {
            col = (cursor_colour(u.counts.y) * a + col * cover * (1.0 - a)) / next;
        }
        cover = next;
    }
    return vec4<f32>(col, cover);
}

// Drawable wall picture: the canvas with a soft glow, then the palette strip and the hand
// cursors (a ring while a hand hovers, a filled disc while it draws). tex_a: canvas.
@fragment
fn fs_draw_show(in: VOut) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(tex_a, samp, in.uv, 0.0);
    let t = texel() * 2.5;
    var g = vec3<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * TAU / 8.0;
        g += textureSampleLevel(tex_a, samp, in.uv + vec2<f32>(cos(a), sin(a)) * t, 0.0).rgb;
    }
    let paint = c.rgb + g / 8.0 * 0.45;
    let o = draw_overlay(in.uv);
    let col = mix(paint, o.rgb, o.a);
    return vec4<f32>(col * u.color_a.w, 1.0);
}

// Only the palette strip and the cursors, with their coverage in alpha, for the overlay above
// "Don't light people".
@fragment
fn fs_draw_overlay(in: VOut) -> @location(0) vec4<f32> {
    let o = draw_overlay(in.uv);
    return vec4<f32>(o.rgb * u.color_a.w, o.a);
}
