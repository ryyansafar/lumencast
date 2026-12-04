// Trompe-l'œil scenes, drawn for one viewer. Every content pixel is a point P on the real
// wall; a ray from the viewer's eye through P is followed into a small 3D scene and the pixel
// takes the colour of what the ray meets. Seen from that eye, the flat wall becomes a window
// into the scene (or the scene comes out of it).
//
// Surface-local frame in metres: x right, y up, the wall is z = 0 with the surface's centre at
// the origin, the eye at z = +distance; behind the wall is z < 0. Scene parts are intersected
// analytically (exact, no step limit); only the cubes' soft shadows march a distance field.
// Scenes are laid out for a viewer straight in front of the surface (`anchored`), so they fit
// at any distance and eye height; moving sideways then shows true parallax.

struct Params {
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    // xyz: the eye (m); w: scene time (s) from the surface's own clock.
    eye: vec4<f32>,
    // xy: the surface's real size W x H (m); zw: content texture size (px).
    wall: vec4<f32>,
    // x: depth 0..1, y: punch 0..1, z: light direction (radians, 0 = from the right).
    look: vec4<f32>,
    // x: preset (0 window, 1 tunnel, 2 cubes, 3 room, 4 bricks), y: frame counter, z: number
    // of objects.
    mode: vec4<u32>,
    // Breaking wall: the first cell (column, row) of the breach's box and its size in cells.
    cells: vec4<i32>,
    // Breaking wall: one bit per cell of that box, row by row, set once its brick has left.
    left: array<vec4<u32>, 4>,
    // Cubes: centre and half size, then the columns of the rotation (`trompe::cubes`). Bricks
    // in flight: centre and column, then the rotation's columns, the first with the row.
    objects: array<vec4<f32>, 384>,
};

@group(0) @binding(0) var<uniform> u: Params;

// The preset this pipeline draws. There is one pipeline per preset, so each is compiled with
// only its own code (much cheaper registers than one shader for all five).
override PRESET: u32 = 0u;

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

const FAR: f32 = 1e6;
const CUBES: u32 = 5u;

// The current pixel's ray.
struct Ray {
    // The eye.
    e: vec3<f32>,
    // Unit direction from the eye through the wall point.
    d: vec3<f32>,
    // The wall point (z = 0).
    p: vec3<f32>,
    // Distance from the eye to p.
    tw: f32,
    // Angle one content pixel covers, seen from the eye (radians).
    cone: f32,
};

// ---------------------------------------------------------------------------------------------
// Hashes and noise.

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn hash_u(c: vec2<i32>, salt: u32) -> u32 {
    return pcg(bitcast<u32>(c.x) ^ pcg(bitcast<u32>(c.y) ^ pcg(salt)));
}

fn hash1(c: vec2<i32>, salt: u32) -> f32 {
    return f32(hash_u(c, salt) >> 8u) / 16777216.0;
}

fn hash2(c: vec2<i32>, salt: u32) -> vec2<f32> {
    let h = hash_u(c, salt);
    return vec2<f32>(f32(h >> 8u), f32(pcg(h) >> 8u)) / 16777216.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * (3.0 - 2.0 * f);
    let c = vec2<i32>(i);
    let a = hash1(c, 7u);
    let b = hash1(c + vec2<i32>(1, 0), 7u);
    let d = hash1(c + vec2<i32>(0, 1), 7u);
    let e = hash1(c + vec2<i32>(1, 1), 7u);
    return mix(mix(a, b, w.x), mix(d, e, w.x), w.y);
}

fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var amp = 0.5;
    var sum = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        sum = sum + amp * noise(p);
        p = vec2<f32>(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6) + vec2<f32>(3.1, 1.7);
        amp = amp * 0.5;
    }
    return sum;
}

// ---------------------------------------------------------------------------------------------
// Small helpers.

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Punch, for projectors whose black is grey: near-black goes to black, the rest gets brighter
// (black stays black, white stays white) and more colourful.
fn punch(c0: vec3<f32>, k: f32) -> vec3<f32> {
    let c = max(c0 - vec3<f32>(0.015 * k), vec3<f32>(0.0));
    let g = 1.0 + 1.6 * k;
    let lifted = c * g / (vec3<f32>(1.0) + (g - 1.0) * c);
    let y = luma(lifted);
    return clamp(mix(vec3<f32>(y), lifted, 1.0 + 0.5 * k), vec3<f32>(0.0), vec3<f32>(1.0));
}

// Unit vector towards the light: its angle in the wall plane, `z` how much it comes from the
// viewer's side.
fn light_dir(z: f32) -> vec3<f32> {
    let a = u.look.z;
    return normalize(vec3<f32>(cos(a), sin(a), z));
}

// The point at depth z (z < 0 behind the wall, z > 0 in front of it) that a viewer standing
// straight in front of the surface sees through wall point w.
fn anchored(w: vec2<f32>, z: f32) -> vec3<f32> {
    let e0 = vec2<f32>(0.0, u.eye.y);
    let k = (u.eye.z - z) / u.eye.z;
    return vec3<f32>(e0 + (w - e0) * k, z);
}

// World size at depth z of something that looks `size` metres big on the wall.
fn grow(size: f32, z: f32) -> f32 {
    return size * (u.eye.z - z) / u.eye.z;
}

