//! Prints the inputs and outputs of an ONNX model file as ONNX Runtime sees them, and
//! optionally times it on a zero input (float inputs only; dynamic dimensions become 1).
//!
//! `cargo run --release -p lumencast-pose --example probe_model -- FILE [--time N] [--coreml] [--fix DIM=SIZE]`

use std::time::Instant;

use ort::ep;
use ort::session::builder::AutoDevicePolicy;
use ort::session::Session;
use ort::value::{DynValue, Tensor, ValueType};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: probe_model FILE [--time N] [--coreml]")?;
    let (mut runs, mut coreml, mut fixed) = (0usize, false, Vec::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--time" => runs = args.next().and_then(|n| n.parse().ok()).unwrap_or(50),
            "--coreml" => coreml = true,
            "--fix" => {
                let spec = args.next().unwrap_or_default();
                let (name, v) = spec.split_once('=').ok_or("--fix NAME=SIZE")?;
                fixed.push((name.to_string(), v.parse::<i64>()?));
            }
            other => return Err(format!("unknown option {other}").into()),
        }
    }
    let env = ort::init().with_name("probe").build()?;
    let mut builder = Session::builder(&env)?.with_auto_device(AutoDevicePolicy::PreferCPU)?;
    for (name, v) in &fixed {
        builder = builder.with_dimension_override(name, *v)?;
    }
    #[cfg(target_os = "macos")]
    if coreml {
        builder = builder.with_execution_providers([ep::CoreML::default()
            .with_model_format(ep::coreml::ModelFormat::MLProgram)
            .with_static_input_shapes(true)
            .build()
            .error_on_failure()])?;
    }
    let _ = (coreml, ep::CPU::default());
    let t0 = Instant::now();
    let mut session = builder.commit_from_file(&path)?;
    println!("loaded in {:.2} s", t0.elapsed().as_secs_f32());
    for i in session.inputs() {
        println!("input  {:<24} {:?}", i.name(), i.dtype());
    }
    for o in session.outputs() {
        println!("output {:<24} {:?}", o.name(), o.dtype());
    }
    if runs == 0 {
        return Ok(());
    }
    let mut inputs: Vec<(String, DynValue)> = Vec::new();
    for i in session.inputs() {
        let ValueType::Tensor { shape, .. } = i.dtype() else { return Err("non-tensor input".into()) };
        let dims: Vec<usize> = shape.iter().map(|&d| d.max(1) as usize).collect();
        let n = dims.iter().product();
        inputs.push((i.name().to_string(), Tensor::from_array((dims, vec![0f32; n]))?.into_dyn()));
    }
    let mut times = Vec::new();
    for _ in 0..runs + 5 {
        let t = Instant::now();
        let out = session.run(inputs.iter().map(|(n, v)| (n.as_str(), v)).collect::<Vec<_>>())?;
        drop(out);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let mut times = times.split_off(5);
    times.sort_by(f64::total_cmp);
    println!("median {:.2} ms, p95 {:.2} ms", times[times.len() / 2], times[times.len() * 95 / 100]);
    Ok(())
}
