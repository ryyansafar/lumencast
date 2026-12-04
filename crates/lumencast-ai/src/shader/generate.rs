//! LLM-driven shader generation with a compile-and-repair loop.

use crate::provider::{ChatMessage, ChatProvider, ChatRequest};

use super::compile::compile_main_image;
use super::{ShaderError, ENTRY_POINT};

/// Attempts used when `max_attempts` is 0.
pub const DEFAULT_MAX_ATTEMPTS: u32 = 3;

/// System prompt describing the contract and projection-mapping guidance.
pub const SYSTEM_PROMPT: &str = "\
You write GLSL fragment shaders for a live projection-mapping app. The output is \
projected onto real surfaces with a projector.

CONTRACT (must follow exactly):
- Write ONLY this function plus any helper functions/consts it needs:
  void mainImage(out vec4 fragColor, in vec2 fragCoord)
- fragCoord is in pixels, origin bottom-left, like Shadertoy.
- Available uniforms (already declared, do NOT redeclare them):
  float iTime;        // seconds
  float iFrame;       // frame counter as a float
  vec2  iResolution;  // viewport size in pixels (vec2, not vec3)
  vec4  iMouse;       // xy = current pointer px, zw = click px
- Do NOT write #version, precision, uniform, in/out globals or void main().
- No textures, no iChannel0..3, no iDate, no iTimeDelta.
- GLSL 4.50 syntax. Write float literals with a decimal point (1.0 not 1).
- Alpha is ignored; output colour in fragColor.rgb.

PROJECTION GUIDANCE:
- Black means no light. Use a black background and let shapes emit light.
- High contrast and saturated colour read best on physical surfaces.
- Avoid full-white or very bright full-frame images; keep average brightness moderate.
- Motion must be smooth and seamless; prefer periodic functions of iTime that loop.
- No flicker or strobing faster than about 3 Hz.
- Keep it cheap: no loops over 64 iterations, no raymarching with more than 64 steps.

Reply with a single ```glsl code block and nothing else.";

/// The outcome of [`generate_shader`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedShader {
    /// Sanitized `mainImage` source as written by the model.
    pub glsl_user: String,
    /// Complete `#version 450` fragment shader.
    pub glsl_full: String,
    /// WGSL ready for `wgpu::Device::create_shader_module`.
    pub wgsl: String,
    /// Model calls used (1 = first try compiled).
    pub attempts: u32,
    /// Fragment entry point in `wgsl`; always [`ENTRY_POINT`] (`"main"`).
    pub entry_point: &'static str,
}

/// Build the follow-up message after a failed compile.
pub fn repair_message(error: &str) -> String {
    format!(
        "That shader failed to compile. Compiler output (line numbers refer to your code \
         block):\n\n{error}\n\nFix the problem and reply with the complete corrected \
         mainImage code in a single ```glsl block. Keep following the contract."
    )
}

/// Ask `chat` for a shader matching `prompt`, compile it, and feed compiler
/// errors back to the model up to `max_attempts` times (0 = default 3).
///
/// An empty `model` uses the provider's configured chat model. Provider
/// errors (auth, rate limit, ...) abort immediately as [`ShaderError::Ai`].
pub async fn generate_shader(
    chat: &dyn ChatProvider,
    model: &str,
    prompt: &str,
    max_attempts: u32,
) -> Result<GeneratedShader, ShaderError> {
    let max_attempts = if max_attempts == 0 { DEFAULT_MAX_ATTEMPTS } else { max_attempts };
    let mut req = ChatRequest {
        model: model.to_string(),
        system: Some(SYSTEM_PROMPT.to_string()),
        messages: vec![ChatMessage::user(format!("Create a shader for: {}", prompt.trim()))],
        temperature: Some(0.7),
        max_tokens: Some(4096),
    };
    let mut last_error = String::new();
    let mut last_source = String::new();
    for attempt in 1..=max_attempts {
        let reply = chat.chat(req.clone()).await?;
        tracing::debug!(provider = chat.id(), attempt, "shader reply received");
        match compile_main_image(&reply.text) {
            Ok(compiled) => {
                return Ok(GeneratedShader {
                    glsl_user: compiled.glsl_user,
                    glsl_full: compiled.glsl_full,
                    wgsl: compiled.wgsl,
                    attempts: attempt,
                    entry_point: ENTRY_POINT,
                })
            }
            Err(err) => {
                last_error = err.to_string();
                last_source = reply.text.clone();
                tracing::debug!(provider = chat.id(), attempt, "shader failed to compile");
                req.messages.push(ChatMessage::assistant(reply.text));
                req.messages.push(ChatMessage::user(repair_message(&last_error)));
            }
        }
    }
    Err(ShaderError::Exhausted { attempts: max_attempts, last_error, last_source })
}