// Distance along d from o to a sphere (FAR when it misses).
fn sphere(o: vec3<f32>, d: vec3<f32>, c: vec3<f32>, r: f32) -> f32 {
    let oc = o - c;
    let b = dot(oc, d);
    let h = b * b - (dot(oc, oc) - r * r);
    if h < 0.0 {
        return FAR;
    }
    let t = -b - sqrt(h);
    return select(FAR, t, t > 0.0);
}

// Distances along d from p (inside the box |x| < h.x, |y| < h.y) to its x and y side walls.
fn exit_sides(p: vec2<f32>, d: vec2<f32>, h: vec2<f32>) -> vec2<f32> {
    let dd = select(d, vec2<f32>(1e-9), abs(d) < vec2<f32>(1e-9));
    return (sign(dd) * h - p) / dd;
}

// Coverage (0..1) of lines `lw` wide every `g` along x, for a pixel `fp` wide. Lines thinner
// than a pixel get fainter instead of flickering; far away they fade to their average.
fn grid_line(x: f32, g: f32, lw: f32, fp0: f32) -> f32 {
    let fp = max(fp0, 1e-5);
    let dist = abs(fract(x / g + 0.5) - 0.5) * g;
    let w = max(lw, fp);
    let cover = (1.0 - smoothstep(0.5 * (w - fp), 0.5 * (w + fp), dist)) * (lw / w);
    return mix(cover, lw / g, smoothstep(0.35 * g, g, fp));
}

// 0..1: a band `width` wide along the surface's edges, at wall point p.
fn edge_band(p: vec3<f32>, width: f32, fp: f32) -> f32 {
    let h = 0.5 * u.wall.xy;
    let edge = min(h.x - abs(p.x), h.y - abs(p.y));
    return 1.0 - smoothstep(width, width + 1.5 * fp, edge);
}

// The thin bright frame of the window and room scenes.
fn frame_color() -> vec3<f32> {
    return mix(vec3<f32>(1.0), u.color_b.rgb, 0.25);
}

// ---------------------------------------------------------------------------------------------
// Space: nebula, stars at several depths, a ringed planet and a moon, behind the wall. Used by
// the window and seen through the holes of the breaking wall. `o` is where the ray leaves the
// wall (z <= 0) and `t0` its distance from the eye.

// `rich` adds a second layer of detail (the window); the breaking wall's holes use one.
fn nebula(o: vec3<f32>, d: vec3<f32>, z: f32, rich: bool) -> vec3<f32> {
    let s = (z - o.z) / d.z;
    let k = (u.eye.z - z) / u.eye.z;
    let q = (o + d * s).xy / k;
    let p = q / min(u.wall.x, u.wall.y) * 2.2 + vec2<f32>(u.eye.w * 0.004, 0.0);
    let n = fbm(p);
    var n2 = fract(n * 3.7);
    if rich {
        n2 = fbm(p * 1.9 + vec2<f32>(5.2, 1.3));
    }
    let cloud = smoothstep(0.42, 0.95, n);
    let wisps = smoothstep(0.45, 0.9, n2);
    let c = mix(u.color_a.rgb, u.color_b.rgb, smoothstep(0.3, 0.7, n2));
    return c * cloud * (0.05 + 0.3 * wisps * wisps) + vec3<f32>(0.001, 0.0015, 0.004);
}

// One layer of stars on the plane z: some cells of a grid get a star. `cell` and `size` are how
// big a cell and a star look on the wall, `gain` how bright the layer is.
fn stars(o: vec3<f32>, d: vec3<f32>, t0: f32, cone: f32, z: f32, cell: f32, size: f32, gain: f32, salt: u32) -> vec3<f32> {
    let s = (z - o.z) / d.z;
    if s <= 0.0 {
        return vec3<f32>(0.0);
    }
    let k = (u.eye.z - z) / u.eye.z;
    let c = cell * k;
    // Every layer drifts by the same distance, so near stars seem to move faster.
    let q = (o + d * s).xy + vec2<f32>(0.6, 0.22) * (u.eye.w * 0.035);
    let g = floor(q / c);
    let gi = vec2<i32>(g);
    let h = hash2(gi, salt);
    if h.x > 0.55 {
        return vec3<f32>(0.0);
    }
    let at = (g + vec2<f32>(0.2) + 0.6 * hash2(gi, salt + 1u)) * c;
    let dist = length(q - at);
    let fp = (t0 + s) * cone;
    let r = size * k * (0.45 + h.y);
    let rr = max(r, 0.6 * fp);
    let core = (1.0 - smoothstep(rr, rr + fp, dist)) * (r * r) / (rr * rr);
    let halo = 0.06 * r * r / (dist * dist + r * r);
    let twinkle = 0.78 + 0.22 * sin(u.eye.w * (1.3 + 2.0 * h.y) + 40.0 * h.x);
    let tint = mix(vec3<f32>(1.0), mix(u.color_a.rgb, u.color_b.rgb, h.y), 0.3);
    return tint * (gain * twinkle * (core + halo));
}

