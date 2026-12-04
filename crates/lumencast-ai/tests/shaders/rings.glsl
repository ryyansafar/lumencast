// Expanding neon rings on black.
const float TAU = 6.28318530718;

float ring(float d, float r, float w) {
    return smoothstep(w, 0.0, abs(d - r));
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 p = (2.0 * fragCoord - iResolution.xy) / iResolution.y;
    float d = length(p);
    vec3 col = vec3(0.0);
    for (int i = 0; i < 6; i++) {
        float fi = float(i);
        float r = fract(iTime * 0.15 + fi / 6.0) * 1.6;
        vec3 tint = 0.5 + 0.5 * cos(TAU * (fi / 6.0 + vec3(0.0, 0.33, 0.67)));
        col += tint * ring(d, r, 0.02) * (1.0 - r / 1.6);
    }
    fragColor = vec4(col, 1.0);
}
