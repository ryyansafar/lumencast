//! Generative shaders: Shadertoy-style GLSL from an LLM, compiled to WGSL
//! with naga, with an automatic compile-error repair loop.
//!
//! # What the model writes
//!
//! Only `void mainImage(out vec4 fragColor, in vec2 fragCoord)` (plus
//! helpers). `fragCoord` is in pixels with a bottom-left origin. The
//! uniforms `iTime`, `iFrame`, `iResolution` (vec2) and `iMouse` are
//! provided; textures are not (v0.1).
//!
//! # Host-app contract (wgpu)
//!
//! [`GeneratedShader::wgsl`] contains exactly **one** entry point:
//! `@fragment fn main(...)`, i.e. entry point name **`"main"`**
//! ([`ENTRY_POINT`]). It has no vertex stage. The host must:
//!
//! 1. Create a shader module from the WGSL and a render pipeline whose
//!    `fragment.entry_point` is `Some("main")`, with one color target at
//!    `@location(0)` (any `vec4<f32>`-compatible format, e.g. the surface
//!    format). Alpha is always written as `1.0`; blending is not needed.
//! 2. Provide its **own vertex shader** (a separate module) drawing a
//!    fullscreen triangle, e.g. `draw(0..3, 0..1)` with
//!    ```wgsl
//!    @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
//!        let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
//!        return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
//!    }
//!    ```
//!    No vertex outputs besides `@builtin(position)` are read; the fragment
//!    stage only uses `@builtin(position)` (`gl_FragCoord`).
//! 3. Bind **group 0, binding 0** = a uniform buffer of exactly
//!    **32 bytes** ([`UNIFORM_SIZE`]), visible to the FRAGMENT stage,
//!    `min_binding_size = 32`, laid out (std140 == WGSL uniform layout):
//!
//!    | offset | size | GLSL    | WGSL          | meaning                           |
//!    |-------:|-----:|---------|---------------|-----------------------------------|
//!    | 0      | 4    | `float` | `f32`         | `iTime` seconds                   |
//!    | 4      | 4    | `float` | `f32`         | `iFrame` frame counter            |
//!    | 8      | 8    | `vec2`  | `vec2<f32>`   | `iResolution` target size in px   |
//!    | 16     | 16   | `vec4`  | `vec4<f32>`   | `iMouse` xy = pointer, zw = click |
//!
//!    [`ShaderUniforms::to_bytes`] produces this layout. `iResolution`
//!    must be the size of the render target, because the wrapper flips
//!    y with `fragCoord = vec2(gl_FragCoord.x, iResolution.y - gl_FragCoord.y)`
//!    (wgpu's framebuffer origin is top-left; Shadertoy's is bottom-left).
//!    Mouse coordinates should use the same bottom-left convention.
//!
//! There are no other bindings, no push constants and no optional GPU
//! features: the module validates with `naga::valid::Capabilities::empty()`.

pub mod compile;
pub mod generate;
pub mod source;

pub use compile::{compile_main_image, glsl_to_wgsl, CompiledShader};
pub use generate::{generate_shader, repair_message, GeneratedShader, DEFAULT_MAX_ATTEMPTS, SYSTEM_PROMPT};
pub use source::{sanitize_user_glsl, strip_code_fences, wrap_glsl};

use crate::AiError;

/// Name of the fragment entry point in the generated WGSL.
pub const ENTRY_POINT: &str = "main";

/// Size in bytes of the uniform buffer at group 0, binding 0.
pub const UNIFORM_SIZE: usize = 32;

/// CPU-side mirror of the uniform block. `#[repr(C)]` matches the GPU
/// layout exactly (offsets 0, 4, 8, 16; 32 bytes total).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShaderUniforms {
    pub i_time: f32,
    pub i_frame: f32,
    pub i_resolution: [f32; 2],
    pub i_mouse: [f32; 4],
}

impl ShaderUniforms {
    /// Bytes for `queue.write_buffer` (native endianness, as wgpu expects).
    pub fn to_bytes(&self) -> [u8; UNIFORM_SIZE] {
        let floats = [
            self.i_time,
            self.i_frame,
            self.i_resolution[0],
            self.i_resolution[1],
            self.i_mouse[0],
            self.i_mouse[1],
            self.i_mouse[2],
            self.i_mouse[3],
        ];
        let mut out = [0u8; UNIFORM_SIZE];
        for (i, f) in floats.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&f.to_ne_bytes());
        }
        out
    }
}

const _: () = assert!(std::mem::size_of::<ShaderUniforms>() == UNIFORM_SIZE);

/// Shader pipeline failures. `Display` is meant to be shown to users and
/// fed back to the LLM, so it includes line numbers and source snippets.
#[derive(Debug, thiserror::Error)]
pub enum ShaderError {
    /// The code breaks the `mainImage` contract (has `main`, no `mainImage`, ...).
    #[error("{0}")]
    Source(String),
    /// GLSL syntax/semantic error.
    #[error("GLSL error:\n{0}")]
    Parse(String),
    /// naga IR validation error (types, uniformity, ...).
    #[error("shader validation error:\n{0}")]
    Validation(String),
    /// WGSL generation or re-validation failed (likely a naga bug).
    #[error("WGSL generation failed:\n{0}")]
    Backend(String),
    #[error(transparent)]
    Ai(#[from] AiError),
    #[error("no valid shader after {attempts} attempts; last error:\n{last_error}")]
    Exhausted {
        attempts: u32,
        last_error: String,
        /// The model's last raw reply, for debugging.
        last_source: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_bytes_layout() {
        let u = ShaderUniforms { i_time: 1.0, i_frame: 2.0, i_resolution: [3.0, 4.0], i_mouse: [5.0, 6.0, 7.0, 8.0] };
        let b = u.to_bytes();
        let at = |o: usize| f32::from_ne_bytes(b[o..o + 4].try_into().unwrap());
        assert_eq!((at(0), at(4), at(8), at(12), at(16), at(28)), (1.0, 2.0, 3.0, 4.0, 5.0, 8.0));
        assert_eq!(std::mem::offset_of!(ShaderUniforms, i_mouse), 16);
    }
}