// A ringed planet at c (radius r), lit from lp, as premultiplied colour and coverage.
fn planet(o: vec3<f32>, d: vec3<f32>, t0: f32, cone: f32, c: vec3<f32>, r: f32, lp: vec3<f32>) -> vec4<f32> {
    let axis = normalize(vec3<f32>(0.28, 1.0, 0.42));
    let ca = u.color_a.rgb;
    let cb = u.color_b.rgb;
    // The rings: a disc in the plane through c, across `axis`.
    var ring = vec4<f32>(0.0);
    var tr = FAR;
    let dn = dot(d, axis);
    if abs(dn) > 1e-4 {
        let t = dot(c - o, axis) / dn;
        let rad = length(o + d * t - c) / r;
        if t > 0.0 && rad > 1.3 && rad < 2.3 {
            tr = t;
            let band = 0.5 + 0.5 * sin(rad * 38.0) * sin(rad * 11.0 + 1.3);
            let gap = smoothstep(1.66, 1.7, rad) * (1.0 - smoothstep(1.77, 1.81, rad));
            let edges = smoothstep(1.3, 1.36, rad) * (1.0 - smoothstep(2.12, 2.3, rad));
            let dens = (0.35 + 0.65 * band) * (1.0 - 0.9 * gap) * edges;
            let shade = select(1.0, 0.12, sphere(o + d * t, lp, c, r) < FAR);
            let lit = (0.3 + 0.7 * abs(dot(axis, lp))) * shade;
            let a = clamp(dens * 0.85, 0.0, 1.0);
            ring = vec4<f32>(mix(ca, vec3<f32>(1.0, 0.95, 0.85), 0.55) * lit * a, a);
        }
    }
    // The body, with a soft edge one pixel wide.
    let along = dot(c - o, d);
    let miss = length(c - o - d * along);
    let fp = (t0 + max(along, 0.0)) * cone;
    let cover = (1.0 - smoothstep(r - fp, r + fp, miss)) * select(0.0, 1.0, along > 0.0);
    var body = vec4<f32>(0.0);
    var ts = FAR;
    if cover > 0.0 {
        ts = sphere(o, d, c, r);
        let hit = select(o + d * ts, c + normalize(o + d * along - c) * r, ts >= FAR);
        let n = normalize(hit - c);
        let side = normalize(cross(axis, vec3<f32>(0.0, 0.0, 1.0)));
        let lat = dot(n, axis);
        let lon = atan2(dot(n, cross(side, axis)), dot(n, side)) + u.eye.w * 0.03;
        let bands = fbm(vec2<f32>(lat * 6.0 + 0.3 * sin(lon * 3.0), lon * 0.7 + lat * 2.0));
        let storm = smoothstep(0.62, 0.7, bands) * 0.35;
        let base = mix(ca * 0.85, mix(ca, cb, 0.4) + vec3<f32>(0.12), smoothstep(0.38, 0.62, bands)) + vec3<f32>(storm);
        // The rings' shadow on the body.
        var shadow = 1.0;
        let ln = dot(lp, axis);
        if abs(ln) > 1e-3 {
            let rad = length(hit + lp * (dot(c - hit, axis) / ln) - c) / r;
            shadow = 1.0 - 0.55 * smoothstep(1.32, 1.4, rad) * (1.0 - smoothstep(2.1, 2.25, rad));
        }
        let lit = smoothstep(-0.12, 0.45, dot(n, lp)) * shadow;
        let rim = pow(1.0 - max(dot(n, -d), 0.0), 3.0) * (0.25 + 0.75 * lit);
        body = vec4<f32>((base * (0.03 + 0.97 * lit) + cb * rim * 0.7) * cover, cover);
    }
    // Rings in front of the body cover it; behind it they are hidden.
    if tr < ts {
        return ring + body * (1.0 - ring.a);
    }
    return body + ring * (1.0 - body.a);
}

// A small cratered moon at c (radius r).
fn moon(o: vec3<f32>, d: vec3<f32>, t0: f32, cone: f32, c: vec3<f32>, r: f32, lp: vec3<f32>) -> vec4<f32> {
    let along = dot(c - o, d);
    let miss = length(c - o - d * along);
    let fp = (t0 + max(along, 0.0)) * cone;
    let cover = (1.0 - smoothstep(r - fp, r + fp, miss)) * select(0.0, 1.0, along > 0.0);
    if cover <= 0.0 {
        return vec4<f32>(0.0);
    }
    let ts = sphere(o, d, c, r);
    let hit = select(o + d * ts, c + normalize(o + d * along - c) * r, ts >= FAR);
    let n = normalize(hit - c);
    let craters = smoothstep(0.5, 0.72, noise(n.xy * 4.0 + n.z * 2.0 + vec2<f32>(9.0)));
    let base = mix(vec3<f32>(0.62), u.color_b.rgb, 0.3) * (1.0 - 0.35 * craters);
    let lit = smoothstep(-0.05, 0.5, dot(n, lp));
    return vec4<f32>(base * (0.02 + 0.98 * lit) * cover, cover);
}

