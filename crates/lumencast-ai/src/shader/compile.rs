//! GLSL -> naga IR -> validation -> WGSL, with readable diagnostics.

use std::ops::Range;

use naga::front::glsl::{Frontend, Options, ParseErrors};
use naga::valid::{Capabilities, ModuleInfo, ValidationError, ValidationFlags, Validator};
use naga::{Module, ShaderStage, Span, WithSpan};

use super::source::{sanitize_user_glsl, wrap_with_region};
use super::{ShaderError, ENTRY_POINT, UNIFORM_SIZE};

/// A shader that went through the whole pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledShader {
    /// Sanitized `mainImage` source.
    pub glsl_user: String,
    /// Complete `#version 450` fragment shader.
    pub glsl_full: String,
    pub wgsl: String,
}

/// User code inside the full shader, for remapping error spans.
struct UserRegion<'a> {
    src: &'a str,
    range: Range<usize>,
}

const USER_PATH: &str = "mainImage.glsl";
const FULL_PATH: &str = "shader.frag";
const WRAPPER_NOTE: &str = "note: this error is in the host wrapper (prelude/main), which \
usually means mainImage is missing, misnamed or has the wrong signature: it must be \
`void mainImage(out vec4 fragColor, in vec2 fragCoord)`.\n";

/// Compile a complete GLSL 450 fragment shader to WGSL.
/// Errors carry line numbers relative to `src`.
pub fn glsl_to_wgsl(src: &str) -> Result<String, ShaderError> {
    compile(src, None)
}

/// Sanitize, wrap and compile LLM/user `mainImage` code. Error line numbers
/// refer to the sanitized `mainImage` code, not the wrapped shader.
pub fn compile_main_image(raw: &str) -> Result<CompiledShader, ShaderError> {
    let glsl_user = sanitize_user_glsl(raw)?;
    let (glsl_full, range) = wrap_with_region(&glsl_user);
    let region = UserRegion { src: &glsl_user, range };
    let wgsl = compile(&glsl_full, Some(&region))?;
    Ok(CompiledShader { glsl_user, glsl_full, wgsl })
}

fn compile(full: &str, user: Option<&UserRegion>) -> Result<String, ShaderError> {
    let module = Frontend::default()
        .parse(&Options::from(ShaderStage::Fragment), full)
        .map_err(|e| ShaderError::Parse(render_parse(e, full, user)))?;
    let info = validator().validate(&module).map_err(|e| ShaderError::Validation(render_validation(e, full, user)))?;
    check_contract(&module)?;
    let wgsl = naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty())
        .map_err(|e| ShaderError::Backend(e.to_string()))?;
    recheck_wgsl(&wgsl)?;
    Ok(wgsl)
}

/// Strict, portable validation: no optional GPU capabilities.
fn validator() -> Validator {
    Validator::new(ValidationFlags::all(), Capabilities::empty())
}

/// Parse and validate naga's own WGSL output again, exactly as wgpu will
/// in the host app, so a translation bug fails here and not at runtime.
fn recheck_wgsl(wgsl: &str) -> Result<ModuleInfo, ShaderError> {
    let module = naga::front::wgsl::parse_str(wgsl)
        .map_err(|e| ShaderError::Backend(format!("generated WGSL does not parse:\n{}", e.emit_to_string(wgsl))))?;
    validator()
        .validate(&module)
        .map_err(|e| ShaderError::Backend(format!("generated WGSL does not validate:\n{}", e.emit_to_string(wgsl))))
}

/// The module must expose a fragment entry point `main` and a 32-byte
/// uniform block at group 0 binding 0.
pub(crate) fn check_contract(module: &Module) -> Result<(), ShaderError> {
    let entry_ok = module.entry_points.iter().any(|ep| ep.name == ENTRY_POINT && ep.stage == ShaderStage::Fragment);
    if !entry_ok {
        return Err(ShaderError::Backend(format!("no fragment entry point named `{ENTRY_POINT}`")));
    }
    for (_, var) in module.global_variables.iter() {
        let Some(binding) = &var.binding else {
            continue;
        };
        let size = module.types[var.ty].inner.size(module.to_ctx());
        let is_contract = binding.group == 0
            && binding.binding == 0
            && var.space == naga::AddressSpace::Uniform
            && size == UNIFORM_SIZE as u32;
        if !is_contract {
            return Err(ShaderError::Source(format!(
                "unexpected resource binding (group {}, binding {}); only the built-in uniforms \
                 are available",
                binding.group, binding.binding
            )));
        }
    }
    Ok(())
}

