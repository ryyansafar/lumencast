//! Times every pose model on every provider: median and 95th percentile per picture
//! (letterboxing, inference and decoding), at each model's native input size.
//!
//! `cargo run --release -p lumencast-pose --example bench_pose`
//!
//! Options: `--frames N` (default 200), `--models rtmo-s,rtmo-t,movenet`,
//! `--providers coreml,coreml-gpu,coreml-ane,coreml-nn,cpu`, `--threads N` (CPU threads, 0 = all),
//! `--image PATH`, `--blank` (an empty grey frame), `--no-warm-up`. The picture is the test photo from `scripts/fetch-models.sh`, placed on a
//! 1280x720 camera-sized frame (a synthetic picture if the photo is missing).

use std::time::{Duration, Instant};

use lumencast_pose::{
    find_model, CoreMlFormat, CoreMlSettings, CoreMlUnits, PoseConfig, PoseEngine, PoseModel, Provider,
};

struct Run {
    label: &'static str,
    provider: Provider,
    coreml: CoreMlSettings,
}

fn runs(names: &str) -> Vec<Run> {
    let coreml = |units, format| CoreMlSettings { units, format, cache_dir: None };
    names
        .split(',')
        .filter_map(|n| {
            Some(match n.trim() {
                "coreml" => Run {
                    label: "CoreML (all units)",
                    provider: Provider::CoreMl,
                    coreml: coreml(CoreMlUnits::All, CoreMlFormat::Auto),
                },
                "coreml-gpu" => Run {
                    label: "CoreML (CPU+GPU)",
                    provider: Provider::CoreMl,
                    coreml: coreml(CoreMlUnits::CpuAndGpu, CoreMlFormat::Auto),
                },
                "coreml-ane" => Run {
                    label: "CoreML (CPU+ANE)",
                    provider: Provider::CoreMl,
                    coreml: coreml(CoreMlUnits::CpuAndNeuralEngine, CoreMlFormat::Auto),
                },
                "coreml-nn" => Run {
                    label: "CoreML (NeuralNetwork)",
                    provider: Provider::CoreMl,
                    coreml: coreml(CoreMlUnits::All, CoreMlFormat::NeuralNetwork),
                },
                "cpu" => Run { label: "CPU", provider: Provider::Cpu, coreml: CoreMlSettings::default() },
                other => {
                    eprintln!("unknown provider '{other}'");
                    return None;
                }
            })
        })
        .collect()
}

fn models(names: &str) -> Vec<PoseModel> {
    names
        .split(',')
        .filter_map(|n| match n.trim() {
            "rtmo-s" => Some(PoseModel::RtmoS),
            "rtmo-t" => Some(PoseModel::RtmoT),
            "movenet" => Some(PoseModel::MoveNetMultiPose),
            other => {
                eprintln!("unknown model '{other}'");
                None
            }
        })
        .collect()
}

/// The test photo fitted onto a grey 1280x720 frame, or a synthetic picture.
fn picture(path: Option<String>) -> (Vec<u8>, u32, u32, String) {
    let (w, h) = (1280u32, 720u32);
    let mut frame = image::RgbaImage::from_pixel(w, h, image::Rgba([90, 90, 90, 255]));
    if path.as_deref() == Some("") {
        return (frame.into_raw(), w, h, format!("empty grey {w}x{h} frame"));
    }
    let path = path.map(Into::into).or_else(|| find_model("test/people-walking.jpg").ok());
    let what = match path.as_ref().map(|p| image::open(p).map(|i| (p, i))) {
        Some(Ok((p, img))) => {
            let img = img.to_rgba8();
            let s = (w as f32 / img.width() as f32).min(h as f32 / img.height() as f32);
            let (iw, ih) = ((img.width() as f32 * s) as u32, (img.height() as f32 * s) as u32);
            let small = image::imageops::resize(&img, iw, ih, image::imageops::FilterType::Triangle);
            image::imageops::overlay(&mut frame, &small, i64::from((w - iw) / 2), i64::from((h - ih) / 2));
            format!("{} on a {w}x{h} frame", p.display())
        }
        other => {
            if let Some(Err(e)) = other {
                eprintln!("could not read the test photo: {e}");
            }
            for (x, y, px) in frame.enumerate_pixels_mut() {
                *px = image::Rgba([(x * 255 / w) as u8, (y * 255 / h) as u8, ((x ^ y) & 255) as u8, 255]);
            }
            format!("synthetic {w}x{h} picture (run scripts/fetch-models.sh for the photo)")
        }
    };
    (frame.into_raw(), w, h, what)
}

