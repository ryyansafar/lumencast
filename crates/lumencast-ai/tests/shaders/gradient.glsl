// Static-ish gradient with a slow hue drift.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec3 col = 0.5 + 0.5 * cos(iTime * 0.2 + uv.xyx + vec3(0.0, 2.0, 4.0));
    fragColor = vec4(col * uv.y, 1.0);
}
