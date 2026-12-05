// Shadow outline: draws around the shadows people cast on a projector's wall, after compositing
// and after the people mask, before the guides, with an adding blend (it only ever adds light).
//
// Everything is derived from one distance field in camera space (cells from the held body, see
// people_mask_fx), warped onto the projector image by a homography. `o` below is how far a pixel
// is outside the mask's Grow margin, in projector pixels at 1080 lines: the outline lives at
// o >= 0, so it never lands on people.

struct OutlineU {
    // Projector image (0..1) -> camera picture (0..1), and back (upper 3x3: the homography).
    cam_from_proj: mat4x4<f32>,
    proj_from_cam: mat4x4<f32>,
    // time (s), style, colour mode, strength (envelope included)
    a: vec4<f32>,
    // edge (cells from the body), cells per px at 1080 lines, thickness (px at 1080), speed
    b: vec4<f32>,
    // fixed colour (linear), fill (1 = wash the shadow)
    rgb: vec4<f32>,
    // output width, height (px), output px per px at 1080 lines, field range (cells)
    size: vec4<f32>,
    // echo layer ages in seconds (negative = empty), 8 layers
    ages: array<vec4<f32>, 2>,
};

@group(0) @binding(0) var<uniform> u: OutlineU;
@group(0) @binding(1) var field: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var echoes: texture_2d_array<f32>;
@group(0) @binding(4) var content: texture_2d<f32>;

const TAU: f32 = 6.28318530718;
const FAR: f32 = 1.0e4;
const ECHO_LAYERS: i32 = 8;
const ECHO_TRAIL: f32 = 1.6;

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

// ---------------------------------------------------------------- field

// The projector point in the camera picture; z = 1 when it is inside the picture.
fn to_camera(uv: vec2<f32>) -> vec3<f32> {
    let q = u.cam_from_proj * vec4<f32>(uv, 1.0, 0.0);
    if q.z <= 1e-6 {
        return vec3<f32>(0.0);
    }
    let c = q.xy / q.z;
    let inside = all(c >= vec2<f32>(0.0)) && all(c <= vec2<f32>(1.0));
    return vec3<f32>(c, select(0.0, 1.0, inside));
}

// Cells to px at 1080 lines, measured from the outline's edge. The edge sits a quarter cell past
// Grow: the smoothing below can pull the line in by about that much at sharp outer corners.
fn outside(cells: f32) -> f32 {
    return (cells - u.b.x - 0.25) / max(u.b.y, 1e-4);
}

// The field smoothed over about three cells (3 x 3 bilinear taps, 1-2-1 weights): the grid is
// coarse, and its staircase would show in a crisp line.
fn smooth_field(c: vec2<f32>) -> f32 {
    let step = vec2<f32>(1.5) / vec2<f32>(textureDimensions(field));
    var sum = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let w = f32((2 - abs(i)) * (2 - abs(j)));
            sum += textureSampleLevel(field, samp, c + vec2<f32>(f32(i), f32(j)) * step, 0.0).r * w;
        }
    }
    return sum / 16.0;
}

fn smooth_echo(c: vec2<f32>, layer: i32) -> f32 {
    let step = vec2<f32>(1.2) / vec2<f32>(textureDimensions(echoes).xy);
    var sum = textureSampleLevel(echoes, samp, c, layer, 0.0).r * 0.36;
    sum += textureSampleLevel(echoes, samp, c + vec2<f32>(step.x, step.y), layer, 0.0).r * 0.16;
    sum += textureSampleLevel(echoes, samp, c + vec2<f32>(-step.x, step.y), layer, 0.0).r * 0.16;
    sum += textureSampleLevel(echoes, samp, c + vec2<f32>(step.x, -step.y), layer, 0.0).r * 0.16;
    sum += textureSampleLevel(echoes, samp, c - vec2<f32>(step.x, step.y), layer, 0.0).r * 0.16;
    return sum;
}

// How far `uv` is outside the edge, px at 1080 lines (FAR off the camera picture).
fn distance_out(uv: vec2<f32>) -> f32 {
    let c = to_camera(uv);
    return select(FAR, outside(smooth_field(c.xy) * u.size.w), c.z > 0.5);
}

fn echo_out(uv: vec2<f32>, layer: i32) -> f32 {
    let c = to_camera(uv);
    return select(FAR, outside(smooth_echo(c.xy, layer) * u.size.w), c.z > 0.5);
}

