// Uses an undeclared variable on line 4.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    float d = length(uv - 0.5) - radius;
    fragColor = vec4(vec3(d), 1.0);
}