fn space(r: Ray, o: vec3<f32>, t0: f32, rich: bool) -> vec3<f32> {
    let d = r.d;
    let m = min(u.wall.x, u.wall.y);
    let kz = mix(0.4, 1.6, u.look.x);
    let zp = -mix(7.0, 48.0, u.look.x);
    let zm = -(0.35 + 1.4 * kz);
    let lp = light_dir(0.35);
    // Far to near: nebula and the farthest stars, the planet, nearer stars, the moon, the
    // nearest stars.
    var col = nebula(o, d, zp * 3.0, rich) + stars(o, d, t0, r.cone, zp * 1.8, 0.09 * m, 0.0032 * m, 0.5, 11u);
    let pc = anchored(vec2<f32>(0.2 * u.wall.x, 0.1 * u.wall.y), zp);
    let pl = planet(o, d, t0, r.cone, pc, grow(0.23 * m, zp), lp);
    col = col * (1.0 - pl.a) + pl.rgb;
    col = col + stars(o, d, t0, r.cone, -14.0 * kz, 0.11 * m, 0.0036 * m, 0.6, 23u);
    col = col + stars(o, d, t0, r.cone, -4.5 * kz, 0.14 * m, 0.0042 * m, 0.75, 37u);
    let mc = anchored(vec2<f32>(-0.3 * u.wall.x, -0.2 * u.wall.y), zm);
    let mo = moon(o, d, t0, r.cone, mc, grow(0.055 * m, zm), lp);
    col = col * (1.0 - mo.a) + mo.rgb;
    col = col + stars(o, d, t0, r.cone, -1.6 * kz, 0.2 * m, 0.005 * m, 0.9, 41u);
    col = col + stars(o, d, t0, r.cone, -0.6 * kz, 0.3 * m, 0.006 * m, 1.0, 53u);
    return col;
}

// ---------------------------------------------------------------------------------------------
// 0. Window to space: a thin bright frame, the window's reveal (its inner sides, which show
// from the viewer's angle) and space beyond.

fn window_scene(r: Ray) -> vec3<f32> {
    let h = 0.5 * u.wall.xy;
    let m = min(u.wall.x, u.wall.y);
    let fp = r.tw * r.cone / max(abs(r.d.z), 0.1);
    let frame = edge_band(r.p, 0.016 * m, fp);
    let reveal = 0.05 * m + 0.04;
    let sides = exit_sides(r.p.xy, r.d.xy, h);
    let s_side = min(sides.x, sides.y);
    let s_back = reveal / max(-r.d.z, 1e-6);
    var col: vec3<f32>;
    if s_side < s_back {
        let hit = r.p + r.d * s_side;
        let n = select(vec3<f32>(0.0, -sign(r.d.y), 0.0), vec3<f32>(-sign(r.d.x), 0.0, 0.0), sides.x < sides.y);
        let lit = 0.3 + 0.7 * max(dot(n, light_dir(0.6)), 0.0);
        let deep = 0.55 + 0.45 * (1.0 + hit.z / reveal);
        col = mix(vec3<f32>(0.45), u.color_b.rgb * 0.55, 0.25) * lit * deep;
    } else {
        col = space(r, r.p + r.d * s_back, r.tw + s_back, true);
    }
    return mix(col, frame_color(), frame);
}

// ---------------------------------------------------------------------------------------------
// 1. Hole / tunnel: a round hole opening into a tube with ribs, lit rings travelling inwards
// and a glowing portal at the far end.

fn portal(hit: vec3<f32>, radius: f32) -> vec3<f32> {
    let q = hit.xy / radius;
    let rr = length(q);
    let a = atan2(q.y, q.x);
    let swirl = 0.5 + 0.5 * sin(5.0 * a + 9.0 * rr - u.eye.w * 1.6);
    let core = exp(-rr * rr * 5.0);
    let c = mix(u.color_b.rgb, u.color_a.rgb, swirl * smoothstep(0.1, 0.8, rr));
    return c * (0.35 + 0.65 * swirl) * (1.0 - smoothstep(0.6, 1.0, rr)) + vec3<f32>(core);
}

