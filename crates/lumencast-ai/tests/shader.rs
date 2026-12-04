use lumencast_ai::shader::{
    compile_main_image, glsl_to_wgsl, sanitize_user_glsl, strip_code_fences, wrap_glsl, ShaderError, ENTRY_POINT,
};

const GRADIENT: &str = include_str!("shaders/gradient.glsl");
const RINGS: &str = include_str!("shaders/rings.glsl");
const PLASMA: &str = include_str!("shaders/plasma.glsl");
const BROKEN: &str = include_str!("shaders/broken.glsl");

fn assert_valid_wgsl(wgsl: &str) {
    assert!(wgsl.contains("@fragment"), "{wgsl}");
    assert!(wgsl.contains(&format!("fn {ENTRY_POINT}(")), "{wgsl}");
    assert!(wgsl.contains("@group(0) @binding(0)"), "{wgsl}");
    assert!(wgsl.contains("var<uniform>"), "{wgsl}");
    assert!(!wgsl.contains("@vertex"), "{wgsl}");
}

#[test]
fn known_good_shaders_compile_via_wrap() {
    for (name, src) in [("gradient", GRADIENT), ("rings", RINGS), ("plasma", PLASMA)] {
        let full = wrap_glsl(src);
        assert!(full.starts_with("#version 450\n"));
        assert!(full.contains("void main()"));
        let wgsl = glsl_to_wgsl(&full).unwrap_or_else(|e| panic!("{name} failed:\n{e}"));
        assert_valid_wgsl(&wgsl);
    }
}

#[test]
fn known_good_shaders_compile_via_main_image() {
    for src in [GRADIENT, RINGS, PLASMA] {
        let out = compile_main_image(src).unwrap_or_else(|e| panic!("{e}"));
        assert_valid_wgsl(&out.wgsl);
        assert_eq!(out.glsl_full, wrap_glsl(&out.glsl_user));
    }
}

#[test]
fn common_llm_idioms_compile() {
    // #define, mutable globals, const vecs, mat2 helpers, float loops, int %,
    // ternaries, fwidth, int literals in vec ctors, raymarch with break.
    for src in [include_str!("shaders/idioms.glsl"), include_str!("shaders/raymarch.glsl")] {
        let out = compile_main_image(src).unwrap_or_else(|e| panic!("{e}"));
        assert_valid_wgsl(&out.wgsl);
    }
}

#[test]
fn broken_shader_reports_user_line_numbers() {
    let err = compile_main_image(BROKEN).expect_err("must fail");
    let msg = err.to_string();
    assert!(matches!(err, ShaderError::Parse(_)), "{msg}");
    assert!(msg.contains("radius"), "{msg}");
    // Line 4 of the user's code, not of the wrapped shader.
    assert!(msg.contains("mainImage.glsl:4:"), "{msg}");
    assert!(msg.contains("float d = length(uv - 0.5) - radius;"), "{msg}");
}

#[test]
fn broken_full_shader_reports_full_line_numbers() {
    let full = wrap_glsl(BROKEN);
    let msg = glsl_to_wgsl(&full).expect_err("must fail").to_string();
    assert!(msg.contains("radius"), "{msg}");
    assert!(msg.contains("shader.frag:7:"), "{msg}");
}

#[test]
fn type_errors_are_readable() {
    let src = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n    vec3 c = fragCoord;\n    fragColor = vec4(c, 1.0);\n}\n";
    let msg = compile_main_image(src).expect_err("must fail").to_string();
    assert!(msg.contains("mainImage.glsl:"), "{msg}");
    assert!(msg.contains("vec3 c = fragCoord;"), "{msg}");
    assert!(msg.contains("doesn't match"), "{msg}");
}

#[test]
fn wrong_signature_points_at_wrapper() {
    let src = "void mainImage(out vec4 fragColor) {\n    fragColor = vec4(1.0);\n}\n";
    let msg = compile_main_image(src).expect_err("must fail").to_string();
    assert!(msg.contains("host wrapper"), "{msg}");
}

#[test]
fn fence_stripping() {
    let reply = "Here you go:\n\n```glsl\nvoid mainImage(out vec4 c, in vec2 p) { c = vec4(0.0); }\n```\n\nEnjoy!";
    assert_eq!(strip_code_fences(reply), "void mainImage(out vec4 c, in vec2 p) { c = vec4(0.0); }");
    assert_eq!(strip_code_fences("  plain code \n"), "plain code");
    // Unterminated fence (truncated reply) runs to the end.
    assert_eq!(strip_code_fences("```\nfloat x;\nfloat y;"), "float x;\nfloat y;");
    // Prefer the block containing mainImage over a longer unrelated one.
    let two =
        "```\n// a long explanation block that is not code at all, really long\n```\n```c\nvoid mainImage(){}\n```";
    assert_eq!(strip_code_fences(two), "void mainImage(){}");
    // Fenced code still compiles.
    let fenced = format!("Sure!\n```glsl\n{RINGS}```\n");
    compile_main_image(&fenced).expect("fenced shader compiles");
}

#[test]
fn strips_version_precision_and_uniform_redeclarations() {
    let src = format!(
        "#version 300 es\nprecision highp float;\nuniform vec3 iResolution;\nuniform float iTime;\n\
         layout(std140) uniform ShaderToy {{\n  float iTime;\n  vec4 iMouse;\n}};\nout vec4 outColor;\n{GRADIENT}"
    );
    let clean = sanitize_user_glsl(&src).expect("sanitizes");
    assert!(!clean.contains("#version"));
    assert!(!clean.contains("precision"));
    assert!(!clean.contains("uniform"));
    assert!(!clean.contains("out vec4 outColor;"));
    assert!(clean.contains("out vec4 fragColor"), "signature kept");
    // Removed lines are blanked, so line numbers are preserved.
    assert_eq!(clean.lines().count(), src.lines().count());
    compile_main_image(&src).expect("compiles after sanitizing");
}

#[test]
fn rejects_own_main_and_missing_main_image() {
    let with_main = format!("{GRADIENT}\nvoid main() {{ mainImage(gl_FragColor, gl_FragCoord.xy); }}\n");
    let err = sanitize_user_glsl(&with_main).expect_err("own main is rejected");
    assert!(err.to_string().contains("void main()"), "{err}");
    let spaced = "void mainImage(out vec4 c, in vec2 p) { c = vec4(1.0); }\nvoid\n  main ( void ) {}";
    assert!(sanitize_user_glsl(spaced).is_err());
    // `main` inside a comment is fine.
    let commented = format!("// void main() is provided by the host\n{GRADIENT}");
    sanitize_user_glsl(&commented).expect("comment ignored");

    let err = sanitize_user_glsl("float f(float x) { return x; }").expect_err("no mainImage");
    assert!(err.to_string().contains("mainImage"), "{err}");
    assert!(sanitize_user_glsl("```glsl\n```").is_err());
}

#[test]
fn rejects_textures_and_foreign_uniforms() {
    let tex = "void mainImage(out vec4 c, in vec2 p) { c = texture(iChannel0, p); }";
    assert!(sanitize_user_glsl(tex).unwrap_err().to_string().contains("iChannel"));
    let foreign = format!("uniform float uSpeed;\n{GRADIENT}");
    assert!(sanitize_user_glsl(&foreign).unwrap_err().to_string().contains("const"));
}
