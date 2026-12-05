
// Soft edges (appended to surface.wgsl and crossfade.wgsl, whose uniform `u` has `soft`, `scale`
// and `edges`): the share of light at output uv `uv` falls off with the distance to the nearest
// faded edge, in pixels of the image measured as `u.scale.xy`. u.soft: x = curve (0 none,
// 1 smooth, 2 long fade), y = width in pixels, z = number of edges, w = number of round corners.
// Near an outward corner (between the perpendiculars from its inner corner to its two edges) the
// distance is measured from the inner corner instead, so the fade comes out round, not creased.
// u.corners: x, y = inner corner, zw = direction along the incoming edge towards the corner;
// next entry xy = direction along the outgoing edge back towards it, z = rounding radius (up to
// the width; less where the shape is narrow).

fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let len2 = dot(ab, ab);
    var t = 0.0;
    if len2 > 0.0 { t = clamp(dot(p - a, ab) / len2, 0.0, 1.0); }
    return length(p - (a + ab * t));
}

fn soft_level(uv: vec2<f32>) -> f32 {
    let mode = u.soft.x;
    if mode < 0.5 { return 1.0; }
    let p = uv * u.scale.xy;
    let n = u32(u.soft.z);
    var d = 1e9;
    for (var i = 0u; i < n; i = i + 1u) {
        let e = u.edges[i];
        d = min(d, segment_distance(p, e.xy, e.zw));
    }
    let w = max(u.soft.y, 1e-3);
    let corners = u32(u.soft.w);
    for (var i = 0u; i < corners; i = i + 1u) {
        let a = u.corners[2u * i];
        let b = u.corners[2u * i + 1u];
        let q = p - a.xy;
        if dot(q, a.zw) > 0.0 && dot(q, b.xy) > 0.0 {
            d = min(d, b.z - length(q));
        }
    }
    let s = smoothstep(0.0, 1.0, d / w);
    if mode < 1.5 { return s; }
    return pow(s, 2.2);
}
