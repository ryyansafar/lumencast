//! Times every segmentation model on every provider: median and 95th percentile per 720p
//! picture (fitting, inference and post-processing), plus the network alone.
//!
//! `cargo run --release -p lumencast-seg --example bench_seg`
//!
//! Options: `--frames N` (default 100), `--models rvm,selfie,selfie-landscape,modnet`,
//! `--providers coreml,coreml-nn,coreml-gpu,coreml-ane,cpu`, `--threads N` (CPU threads, 0 = all),
//! `--input WxH` and `--ratio R` (RVM / MODNet), `--camera` (masks at 1280x720, bilinear),
//! `--guided` (masks at 1280x720, guided filter, radius 1, eps 0.01), `--image PATH`, `--cache DIR` (CoreML cache
//! folder: the second run loads without compiling).
//!
//! `--combined SECONDS`: instead, runs a `SegWorker` (the first model and provider) and a
//! `PoseWorker` (`--pose rtmo-s|rtmo-t|movenet`) side by side on the same frames, fed at 30 fps,
//! and reports each one's rate and time per frame, alone and together.

use std::sync::Arc;
use std::time::{Duration, Instant};

use lumencast_pose::{PoseConfig, PoseFrame, PoseModel, PoseWorker, TrackerConfig};
use lumencast_seg::{
    find_model, CoreMlFormat, CoreMlSettings, CoreMlUnits, OutputSize, PostConfig, Provider, SegConfig, SegEngine,
    SegModel, SegWorker, Upsample, WorkerStatus,
};

fn runs(names: &str) -> Vec<(&'static str, Provider, CoreMlSettings)> {
    let coreml = |units, format| CoreMlSettings { units, format, cache_dir: None };
    names
        .split(',')
        .filter_map(|n| {
            Some(match n.trim() {
                "coreml" => {
                    ("CoreML (ML Program)", Provider::CoreMl, coreml(CoreMlUnits::All, CoreMlFormat::MlProgram))
                }
                "coreml-nn" => {
                    ("CoreML (NeuralNetwork)", Provider::CoreMl, coreml(CoreMlUnits::All, CoreMlFormat::NeuralNetwork))
                }
                "coreml-gpu" => {
                    ("CoreML (CPU+GPU)", Provider::CoreMl, coreml(CoreMlUnits::CpuAndGpu, CoreMlFormat::Auto))
                }
                "coreml-ane" => {
                    ("CoreML (CPU+ANE)", Provider::CoreMl, coreml(CoreMlUnits::CpuAndNeuralEngine, CoreMlFormat::Auto))
                }
                "cpu" => ("CPU", Provider::Cpu, CoreMlSettings::default()),
                other => {
                    eprintln!("unknown provider '{other}'");
                    return None;
                }
            })
        })
        .collect()
}

/// The test photo fitted onto a grey 1280x720 frame, or a synthetic picture.
fn picture(path: Option<String>) -> (Vec<u8>, u32, u32, String) {
    let (w, h) = (1280u32, 720u32);
    let mut frame = image::RgbaImage::from_pixel(w, h, image::Rgba([90, 90, 90, 255]));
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
        _ => {
            for (x, y, px) in frame.enumerate_pixels_mut() {
                *px = image::Rgba([(x * 255 / w) as u8, (y * 255 / h) as u8, ((x ^ y) & 255) as u8, 255]);
            }
            format!("synthetic {w}x{h} picture (run scripts/fetch-models.sh for the photo)")
        }
    };
    (frame.into_raw(), w, h, what)
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    sorted[((sorted.len() as f32 - 1.0) * p).round() as usize]
}

struct Options {
    frames: usize,
    models: Vec<SegModel>,
    providers: String,
    threads: usize,
    input: Option<(u32, u32)>,
    ratio: Option<f32>,
    post: PostConfig,
    image: Option<String>,
    combined: Option<u64>,
    pose: PoseModel,
    cache: Option<std::path::PathBuf>,
}

