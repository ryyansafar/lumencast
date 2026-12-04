// Built-in content generators: test card, solid, plasma, rings, stripes, pulse, outline grid.

struct Params {
    time: f32,
    frame: u32,
    resolution: vec2<f32>,
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    mode: u32,
    speed: f32,
    scale: f32,
    // Brightness multiplier (dims the test card used as a placeholder for missing pictures).
    gain: f32,
};

@group(0) @binding(0) var<uniform> u: Params;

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

fn bar_color(i: u32) -> vec3<f32> {
    switch i {
        case 0u: { return vec3<f32>(0.75, 0.75, 0.75); }
        case 1u: { return vec3<f32>(0.75, 0.75, 0.0); }
        case 2u: { return vec3<f32>(0.0, 0.75, 0.75); }
        case 3u: { return vec3<f32>(0.0, 0.75, 0.0); }
        case 4u: { return vec3<f32>(0.75, 0.0, 0.75); }
        case 5u: { return vec3<f32>(0.75, 0.0, 0.0); }
        default: { return vec3<f32>(0.0, 0.0, 0.75); }
    }
}

// Segment bits: a=1 top, b=2 top-right, c=4 bottom-right, d=8 bottom, e=16 bottom-left,
// f=32 top-left, g=64 middle.
fn digit_bits(d: u32) -> u32 {
    switch d {
        case 0u: { return 0x3Fu; }
        case 1u: { return 0x06u; }
        case 2u: { return 0x5Bu; }
        case 3u: { return 0x4Fu; }
        case 4u: { return 0x66u; }
        case 5u: { return 0x6Du; }
        case 6u: { return 0x7Du; }
        case 7u: { return 0x07u; }
        case 8u: { return 0x7Fu; }
        default: { return 0x6Fu; }
    }
}

fn in_box(p: vec2<f32>, lo: vec2<f32>, hi: vec2<f32>) -> bool {
    return all(p >= lo) && all(p <= hi);
}

// p in a 1 x 2 digit cell, y down.
fn seven_seg(p: vec2<f32>, d: u32) -> bool {
    let b = digit_bits(d);
    let t = 0.2;
    var on = false;
    if (b & 1u) != 0u && in_box(p, vec2<f32>(0.1, 0.0), vec2<f32>(0.9, t)) { on = true; }
    if (b & 2u) != 0u && in_box(p, vec2<f32>(1.0 - t, 0.1), vec2<f32>(1.0, 0.95)) { on = true; }
    if (b & 4u) != 0u && in_box(p, vec2<f32>(1.0 - t, 1.05), vec2<f32>(1.0, 1.9)) { on = true; }
    if (b & 8u) != 0u && in_box(p, vec2<f32>(0.1, 2.0 - t), vec2<f32>(0.9, 2.0)) { on = true; }
    if (b & 16u) != 0u && in_box(p, vec2<f32>(0.0, 1.05), vec2<f32>(t, 1.9)) { on = true; }
    if (b & 32u) != 0u && in_box(p, vec2<f32>(0.0, 0.1), vec2<f32>(t, 0.95)) { on = true; }
    if (b & 64u) != 0u && in_box(p, vec2<f32>(0.1, 1.0 - t * 0.5), vec2<f32>(0.9, 1.0 + t * 0.5)) { on = true; }
    return on;
}

fn pow10(n: u32) -> u32 {
    var r = 1u;
    for (var k = 0u; k < n; k = k + 1u) {
        r = r * 10u;
    }
    return r;
}

const DIGITS: u32 = 6u;

// 0 = outside, 1 = backing plate, 2 = lit segment.
fn counter(px: vec2<f32>, origin: vec2<f32>, digit_w: f32, value: u32) -> u32 {
    let pitch = 1.35;
    let plate_lo = origin - vec2<f32>(digit_w * 0.4);
    let plate_hi = origin + vec2<f32>(digit_w * (pitch * f32(DIGITS) + 0.05), digit_w * 2.4);
    if !in_box(px, plate_lo, plate_hi) { return 0u; }
    let local = (px - origin) / digit_w;
    let i = floor(local.x / pitch);
    if i < 0.0 || i >= f32(DIGITS) || local.y < 0.0 || local.y > 2.0 { return 1u; }
    let p = vec2<f32>(local.x - i * pitch, local.y);
    let digit = (value / pow10(DIGITS - 1u - u32(i))) % 10u;
    if p.x <= 1.0 && seven_seg(p, digit) { return 2u; }
    return 1u;
}

