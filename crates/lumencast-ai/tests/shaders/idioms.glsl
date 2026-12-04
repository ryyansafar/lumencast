#define PI 3.14159265
float g = 0.0;
const vec3 C = vec3(1.0, 0.5, 0.25);
mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    uv *= rot(iTime * 0.1);
    float a = atan(uv.y, uv.x);
    float r = length(uv);
    vec3 col = vec3(0.0);
    for (float i = 0.0; i < 8.0; i += 1.0) {
        col += C * smoothstep(0.01, 0.0, abs(r - 0.1 * i - 0.05 * sin(iTime + i)));
    }
    col *= 0.5 + 0.5 * cos(a * 3.0 + vec3(0, 2, 4));
    col += hash(fragCoord) * 0.02;
    int f = int(iFrame) % 2;
    col *= f == 0 ? 1.0 : 0.98;
    col = mix(col, vec3(0.0), step(0.9, r));
    col += fwidth(r) * 0.0;
    col = pow(col, vec3(0.4545));
    col = clamp(col, 0.0, 1.0);
    g = mod(iTime, 2.0 * PI);
    fragColor = vec4(col * (0.9 + 0.1 * sin(g)), 1.0);
}