fn options() -> Options {
    let mut o = Options {
        frames: 100,
        models: SegModel::ALL.to_vec(),
        providers: "coreml,cpu".into(),
        threads: 0,
        input: None,
        ratio: None,
        post: PostConfig::default(),
        image: None,
        combined: None,
        pose: PoseModel::RtmoT,
        cache: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match a.as_str() {
            "--frames" => o.frames = value().parse().unwrap_or(o.frames).max(1),
            "--models" => o.models = value().split(',').filter_map(|m| SegModel::from_id(m.trim())).collect(),
            "--providers" => o.providers = value(),
            "--threads" => o.threads = value().parse().unwrap_or(0),
            "--input" => o.input = value().split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))),
            "--ratio" => o.ratio = value().parse().ok(),
            "--camera" => o.post.output = OutputSize::Camera,
            "--guided" => {
                o.post.output = OutputSize::Camera;
                o.post.upsample = Upsample::Guided { radius: 1, eps: 1e-2 };
            }
            "--image" => o.image = Some(value()),
            "--cache" => o.cache = Some(value().into()),
            "--combined" => o.combined = value().parse().ok(),
            "--pose" => {
                o.pose = match value().as_str() {
                    "rtmo-s" => PoseModel::RtmoS,
                    "movenet" => PoseModel::MoveNetMultiPose,
                    _ => PoseModel::RtmoT,
                }
            }
            other => eprintln!("ignoring '{other}'"),
        }
    }
    o
}

fn config(o: &Options, model: SegModel, provider: Provider, coreml: CoreMlSettings) -> SegConfig {
    let coreml = CoreMlSettings { cache_dir: o.cache.clone(), ..coreml };
    let mut cfg = SegConfig { provider, coreml, threads: o.threads, ..SegConfig::with_model(model) };
    if !model.fixed_input() {
        cfg.input_size = o.input;
        cfg.downsample_ratio = o.ratio.filter(|_| model == SegModel::Rvm);
    }
    cfg.post = PostConfig { smoothing: cfg.post.smoothing, ..o.post };
    cfg
}

fn main() {
    let o = options();
    let (rgba, w, h, what) = picture(o.image.clone());
    let load = std::process::Command::new("sysctl").args(["-n", "vm.loadavg"]).output().ok();
    if let Some(l) = load.and_then(|o| String::from_utf8(o.stdout).ok()) {
        println!("system load average: {}", l.trim());
    }
    if let Some(seconds) = o.combined {
        return combined(&o, rgba, w, h, seconds);
    }
    println!("picture: {what}; {} timed frames after 10 warm-up frames; masks {:?}", o.frames, o.post.output);
    println!(
        "{:<44} {:<24} {:>9} {:>6} {:>9} {:>9} {:>9} {:>9}   median pre / net / post ms",
        "model", "provider", "input", "load s", "median ms", "p95 ms", "net p95", "coverage"
    );
    for &model in &o.models {
        for (label, provider, coreml) in runs(&o.providers) {
            let cfg = config(&o, model, provider, coreml);
            let t = Instant::now();
            let mut engine = match SegEngine::new(cfg.clone()) {
                Ok(e) => e,
                Err(e) => {
                    println!("{:<44} {label:<24} failed: {e}", model.name());
                    continue;
                }
            };
            let load_s = t.elapsed().as_secs_f32();
            let mut mask = lumencast_seg::Mask::default();
            for _ in 0..10 {
                engine.segment_into(&rgba, w, h, &mut mask).expect("segment");
            }
            let (mut total, mut pre, mut net, mut post) = (vec![], vec![], vec![], vec![]);
            for _ in 0..o.frames {
                let t = Instant::now();
                engine.segment_into(&rgba, w, h, &mut mask).expect("segment");
                total.push(t.elapsed().as_secs_f32() * 1000.0);
                let tm = engine.timings();
                pre.push(tm.preprocess_ms);
                net.push(tm.network_ms);
                post.push(tm.postprocess_ms);
            }
            for v in [&mut total, &mut pre, &mut net, &mut post] {
                v.sort_by(f32::total_cmp);
            }
            let (iw, ih) = engine.input_size();
            println!(
                "{:<44} {:<24} {:>9} {:>6.1} {:>9.2} {:>9.2} {:>9.2} {:>9.3}   {:.2} / {:.2} / {:.2}{}",
                model.name(),
                format!("{label} {:?}{}", engine.provider(), if engine.is_half() { " fp16" } else { "" }),
                format!("{iw}x{ih}"),
                load_s,
                percentile(&total, 0.5),
                percentile(&total, 0.95),
                percentile(&net, 0.95),
                mask.coverage(cfg.threshold),
                percentile(&pre, 0.5),
                percentile(&net, 0.5),
                percentile(&post, 0.5),
                if model == SegModel::Rvm { format!(" (ratio {})", cfg.ratio()) } else { String::new() },
            );
        }
    }
}