fn test_card(in: VOut, t: f32) -> vec4<f32> {
    let res = u.resolution;
    let px = in.uv * res;
    var col = vec3<f32>(0.03, 0.03, 0.04);

    // Grid: square cells, 1.5 px lines.
    let cell = res.y / 9.0;
    let g = abs(fract(px / cell + 0.5) - 0.5) * cell;
    if min(g.x, g.y) < 1.5 { col = vec3<f32>(0.6); }

    // Colour bars scrolling horizontally in the middle band.
    if in.uv.y > 0.38 && in.uv.y < 0.62 {
        let x = fract(in.uv.x + t * 0.1);
        col = bar_color(u32(floor(x * 7.0)));
    }

    // Centre circle + cross.
    let d = length(px - res * 0.5);
    if abs(d - res.y * 0.3) < 2.0 { col = vec3<f32>(1.0); }
    if abs(px.x - res.x * 0.5) < 1.5 || abs(px.y - res.y * 0.5) < 1.5 { col = vec3<f32>(1.0); }

    // Vertical sweep line.
    let sweep = fract(t * 0.25) * res.x;
    if abs(px.x - sweep) < 3.0 { col = vec3<f32>(1.0, 1.0, 1.0); }

    // Border + orientation markers: TL red, TR green, BR blue, BL yellow.
    let m = res.y * 0.1;
    if px.x < m && px.y < m { col = vec3<f32>(1.0, 0.0, 0.0); }
    if px.x > res.x - m && px.y < m { col = vec3<f32>(0.0, 1.0, 0.0); }
    if px.x > res.x - m && px.y > res.y - m { col = vec3<f32>(0.0, 0.2, 1.0); }
    if px.x < m && px.y > res.y - m { col = vec3<f32>(1.0, 0.9, 0.0); }
    if px.x < 4.0 || px.y < 4.0 || px.x > res.x - 4.0 || px.y > res.y - 4.0 {
        col = vec3<f32>(1.0, 0.45, 0.0);
    }

    // Frame counter.
    let c = counter(px, vec2<f32>(m + res.y * 0.05, res.y * 0.04), res.y * 0.03, u.frame % 1000000u);
    if c == 1u { col = vec3<f32>(0.0); }
    if c == 2u { col = vec3<f32>(1.0, 1.0, 1.0); }

    return vec4<f32>(col, 1.0);
}

const TAU: f32 = 6.2831853;

fn plasma(uv: vec2<f32>, t: f32, s: f32) -> vec3<f32> {
    let p = (uv - 0.5) * 6.0 * s;
    let v = sin(p.x + t) + sin(p.y * 1.3 - t * 0.7) + sin((p.x + p.y) * 0.7 + t * 0.5)
        + sin(length(p) * 1.5 - t * 1.2);
    let k = 0.5 + 0.5 * sin(v * 1.2);
    return mix(u.color_a.rgb, u.color_b.rgb, k) * (0.35 + 0.65 * k);
}

fn rings(uv: vec2<f32>, t: f32, s: f32) -> vec3<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let d = length((uv - 0.5) * vec2<f32>(aspect, 1.0));
    let at = d * 6.0 * s - t * 0.5;
    let r = fract(at);
    let line = smoothstep(0.0, 0.08, r) * (1.0 - smoothstep(0.12, 0.2, r));
    var ring = u.color_a.rgb;
    if i32(floor(at)) % 2 != 0 {
        ring = u.color_b.rgb;
    }
    return ring * line;
}

fn stripes(uv: vec2<f32>, t: f32, s: f32) -> vec3<f32> {
    let x = fract((uv.x + uv.y * 0.35) * 8.0 * s - t * 0.4);
    let on = step(0.5, x);
    return mix(u.color_a.rgb, u.color_b.rgb, on);
}

fn pulse(uv: vec2<f32>, t: f32, s: f32) -> vec3<f32> {
    let k = pow(0.5 + 0.5 * sin(t * 2.0), 3.0);
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let radius = clamp(0.12 * s, 0.03, 0.5);
    let glow = smoothstep(0.0, radius, edge);
    return mix(u.color_b.rgb, u.color_a.rgb, k) * (0.25 + 0.75 * glow);
}

fn outline_grid(uv: vec2<f32>, t: f32, s: f32) -> vec3<f32> {
    let px = uv * u.resolution;
    let w = max(u.resolution.y * 0.012, 2.0);
    let border = px.x < w || px.y < w || px.x > u.resolution.x - w || px.y > u.resolution.y - w;
    let cells = 4.0 * s;
    let g = abs(fract(uv * cells + 0.5) - 0.5) / cells * u.resolution;
    let lines = min(g.x, g.y) < w * 0.35;
    let diag = abs(uv.x - uv.y) < 0.004 || abs(uv.x + uv.y - 1.0) < 0.004;
    var col = vec3<f32>(0.0);
    if lines || diag { col = u.color_a.rgb * 0.6; }
    if border { col = u.color_a.rgb; }
    let sweep = abs(fract(t * 0.2) - uv.x) < 0.003;
    if sweep { col = vec3<f32>(1.0); }
    return col;
}

fn generate(in: VOut, t: f32, s: f32) -> vec3<f32> {
    switch u.mode {
        case 0u: { return test_card(in, t).rgb; }
        case 1u: { return u.color_a.rgb; }
        case 2u: { return plasma(in.uv, t, s); }
        case 3u: { return rings(in.uv, t, s); }
        case 4u: { return stripes(in.uv, t, s); }
        case 5u: { return pulse(in.uv, t, s); }
        default: { return outline_grid(in.uv, t, s); }
    }
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let t = u.time * u.speed;
    let s = max(u.scale, 0.05);
    return vec4<f32>(generate(in, t, s) * u.gain, 1.0);
}