fn tunnel_scene(r: Ray) -> vec3<f32> {
    let m = min(u.wall.x, u.wall.y);
    let R = 0.46 * m;
    let fpw = r.tw * r.cone / max(abs(r.d.z), 0.1);
    let rp = length(r.p.xy);
    // The lip of the hole, and the tunnel's light spilling onto the wall around it.
    let lip = 1.0 - smoothstep(0.006 * m, 0.006 * m + 1.5 * fpw, abs(rp - R));
    let spill = u.color_b.rgb * 0.03 * exp(-max(rp - R, 0.0) / (0.05 * m));
    if rp > R {
        return spill + frame_color() * lip;
    }
    let len = mix(4.0, 40.0, u.look.x);
    let spacing = 0.42 * R;
    let rib_w = 0.34 * spacing;
    let rin = 0.9 * R;
    let o = r.p.xy;
    let dxy = r.d.xy;
    let a = max(dot(dxy, dxy), 1e-12);
    let b = dot(o, dxy);
    // Where the ray reaches radius rin (the ribs' inner edge) and R (the tube), from the wall.
    let c_in = dot(o, o) - rin * rin;
    let s_in = select(0.0, (-b + sqrt(max(b * b - a * c_in, 0.0))) / a, c_in < 0.0);
    let s_out = (-b + sqrt(max(b * b - a * (dot(o, o) - R * R), 0.0))) / a;
    let dz = min(r.d.z, -1e-6);
    let s_cap = -len / dz;
    // Ribs fill z in [-(k * spacing) - rib_w, -(k * spacing)] for k = 1, 2, ...
    let u_in = s_in * -dz / spacing;
    let k = floor(u_in);
    var s = s_out;
    var n: vec3<f32>;
    var kind = 0;
    if k >= 1.0 && u_in - k <= rib_w / spacing {
        s = s_in;
        kind = 1;
    } else {
        let s_front = (k + 1.0) * spacing / -dz;
        if s_front < s_out {
            s = s_front;
            kind = 2;
        }
    }
    if s > s_cap {
        let hit = r.p + r.d * s_cap;
        return portal(hit, R) * 0.9 + frame_color() * lip;
    }
    let hit = r.p + r.d * s;
    let radial = vec3<f32>(hit.xy / max(length(hit.xy), 1e-6), 0.0);
    if kind == 2 {
        n = vec3<f32>(0.0, 0.0, 1.0);
    } else {
        n = -radial;
    }
    let t = r.tw + s;
    let fp = t * r.cone / max(abs(dot(n, r.d)), 0.12);
    let zu = -hit.z / spacing;
    // Rings of light: a band every few ribs, moving deeper over time.
    let wave = zu * 0.25 - u.eye.w * 0.45;
    let w = fract(wave);
    let band = smoothstep(0.0, 0.05, w) * (1.0 - smoothstep(0.05, 0.42, w));
    let ring_col = mix(u.color_a.rgb, u.color_b.rgb, f32(i32(floor(wave)) & 1));
    let head = max(dot(n, -r.d), 0.0);
    var col = vec3<f32>(0.0);
    if kind == 2 {
        // A rib's front face: brightest at its inner edge, where it catches the light.
        let edge = 1.0 - smoothstep(0.0, 0.08 * R + fp, length(hit.xy) - rin);
        col = mix(vec3<f32>(0.08), ring_col * 0.5, 0.35) * head + ring_col * band * (0.6 + 1.4 * edge);
        col = col + frame_color() * edge * 0.25;
    } else if kind == 1 {
        col = vec3<f32>(0.1) * (0.3 + 0.7 * head) + ring_col * band * 0.9;
    } else {
        // The tube wall between ribs, with panel seams along it.
        let ang = atan2(hit.y, hit.x) / 6.2831853 * 14.0;
        let seam = grid_line(ang * R * 0.45, R * 0.45, 0.01 * R, fp);
        col = vec3<f32>(0.035) * (0.4 + 0.6 * head) * (1.0 - 0.5 * seam) + ring_col * band * 0.35;
    }
    // Fog: the far end fades into the portal's glow.
    let fog = exp(-(-hit.z) / (0.42 * len));
    col = col * fog + u.color_b.rgb * 0.05 * (1.0 - fog);
    return col + frame_color() * lip;
}

// ---------------------------------------------------------------------------------------------
// 2. Pop-out cubes: a few cubes float in front of the wall, turning slowly; the lit wall
// behind them catches their soft shadows.

struct Cube {
    c: vec3<f32>,
    h: f32,
    // Local to world (a rotation, so its transpose goes back).
    rot: mat3x3<f32>,
};

// Cube i, placed for this frame on the CPU (`trompe::cubes`).
fn cube(i: u32) -> Cube {
    let a = u.objects[i * 4u];
    let rot = mat3x3<f32>(u.objects[i * 4u + 1u].xyz, u.objects[i * 4u + 2u].xyz, u.objects[i * 4u + 3u].xyz);
    return Cube(a.xyz, a.w, rot);
}