/// Seg and pose workers fed the same frames at 30 fps: rate and time per frame of each.
fn combined(o: &Options, rgba: Vec<u8>, w: u32, h: u32, seconds: u64) {
    let model = o.models.first().copied().unwrap_or_default();
    let (_, provider, coreml) = runs(&o.providers).into_iter().next().expect("a provider");
    let seg_cfg = config(o, model, provider, coreml);
    let pose_cfg = PoseConfig::with_model(o.pose);
    let rgba = Arc::new(rgba);
    let feed = |seg: Option<&SegWorker>, pose: Option<&PoseWorker>| {
        let start = Instant::now();
        let (mut counter, mut seg_seen, mut pose_seen) = (0u64, (0u64, 0u32, 0.0f32), (0u64, 0u32, 0.0f32));
        while start.elapsed() < Duration::from_secs(seconds) {
            counter += 1;
            let frame = PoseFrame { width: w, height: h, rgba: rgba.clone(), counter, timestamp: Instant::now() };
            if let Some(p) = pose {
                p.submit(frame.clone());
            }
            if let Some(s) = seg {
                s.submit(frame);
            }
            std::thread::sleep(Duration::from_millis(33));
            if let Some(r) = seg.and_then(SegWorker::latest).filter(|r| r.frame != seg_seen.0) {
                seg_seen = (r.frame, seg_seen.1 + 1, seg_seen.2 + r.inference_ms);
            }
            if let Some(r) = pose.and_then(PoseWorker::latest).filter(|r| r.frame != pose_seen.0) {
                pose_seen = (r.frame, pose_seen.1 + 1, pose_seen.2 + r.inference_ms);
            }
        }
        let rate = |n: u32| n as f32 / seconds as f32;
        let avg = |(_, n, t): (u64, u32, f32)| if n > 0 { t / n as f32 } else { 0.0 };
        (rate(seg_seen.1), avg(seg_seen), rate(pose_seen.1), avg(pose_seen))
    };
    let wait = |status: &dyn Fn() -> WorkerStatus, what: &str| {
        let t = Instant::now();
        while status() == WorkerStatus::Loading && t.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if let WorkerStatus::Error(e) = status() {
            panic!("{what}: {e}");
        }
    };
    let seg = SegWorker::start("bench", seg_cfg);
    let pose = PoseWorker::start("bench", pose_cfg, TrackerConfig::default());
    wait(&|| seg.status(), "segmentation");
    wait(&|| pose.status(), "pose");
    println!("{} ({provider:?}) + {} (Auto), {w}x{h} frames at 30 fps, {seconds} s each:", model.name(), o.pose.name());
    let (sr, sm, _, _) = feed(Some(&seg), None);
    println!("  segmentation alone: {sr:5.1} results/s, {sm:6.2} ms per frame");
    let (_, _, pr, pm) = feed(None, Some(&pose));
    println!("  pose alone:         {pr:5.1} results/s, {pm:6.2} ms per frame");
    let (sr, sm, pr, pm) = feed(Some(&seg), Some(&pose));
    println!("  both: segmentation  {sr:5.1} results/s, {sm:6.2} ms; pose {pr:5.1} results/s, {pm:6.2} ms");
}