fn age(i: i32) -> f32 {
    return u.ages[i / 4][i % 4];
}

// A line from o = 0 to o = w, antialiased over `aa`.
fn band(o: f32, w: f32, aa: f32) -> f32 {
    return smoothstep(-aa, aa, o) * (1.0 - smoothstep(w - aa, w + aa, o));
}

// ---------------------------------------------------------------- colour

fn ramp4(t: f32, c0: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>) -> vec3<f32> {
    let x = fract(t) * 4.0;
    let f = smoothstep(0.0, 1.0, fract(x));
    switch u32(x) {
        case 0u: { return mix(c0, c1, f); }
        case 1u: { return mix(c1, c2, f); }
        case 2u: { return mix(c2, c3, f); }
        default: { return mix(c3, c0, f); }
    }
}

// Deep neon colours (hot pink, violet, electric blue, cyan): they stay colour on a projector.
fn neon_ramp(t: f32) -> vec3<f32> {
    return ramp4(t, vec3<f32>(1.0, 0.08, 0.55), vec3<f32>(0.55, 0.1, 1.0), vec3<f32>(0.1, 0.35, 1.0), vec3<f32>(0.0, 0.95, 1.0));
}

// The picture at `uv`, brought to full brightness so the outline reads; the fixed colour where
// the picture is black.
fn from_content(uv: vec2<f32>) -> vec3<f32> {
    let px = vec2<f32>(1.0) / u.size.xy;
    var c = textureSampleLevel(content, samp, uv, 0.0).rgb * 0.4;
    c += textureSampleLevel(content, samp, uv + vec2<f32>(3.0, 0.0) * px, 0.0).rgb * 0.15;
    c += textureSampleLevel(content, samp, uv - vec2<f32>(3.0, 0.0) * px, 0.0).rgb * 0.15;
    c += textureSampleLevel(content, samp, uv + vec2<f32>(0.0, 3.0) * px, 0.0).rgb * 0.15;
    c += textureSampleLevel(content, samp, uv - vec2<f32>(0.0, 3.0) * px, 0.0).rgb * 0.15;
    let m = max(max(c.r, c.g), c.b);
    let vivid = c / max(m, 1e-3);
    return mix(u.rgb.rgb, vivid, smoothstep(0.02, 0.12, m));
}

// The outline's colour at `uv`; `look` is where the picture is read (just outside the edge),
// `hue` shifts the cycling gradient (ring or echo age).
fn colour(uv: vec2<f32>, look: vec2<f32>, hue: f32) -> vec3<f32> {
    switch u32(u.a.z) {
        case 0u: { return u.rgb.rgb; }
        case 2u: { return from_content(look); }
        default: {
            let t = u.a.x * 0.07 * u.b.w + uv.x * 0.35 + uv.y * 0.2 + hue;
            return neon_ramp(t);
        }
    }
}

// ---------------------------------------------------------------- styles

fn glow(o: f32, col: vec3<f32>) -> vec3<f32> {
    let t = u.b.z;
    let x = max(o, 0.0);
    let rise = smoothstep(0.0, 2.0 + 0.25 * t, o);
    let breathe = 0.9 + 0.1 * sin(u.a.x * u.b.w * 2.0);
    let a = rise * (0.7 * exp(-x / (1.2 * t + 3.0)) + 0.45 * exp(-x / (4.0 * t + 10.0)));
    return col * a * breathe * 1.5;
}

fn neon(o: f32, aa: f32, col: vec3<f32>) -> vec3<f32> {
    let t = u.b.z;
    let core = band(o, t, aa);
    let halo = smoothstep(0.0, 2.0 * aa, o) * exp(-max(o - 0.5 * t, 0.0) / (1.5 * t + 4.0)) * 0.5;
    return mix(col, vec3<f32>(1.0), 0.45 * core) * core * 1.2 + col * halo;
}

fn contours(uv: vec2<f32>, look: vec2<f32>, o: f32, aa: f32) -> vec3<f32> {
    let t = u.b.z * 0.6 + 1.0;
    let spacing = u.b.z * 4.0 + 16.0;
    let rings = 4.0;
    let phase = fract(u.a.x * u.b.w * 0.35);
    // The edge itself, steady, so a ring being born there never pops.
    var c = neon(o, aa, colour(uv, look, 0.0)) * 0.7;
    for (var k = 0; k < 5; k++) {
        let age = f32(k) + phase;
        let x = age / rings;
        if x > 1.0 {
            continue;
        }
        let r = age * spacing;
        let line = band(o - r, t, aa);
        let fade = pow(1.0 - x, 1.4);
        c += colour(uv, look, age * 0.08) * line * fade;
    }
    return c;
}