/// Map a full-source span into the user region, if it lies inside it.
fn to_user(span: Span, region: &UserRegion) -> Option<Span> {
    let r = span.to_range()?;
    (r.start >= region.range.start && r.end <= region.range.end)
        .then(|| Span::new((r.start - region.range.start) as u32, (r.end - region.range.start) as u32))
}

fn render_parse(errors: ParseErrors, full: &str, user: Option<&UserRegion>) -> String {
    if let Some(region) = user {
        let mapped: Option<Vec<_>> = errors
            .errors
            .iter()
            .map(|e| {
                if e.meta.is_defined() {
                    to_user(e.meta, region).map(|meta| naga::front::glsl::Error { kind: e.kind.clone(), meta })
                } else {
                    Some(e.clone())
                }
            })
            .collect();
        if let Some(errors) = mapped {
            return ParseErrors { errors }.emit_to_string_with_path(region.src, USER_PATH);
        }
        return format!("{}{WRAPPER_NOTE}", errors.emit_to_string_with_path(full, FULL_PATH));
    }
    errors.emit_to_string_with_path(full, FULL_PATH)
}

fn render_validation(err: WithSpan<ValidationError>, full: &str, user: Option<&UserRegion>) -> String {
    if let Some(region) = user {
        let spans: Vec<(Span, String)> = err.spans().cloned().collect();
        let mapped: Option<Vec<_>> =
            spans.iter().map(|(s, label)| to_user(*s, region).map(|s| (s, label.clone()))).collect();
        if let Some(mapped) = mapped {
            let rebuilt = mapped.into_iter().fold(WithSpan::new(err.into_inner()), |acc, (s, l)| acc.with_span(s, l));
            return rebuilt.emit_to_string_with_path(region.src, USER_PATH);
        }
        return format!("{}{WRAPPER_NOTE}", err.emit_to_string_with_path(full, FULL_PATH));
    }
    err.emit_to_string_with_path(full, FULL_PATH)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRADIENT: &str = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n    \
        vec2 uv = fragCoord / iResolution;\n    fragColor = vec4(uv, 0.5 + 0.5 * sin(iTime), 1.0);\n}\n";

    #[test]
    fn uniform_block_matches_documented_layout() {
        let (full, _) = wrap_with_region(GRADIENT);
        let module = Frontend::default().parse(&Options::from(ShaderStage::Fragment), &full).expect("parses");
        let (_, var) = module
            .global_variables
            .iter()
            .find(|(_, v)| v.space == naga::AddressSpace::Uniform)
            .expect("uniform block");
        let binding = var.binding.as_ref().unwrap();
        assert_eq!((binding.group, binding.binding), (0, 0));
        let naga::TypeInner::Struct { members, span } = &module.types[var.ty].inner else {
            panic!("uniform is not a struct");
        };
        assert_eq!(*span as usize, UNIFORM_SIZE);
        let layout: Vec<(&str, u32)> = members.iter().map(|m| (m.name.as_deref().unwrap(), m.offset)).collect();
        assert_eq!(layout, [("iTime", 0), ("iFrame", 4), ("iResolution", 8), ("iMouse", 16)]);
        assert_eq!(module.entry_points.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), [ENTRY_POINT]);
    }

    #[test]
    fn wgsl_names_fragment_entry_main() {
        let out = compile_main_image(GRADIENT).expect("compiles");
        assert!(out.wgsl.contains("@fragment"));
        assert!(out.wgsl.contains("fn main("), "{}", out.wgsl);
        assert!(out.wgsl.contains("@group(0) @binding(0)"), "{}", out.wgsl);
    }
}