fn percentile(sorted: &[Duration], p: f64) -> f64 {
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i].as_secs_f64() * 1000.0
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut frames, mut model_list, mut provider_list, mut threads, mut image, mut warm_up) =
        (200usize, "rtmo-s,rtmo-t,movenet".to_string(), "coreml,cpu".to_string(), 0usize, None, true);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match a.as_str() {
            "--frames" => frames = value().parse().unwrap_or(frames).max(1),
            "--models" => model_list = value(),
            "--providers" => provider_list = value(),
            "--threads" => threads = value().parse().unwrap_or(0),
            "--image" => image = Some(value()),
            "--no-warm-up" => warm_up = false,
            "--blank" => image = Some(String::new()),
            other => eprintln!("ignoring '{other}'"),
        }
    }
    let (rgba, w, h, what) = picture(image);
    println!("picture: {what}; {frames} timed frames after 10 warm-up frames");
    let load = std::process::Command::new("sysctl").args(["-n", "vm.loadavg"]).output().ok();
    if let Some(l) = load.and_then(|o| String::from_utf8(o.stdout).ok()) {
        println!("system load average: {}", l.trim());
    }
    println!(
        "{:<28} {:<24} {:>7} {:>9} {:>9} {:>9} {:>7}   median pre / net / post ms",
        "model", "provider", "input", "load s", "median ms", "p95 ms", "people"
    );
    for model in models(&model_list) {
        for run in runs(&provider_list) {
            let cfg = PoseConfig {
                provider: run.provider,
                coreml: run.coreml.clone(),
                threads,
                warm_up,
                ..PoseConfig::with_model(model)
            };
            let (iw, ih) = cfg.input();
            let t0 = Instant::now();
            let mut engine = match PoseEngine::new(cfg) {
                Ok(e) => e,
                Err(e) => {
                    println!("{:<28} {:<24} {iw:>3}x{ih:<3} failed: {e}", model.name(), run.label);
                    continue;
                }
            };
            let load = t0.elapsed().as_secs_f64();
            let mut out = Vec::new();
            let mut failed = None;
            for _ in 0..10 {
                if let Err(e) = engine.detect_into(&rgba, w, h, &mut out) {
                    failed = Some(e);
                }
            }
            let mut times = Vec::with_capacity(frames);
            let mut stages: [Vec<f32>; 3] = Default::default();
            for _ in 0..frames {
                let t = Instant::now();
                if let Err(e) = engine.detect_into(&rgba, w, h, &mut out) {
                    failed = Some(e);
                }
                times.push(t.elapsed());
                let s = engine.timings();
                for (v, x) in stages.iter_mut().zip([s.preprocess_ms, s.network_ms, s.postprocess_ms]) {
                    v.push(x);
                }
            }
            if let Some(e) = failed {
                println!("{:<28} {:<24} {iw:>3}x{ih:<3} detect failed: {e}", model.name(), run.label);
                continue;
            }
            times.sort();
            let median = |v: &mut Vec<f32>| {
                v.sort_by(f32::total_cmp);
                v[v.len() / 2]
            };
            let [pre, net, post] = &mut stages;
            println!(
                "{:<28} {:<24} {iw:>3}x{ih:<3} {load:>9.2} {:>9.2} {:>9.2} {:>7}   {:.1} / {:.1} / {:.1}{}",
                model.name(),
                run.label,
                percentile(&times, 0.5),
                percentile(&times, 0.95),
                out.len(),
                median(pre),
                median(net),
                median(post),
                if engine.is_split() { " (split)" } else { "" },
            );
        }
    }
}
