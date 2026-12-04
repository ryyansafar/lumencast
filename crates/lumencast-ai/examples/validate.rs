//! Validate a Shadertoy-style `mainImage` GLSL file without any AI.
//!
//! ```text
//! cargo run --example validate -- tests/shaders/rings.glsl
//! cargo run --example validate -- --full my_shader.frag   # complete #version 450 shader
//! cargo run --example validate -- --wgsl tests/shaders/rings.glsl  # also print WGSL
//! ```

use std::process::ExitCode;

use lumencast_ai::shader::{compile_main_image, glsl_to_wgsl};

fn main() -> ExitCode {
    let mut full = false;
    let mut print_wgsl = false;
    let mut path = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--full" => full = true,
            "--wgsl" => print_wgsl = true,
            "-h" | "--help" => {
                eprintln!("usage: validate [--full] [--wgsl] <file.glsl>");
                return ExitCode::SUCCESS;
            }
            _ => path = Some(arg),
        }
    }
    let Some(path) = path else {
        eprintln!("usage: validate [--full] [--wgsl] <file.glsl>");
        return ExitCode::from(2);
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let result = if full { glsl_to_wgsl(&src) } else { compile_main_image(&src).map(|c| c.wgsl) };
    match result {
        Ok(wgsl) => {
            if print_wgsl {
                println!("{wgsl}");
            }
            eprintln!("OK: {path} compiles to WGSL (fragment entry point \"main\")");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