fn echo(uv: vec2<f32>, look: vec2<f32>, o: f32, aa: f32) -> vec3<f32> {
    let t = u.b.z;
    var c = neon(o, aa, colour(uv, look, 0.0));
    // Past outlines only where people are not now.
    let free = smoothstep(0.0, 2.0 * aa, o);
    for (var k = 0; k < ECHO_LAYERS; k++) {
        let a = age(k);
        if a < 0.0 || a > ECHO_TRAIL {
            continue;
        }
        let line = band(echo_out(uv, k), t * 0.8, aa);
        let fade = pow(1.0 - a / ECHO_TRAIL, 1.3);
        c = max(c, colour(uv, look, a * 0.3) * line * fade * free * 0.85);
    }
    return c;
}

// A soft wash of colour inside the shadow, brighter near its edge (only with fill on).
fn fill(o: f32, aa: f32, col: vec3<f32>) -> vec3<f32> {
    let inner = smoothstep(-(4.0 * u.b.z + 40.0), 0.0, o);
    return col * (0.2 + 0.35 * inner) * (1.0 - smoothstep(-aa, aa, o));
}

@fragment
fn fs_outline(in: VOut) -> @location(0) vec4<f32> {
    let o = distance_out(in.uv);
    // Derivatives first, in uniform control flow: the pixel size in o's units, and the outward
    // direction (where the picture is read for "From picture").
    let g = vec2<f32>(dpdx(o), dpdy(o));
    let aa = clamp(length(g), 0.5, 4.0);
    let dir = select(vec2<f32>(0.0), normalize(g), dot(g, g) > 1e-8 && o < FAR * 0.5);
    let look = in.uv + dir * (u.b.z + 6.0) * u.size.z / u.size.xy;
    if o > FAR * 0.5 {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    var c = vec3<f32>(0.0);
    switch u32(u.a.y) {
        case 0u: { c = glow(o, colour(in.uv, look, 0.0)); }
        case 1u: { c = neon(o, aa, colour(in.uv, look, 0.0)); }
        case 2u: { c = contours(in.uv, look, o, aa); }
        // Sparks: a faint edge here, the sparks themselves in their own pass.
        case 3u: { c = neon(o, aa, colour(in.uv, look, 0.0)) * 0.35; }
        default: { c = echo(in.uv, look, o, aa); }
    }
    if u.rgb.w > 0.5 {
        c += fill(o, aa, colour(in.uv, in.uv, 0.0));
    }
    return vec4<f32>(c * u.a.w, 1.0);
}

// ---------------------------------------------------------------- sparks

struct SOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) alpha: f32,
    @location(3) hue: f32,
};

// One quad per spark: a = (camera u, v, alpha, size px at 1080), b.x = hue.
@vertex
fn vs_spark(@builtin(vertex_index) i: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>) -> SOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[i];
    var out: SOut;
    let q = u.proj_from_cam * vec4<f32>(a.xy, 1.0, 0.0);
    if q.z <= 1e-6 {
        out.pos = vec4<f32>(2.0, 2.0, 0.0, 1.0);
        return out;
    }
    // The quad reaches 3 radii so the glow fades out inside it.
    let radius = a.w * 0.5 * 3.0 * u.size.z / u.size.xy;
    let uv = q.xy / q.z + corner * radius;
    out.pos = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    out.corner = corner * 3.0;
    out.alpha = a.z;
    out.hue = b.x;
    return out;
}

@fragment
fn fs_spark(in: SOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.corner, in.corner);
    let core = exp(-r2 * 2.5);
    let halo = exp(-r2 * 0.45) * 0.4;
    // Never on people: fade out at the edge of the Grow margin.
    let keep = smoothstep(0.0, 2.0, distance_out(in.uv));
    let col = colour(in.uv, in.uv, in.hue * 0.25);
    let c = (col * halo + mix(col, vec3<f32>(1.0), 0.6) * core) * in.alpha * keep;
    return vec4<f32>(c * u.a.w * 1.4, 1.0);
}
