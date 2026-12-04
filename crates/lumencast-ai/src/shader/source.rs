//! Cleaning up LLM output and wrapping a `mainImage` into a full shader.

use std::ops::Range;

use super::ShaderError;

/// Everything before the user's code. Kept on few lines; user line N is
/// line `N + PRELUDE_LINES` of the full shader.
pub const PRELUDE: &str = "#version 450\n\
layout(set = 0, binding = 0, std140) uniform U { float iTime; float iFrame; vec2 iResolution; vec4 iMouse; };\n\
layout(location = 0) out vec4 outColor;\n";

/// Lines occupied by [`PRELUDE`].
pub const PRELUDE_LINES: usize = 3;

/// Everything after the user's code.
pub const EPILOGUE: &str = "\nvoid main() {\n    vec4 c = vec4(0.0);\n    \
mainImage(c, vec2(gl_FragCoord.x, iResolution.y - gl_FragCoord.y));\n    \
outColor = vec4(c.rgb, 1.0);\n}\n";

/// Uniform names the contract provides.
pub const UNIFORM_NAMES: [&str; 4] = ["iTime", "iFrame", "iResolution", "iMouse"];

/// Wrap a `mainImage` function into a complete `#version 450` fragment
/// shader (see the [module docs](super) for the exact layout).
pub fn wrap_glsl(user_src: &str) -> String {
    wrap_with_region(user_src).0
}

/// Like [`wrap_glsl`] but also returns the byte range of the user code.
pub(crate) fn wrap_with_region(user_src: &str) -> (String, Range<usize>) {
    let start = PRELUDE.len();
    let full = format!("{PRELUDE}{user_src}{EPILOGUE}");
    (full, start..start + user_src.len())
}

/// Extract code from a markdown reply. Returns the first fenced block that
/// mentions `mainImage` (else the longest block), or the whole text if it
/// has no fences. An unterminated fence runs to the end of the text.
pub fn strip_code_fences(text: &str) -> String {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in text.lines() {
        let is_fence = line.trim_start().starts_with("```");
        match (&mut current, is_fence) {
            (None, true) => current = Some(Vec::new()),
            (Some(_), true) => blocks.extend(current.take()),
            (Some(block), false) => block.push(line),
            (None, false) => {}
        }
    }
    blocks.extend(current);
    if blocks.is_empty() {
        return text.trim().to_string();
    }
    let chosen = blocks
        .iter()
        .find(|b| b.iter().any(|l| l.contains("mainImage")))
        .or_else(|| blocks.iter().max_by_key(|b| b.iter().map(|l| l.len()).sum::<usize>()))
        .expect("non-empty");
    chosen.join("\n")
}

/// Turn raw LLM output into a clean `mainImage` source:
/// strips fences, `#version`, `precision`, global `out` declarations and
/// re-declarations of the contract uniforms (dropped lines become blank
/// lines so line numbers in errors still match the model's code block).
///
/// Errors if the code declares its own `main`, has no `mainImage`,
/// declares other uniforms or samples `iChannel` textures.
pub fn sanitize_user_glsl(raw: &str) -> Result<String, ShaderError> {
    let code = strip_code_fences(raw);
    let mut out: Vec<String> = Vec::new();
    let mut in_uniform_block = false;
    for line in code.lines() {
        let t = line.trim();
        if in_uniform_block {
            in_uniform_block = !(t.starts_with('}') || t.contains("};"));
            out.push(String::new());
            continue;
        }
        let drop = t.starts_with("#version")
            || t.starts_with("precision ")
            || is_global_out(t)
            || match uniform_decl(t) {
                Some(UniformDecl::Block { closed }) => {
                    in_uniform_block = !closed;
                    true
                }
                Some(UniformDecl::Single) if UNIFORM_NAMES.iter().any(|n| has_ident(t, n)) => true,
                Some(UniformDecl::Single) => {
                    return Err(ShaderError::Source(format!(
                        "`{t}` declares a uniform that does not exist. Only iTime, iFrame, \
                         iResolution (vec2) and iMouse are provided; use a `const` instead."
                    )))
                }
                None => false,
            };
        out.push(if drop { String::new() } else { line.to_string() });
    }
    let cleaned = out.join("\n");
    let scan = strip_comments(&cleaned);
    if scan.trim().is_empty() {
        return Err(ShaderError::Source("the reply contained no shader code".into()));
    }
    if declares_function(&scan, "main") {
        return Err(ShaderError::Source(
            "the code declares its own `void main()`. Write only `void mainImage(out vec4 \
             fragColor, in vec2 fragCoord)` (plus helper functions); the host provides main()."
                .into(),
        ));
    }
    if !declares_function(&scan, "mainImage") {
        return Err(ShaderError::Source(
            "no `void mainImage(out vec4 fragColor, in vec2 fragCoord)` function found".into(),
        ));
    }
    if has_ident_prefix(&scan, "iChannel") {
        return Err(ShaderError::Source(
            "the code samples iChannel textures, which are not available. Generate everything \
             procedurally."
                .into(),
        ));
    }
    Ok(cleaned)
}

enum UniformDecl {
    Single,
    Block { closed: bool },
}

fn uniform_decl(t: &str) -> Option<UniformDecl> {
    let after_layout = match t.strip_prefix("layout") {
        Some(rest) => rest.trim_start().strip_prefix('(')?.split_once(')')?.1.trim_start(),
        None => t,
    };
    if !after_layout.starts_with("uniform ") && after_layout != "uniform" {
        return None;
    }
    if t.contains('{') {
        Some(UniformDecl::Block { closed: t.contains('}') })
    } else if t.ends_with(';') {
        Some(UniformDecl::Single)
    } else {
        // `uniform U` with the brace on the next line.
        Some(UniformDecl::Block { closed: false })
    }
}

fn is_global_out(t: &str) -> bool {
    let rest = t.strip_prefix("layout").and_then(|r| r.split_once(')')).map_or(t, |(_, r)| r.trim_start());
    rest.starts_with("out ") && rest.ends_with(';') && !rest.contains('(')
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn ident_positions<'a>(src: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    src.match_indices(name).filter_map(move |(i, _)| {
        let before_ok = src[..i].chars().next_back().is_none_or(|c| !is_ident_char(c));
        let after_ok = src[i + name.len()..].chars().next().is_none_or(|c| !is_ident_char(c));
        (before_ok && after_ok).then_some(i)
    })
}

fn has_ident(src: &str, name: &str) -> bool {
    ident_positions(src, name).next().is_some()
}

fn has_ident_prefix(src: &str, prefix: &str) -> bool {
    src.match_indices(prefix).any(|(i, _)| src[..i].chars().next_back().is_none_or(|c| !is_ident_char(c)))
}

/// `void <name> (` with only whitespace in between.
fn declares_function(src: &str, name: &str) -> bool {
    ident_positions(src, name).any(|i| {
        let after = src[i + name.len()..].trim_start();
        let before = src[..i].trim_end();
        after.starts_with('(')
            && before.ends_with("void")
            && before[..before.len() - 4].chars().next_back().is_none_or(|c| !is_ident_char(c))
    })
}

/// Replace comments with spaces (newlines kept) for scanning.
pub(crate) fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('/', Some('/')) => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                    }
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out
}