fn sd_box(p: vec3<f32>, h: f32) -> f32 {
    let q = abs(p) - vec3<f32>(h);
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

// Soft shadow (1 = lit) at wall point p from the light in direction l, marching the cubes'
// distance field. Cubes nowhere near the shadow ray are skipped first, so most of the wall
// costs nothing.
fn cube_shadow(p: vec3<f32>, l: vec3<f32>) -> f32 {
    var near = 0u;
    var tmax = 0.0;
    for (var i = 0u; i < CUBES; i = i + 1u) {
        let c = cube(i);
        let v = c.c - p;
        let along = dot(v, l);
        let off = length(v - l * along);
        if along > 0.0 && off < 1.8 * c.h + 0.2 * along {
            near = near | (1u << i);
            tmax = max(tmax, along + 1.8 * c.h);
        }
    }
    if near == 0u {
        return 1.0;
    }
    var res = 1.0;
    var t = 0.01;
    for (var n = 0; n < 32; n = n + 1) {
        let x = p + l * t;
        var dist = FAR;
        for (var i = 0u; i < CUBES; i = i + 1u) {
            if (near & (1u << i)) != 0u {
                let c = cube(i);
                // v * rot is the transpose of rot times v: world to the cube's own frame.
                dist = min(dist, sd_box((x - c.c) * c.rot, c.h));
            }
        }
        res = min(res, 7.0 * dist / t);
        t = t + clamp(dist, 0.015, 0.3);
        if res < 0.004 || t > tmax {
            break;
        }
    }
    return smoothstep(0.0, 1.0, clamp(res, 0.0, 1.0));
}

fn cubes_scene(r: Ray) -> vec3<f32> {
    let l = light_dir(1.0);
    // The nearest cube in front of the wall.
    var best = r.tw;
    var hit_i = CUBES;
    var ln = vec3<f32>(0.0);
    var lp = vec3<f32>(0.0);
    for (var i = 0u; i < CUBES; i = i + 1u) {
        let c = cube(i);
        let o = (r.e - c.c) * c.rot;
        let d0 = r.d * c.rot;
        let d = select(d0, vec3<f32>(1e-9), abs(d0) < vec3<f32>(1e-9));
        let t1 = (vec3<f32>(-c.h) - o) / d;
        let t2 = (vec3<f32>(c.h) - o) / d;
        let tn = min(t1, t2);
        let tf = max(t1, t2);
        let t_in = max(tn.x, max(tn.y, tn.z));
        let t_out = min(tf.x, min(tf.y, tf.z));
        if t_in < t_out && t_in > 0.0 && t_in < best {
            best = t_in;
            hit_i = i;
            lp = o + d0 * t_in;
            if t_in == tn.x {
                ln = vec3<f32>(-sign(d0.x), 0.0, 0.0);
            } else if t_in == tn.y {
                ln = vec3<f32>(0.0, -sign(d0.y), 0.0);
            } else {
                ln = vec3<f32>(0.0, 0.0, -sign(d0.z));
            }
        }
    }
    if hit_i < CUBES {
        let c = cube(hit_i);
        let n = c.rot * ln;
        let dif = max(dot(n, l), 0.0);
        let tint = mix(u.color_a.rgb, u.color_b.rgb, f32(hit_i) / f32(CUBES - 1u) * 0.35);
        let face = tint * (0.16 + 0.84 * dif) + u.color_b.rgb * 0.06;
        // Bright edges and an inset line on every face.
        let q = abs(lp) / c.h;
        let mx = max(q.x, max(q.y, q.z));
        let mn = min(q.x, min(q.y, q.z));
        let e = 1.0 - (q.x + q.y + q.z - mx - mn);
        let fp = best * r.cone / max(abs(dot(n, r.d)), 0.2) / c.h;
        let edge = 1.0 - smoothstep(0.05, 0.05 + fp, e);
        let inset = 1.0 - smoothstep(0.012, 0.012 + fp, abs(e - 0.26));
        let glow = mix(vec3<f32>(1.0), u.color_b.rgb, 0.35);
        return mix(face, glow, edge * 0.9) + u.color_b.rgb * inset * 0.45;
    }
    // The wall: evenly lit so the shadows read, with faint tiles.
    let m = min(u.wall.x, u.wall.y);
    let fp = r.tw * r.cone / max(abs(r.d.z), 0.1);
    let g = 0.125 * m;
    let tiles = max(grid_line(r.p.x, g, 0.004 * m, fp), grid_line(r.p.y, g, 0.004 * m, fp));
    let q = r.p.xy / (0.5 * u.wall.xy);
    let vignette = 1.0 - 0.18 * dot(q, q);
    let lit = 0.3 + 0.7 * cube_shadow(r.p, l) * max(l.z, 0.0);
    let base = mix(vec3<f32>(0.4), u.color_b.rgb * 0.5 + vec3<f32>(0.12), 0.3);
    return base * vignette * lit * (1.0 - 0.15 * tiles);
}

// ---------------------------------------------------------------------------------------------
// 3. Room extension: a glowing grid room behind the wall (floor, ceiling, sides and a far wall
// with a sun), fading into fog, the lines sliding slowly inwards.

fn room_scene(r: Ray) -> vec3<f32> {
    let h = 0.5 * u.wall.xy;
    let m = min(u.wall.x, u.wall.y);
    let fpw = r.tw * r.cone / max(abs(r.d.z), 0.1);
    let frame = edge_band(r.p, 0.01 * m, fpw);
    let len = mix(2.5, 24.0, u.look.x);
    let sides = exit_sides(r.p.xy, r.d.xy, h);
    let s_back = len / max(-r.d.z, 1e-6);
    let s = min(min(sides.x, sides.y), s_back);
    let hit = r.p + r.d * s;
    let g = m / 6.0;
    let lw = 0.035 * g;
    let slide = u.eye.w * 0.25 * g;
    var n: vec3<f32>;
    var lines: f32;
    var col: vec3<f32>;
    if s == s_back {
        n = vec3<f32>(0.0, 0.0, 1.0);
        let fp = (r.tw + s) * r.cone / max(abs(r.d.z), 0.05);
        lines = max(grid_line(hit.x, g, lw, fp), grid_line(hit.y + h.y, g, lw, fp));
        // A banded sun low on the far wall, and the horizon glowing under it.
        let sun_c = vec2<f32>(0.0, -0.05 * u.wall.y);
        let sr = 0.32 * m;
        let sd = length(hit.xy - sun_c) / sr;
        let bands = step(0.55, fract((hit.y - sun_c.y) / (0.09 * sr) + 0.5)) + step(0.0, hit.y - sun_c.y);
        let sun = (1.0 - smoothstep(1.0 - fp / sr, 1.0 + fp / sr, sd)) * min(bands, 1.0);
        let sun_col = mix(u.color_b.rgb, u.color_a.rgb * 0.6 + vec3<f32>(0.4), smoothstep(-sr, sr, hit.y - sun_c.y));
        let horizon = exp(-abs(hit.y + h.y) / (0.08 * m));
        col = u.color_b.rgb * lines * 0.9 + sun_col * sun * 0.8 + u.color_b.rgb * horizon * 0.35;
    } else {
        if sides.x < sides.y {
            n = vec3<f32>(-sign(r.d.x), 0.0, 0.0);
            let fp = (r.tw + s) * r.cone / max(abs(r.d.x), 0.05);
            lines = max(grid_line(hit.z - slide, g, lw, fp), grid_line(hit.y + h.y, g, lw, fp));
        } else {
            n = vec3<f32>(0.0, -sign(r.d.y), 0.0);
            let fp = (r.tw + s) * r.cone / max(abs(r.d.y), 0.05);
            lines = max(grid_line(hit.z - slide, g, lw, fp), grid_line(hit.x, g, lw, fp));
        }
        let below = select(0.6, 1.0, n.y > 0.5);
        col = u.color_a.rgb * lines * below + u.color_a.rgb * 0.015;
    }
    // Depth fog towards the far wall's colour.
    let fog = exp(-(-hit.z) / (0.55 * len));
    col = col * mix(0.25, 1.0, fog) + u.color_b.rgb * 0.04 * (1.0 - fog);
    return mix(col, frame_color(), frame);
}

// ---------------------------------------------------------------------------------------------
// 4. Breaking wall: a brick wall where a breach opens, the bricks pulling out towards the
// viewer and falling, space showing through the hole; then the wall comes back.

const LOOP: f32 = 16.0;

struct Wall {
    // Brick width, height and thickness, and the mortar gap (m).
    size: vec4<f32>,
    // The time within the loop.
    t: f32,
};

fn brick_wall() -> Wall {
    let bw = clamp(u.wall.x / 8.0, 0.18, 0.6);
    return Wall(vec4<f32>(bw, 0.46 * bw, 0.4 * bw, 0.035 * bw), fract(u.eye.w / LOOP) * LOOP);
}

// The brick of cell (i, j); rows count up from the surface's bottom edge, odd rows are offset
// by half a brick.
fn brick_centre(w: Wall, i: i32, j: i32) -> vec2<f32> {
    let off = select(0.0, 0.5 * w.size.x, (j & 1) == 1);
    return vec2<f32>((f32(i) + 0.5) * w.size.x - off - 0.5 * u.wall.x, (f32(j) + 0.5) * w.size.y - 0.5 * u.wall.y);
}

fn brick_cell(w: Wall, p: vec2<f32>) -> vec2<i32> {
    let j = i32(floor((p.y + 0.5 * u.wall.y) / w.size.y));
    let off = select(0.0, 0.5 * w.size.x, (j & 1) == 1);
    return vec2<i32>(i32(floor((p.x + 0.5 * u.wall.x + off) / w.size.x)), j);
}

// True once the brick of `cell` has left the wall (decided on the CPU, `trompe::bricks`).
fn has_left(cell: vec2<i32>) -> bool {
    let q = cell - u.cells.xy;
    if q.x < 0 || q.y < 0 || q.x >= u.cells.z || q.y >= u.cells.w {
        return false;
    }
    let k = u32(q.y * u.cells.z + q.x);
    return ((u.left[k / 128u][(k / 32u) % 4u] >> (k % 32u)) & 1u) == 1u;
}

// 1 fading to 0 while the brick of `cell` comes back into the wall at the end of the loop.
fn coming_back(w: Wall, cell: vec2<i32>) -> f32 {
    let at = brick_centre(w, cell.x, cell.y);
    let breach = vec2<f32>(0.12 * u.wall.x, 0.06 * u.wall.y);
    let reach = min(mix(0.28, 0.85, u.look.x) * min(u.wall.x, u.wall.y), 4.0 * w.size.x);
    let dist = length(at - breach);
    let back = LOOP - 2.6 + 1.6 * (1.0 - dist / reach);
    return select(0.0, 1.0 - smoothstep(0.0, 0.5, w.t - back), dist <= reach && w.t >= back);
}

// Colour of a brick face at point q (local, -1..1 across the face), facing n.
fn brick_face(cell: vec2<i32>, q: vec2<f32>, n: vec3<f32>, front: bool, fp: f32) -> vec3<f32> {
    let tone = hash1(cell, 9u);
    let base = mix(vec3<f32>(0.52, 0.22, 0.15), u.color_a.rgb * 0.6, 0.35) * (0.75 + 0.4 * tone);
    let grit = 0.85 + 0.3 * noise(q * 6.0 + vec2<f32>(f32(cell.x) * 7.0, f32(cell.y) * 3.0));
    let edge = 1.0 - smoothstep(0.86 - fp, 0.98, max(abs(q.x), abs(q.y)));
    let lit = 0.28 + 0.72 * max(dot(n, light_dir(0.9)), 0.0);
    return base * grit * lit * select(0.6, 0.85 + 0.15 * edge, front);
}

fn bricks_scene(r: Ray) -> vec3<f32> {
    let w = brick_wall();
    let bs = w.size;
    let fpw = r.tw * r.cone / max(abs(r.d.z), 0.1);
    // 1. What is at the wall point itself: a brick face, mortar, or the hole a brick left.
    let cell = brick_cell(w, r.p.xy);
    let local = r.p.xy - brick_centre(w, cell.x, cell.y);
    let inner = 0.5 * bs.xy - vec2<f32>(0.5 * bs.w);
    var t_wall = r.tw;
    var col: vec3<f32>;
    if !has_left(cell) {
        let mortar = max(abs(local.x) - inner.x, abs(local.y) - inner.y);
        let q = local / inner;
        let face = brick_face(cell, q, vec3<f32>(0.0, 0.0, 1.0), true, fpw / bs.y);
        col = mix(face, vec3<f32>(0.06), smoothstep(-fpw, fpw, mortar));
        let glow = coming_back(w, cell);
        col = col + u.color_b.rgb * glow * (1.0 - smoothstep(0.0, 4.0 * fpw, abs(mortar))) * 1.5;
    } else {
        // Into the hole: the neighbours' sides, or space behind the wall.
        let sides = exit_sides(local, r.d.xy, 0.5 * bs.xy);
        let s_side = min(sides.x, sides.y);
        let s_back = bs.z / max(-r.d.z, 1e-6);
        var through = true;
        if s_side < s_back {
            let hit = r.p + r.d * s_side;
            let n_out = select(vec2<f32>(0.0, sign(r.d.y)), vec2<f32>(sign(r.d.x), 0.0), sides.x < sides.y);
            let next = brick_cell(w, hit.xy + n_out * 1e-3);
            if !has_left(next) {
                through = false;
                t_wall = r.tw + s_side;
                let n = vec3<f32>(-n_out, 0.0);
                let q = vec2<f32>(0.0, 1.0 + 2.0 * hit.z / bs.z);
                col = brick_face(next, q, n, false, 0.0) * (0.5 + 0.5 * (1.0 + hit.z / bs.z));
            }
        }
        if through {
            t_wall = r.tw + s_back;
            col = space(r, r.p + r.d * s_back, r.tw + s_back, false);
        }
    }
    // 2. Bricks in flight, in front of all that: each one's bounding sphere is tested before the
    // brick itself.
    let he = vec3<f32>(inner, 0.5 * bs.z);
    let radius = length(he);
    var best = t_wall;
    var hit_col = vec3<f32>(-1.0);
    for (var k = 0u; k < u.mode.z; k = k + 1u) {
        let a = u.objects[4u * k];
        let oc = r.e - a.xyz;
        let bq = dot(oc, r.d);
        let disc = bq * bq - (dot(oc, oc) - radius * radius);
        if disc < 0.0 || -bq - sqrt(disc) >= best {
            continue;
        }
        let c0 = u.objects[4u * k + 1u];
        let rot = mat3x3<f32>(c0.xyz, u.objects[4u * k + 2u].xyz, u.objects[4u * k + 3u].xyz);
        let o = oc * rot;
        let d0 = r.d * rot;
        let d = select(d0, vec3<f32>(1e-9), abs(d0) < vec3<f32>(1e-9));
        let t1 = (-he - o) / d;
        let t2 = (he - o) / d;
        let tn = min(t1, t2);
        let tf = max(t1, t2);
        let t_in = max(tn.x, max(tn.y, tn.z));
        let t_out = min(tf.x, min(tf.y, tf.z));
        if t_in < t_out && t_in > 0.0 && t_in < best {
            best = t_in;
            let lp = o + d0 * t_in;
            var ln: vec3<f32>;
            var q: vec2<f32>;
            if t_in == tn.z {
                ln = vec3<f32>(0.0, 0.0, -sign(d0.z));
                q = lp.xy / he.xy;
            } else if t_in == tn.x {
                ln = vec3<f32>(-sign(d0.x), 0.0, 0.0);
                q = lp.zy / he.zy;
            } else {
                ln = vec3<f32>(0.0, -sign(d0.y), 0.0);
                q = lp.xz / he.xz;
            }
            let n = rot * ln;
            let fp = t_in * r.cone / max(abs(dot(n, r.d)), 0.2) / bs.y;
            hit_col = brick_face(vec2<i32>(i32(a.w), i32(c0.w)), q, n, ln.z > 0.5, fp);
        }
    }
    if hit_col.x >= 0.0 {
        return hit_col;
    }
    return col;
}

// ---------------------------------------------------------------------------------------------

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let p = vec3<f32>((in.uv.x - 0.5) * u.wall.x, (0.5 - in.uv.y) * u.wall.y, 0.0);
    let e = vec3<f32>(u.eye.xy, max(u.eye.z, 0.05));
    let tw = length(p - e);
    let d = (p - e) / tw;
    let pix = max(u.wall.x / u.wall.z, u.wall.y / u.wall.w);
    let r = Ray(e, d, p, tw, pix * abs(d.z) / tw);
    var col: vec3<f32>;
    switch PRESET {
        case 0u: { col = window_scene(r); }
        case 1u: { col = tunnel_scene(r); }
        case 2u: { col = cubes_scene(r); }
        case 3u: { col = room_scene(r); }
        default: { col = bricks_scene(r); }
    }
    return vec4<f32>(punch(max(col, vec3<f32>(0.0)), u.look.y), 1.0);
}
