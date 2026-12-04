//! Writes the person mask of a picture as PNGs, for every model: `<model>.png` (the mask at the
//! picture's size) and `<model>-cutout.png` (the picture, the background dimmed).
//!
//! `cargo run --release -p lumencast-seg --example draw_seg -- [IMAGE] [OUT_DIR] [--guided[=RADIUS,EPS]] [--cpu]`
//!
//! Defaults: the test photo from `scripts/fetch-models.sh`, and `target/seg`. Each picture is fed
//! 5 times, as a camera would (RVM settles over its first frames).

use lumencast_seg::{find_model, OutputSize, Provider, SegConfig, SegEngine, SegModel, Upsample};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flags: Vec<&str> = args.iter().map(String::as_str).filter(|a| a.starts_with("--")).collect();
    let mut plain = args.iter().filter(|a| !a.starts_with("--"));
    let image = match plain.next() {
        Some(p) => p.into(),
        None => find_model("test/people-walking.jpg")?,
    };
    let out = std::path::PathBuf::from(plain.next().map_or("target/seg", String::as_str));
    std::fs::create_dir_all(&out)?;
    let img = image::open(&image)?.to_rgba8();
    let (w, h) = img.dimensions();
    println!("{} ({w}x{h})", image.display());
    for model in SegModel::ALL {
        let mut cfg = SegConfig::with_model(model);
        cfg.post.output = OutputSize::Camera;
        if let Some(g) = flags.iter().find_map(|f| f.strip_prefix("--guided")) {
            let (r, e) = g.trim_start_matches('=').split_once(',').unwrap_or(("1", "0.01"));
            cfg.post.upsample = Upsample::Guided { radius: r.parse().unwrap_or(1), eps: e.parse().unwrap_or(1e-2) };
        }
        if flags.contains(&"--cpu") {
            cfg.provider = Provider::Cpu;
        }
        let mut engine = match SegEngine::new(cfg) {
            Ok(e) => e,
            Err(e) => {
                println!("{}: {e}", model.name());
                continue;
            }
        };
        let mut mask = engine.segment(img.as_raw(), w, h)?;
        for _ in 0..4 {
            mask = engine.segment(img.as_raw(), w, h)?;
        }
        let gray = image::GrayImage::from_raw(mask.width, mask.height, mask.alpha.clone()).ok_or("mask size")?;
        gray.save(out.join(format!("{}.png", model.id())))?;
        let mut cut = img.clone();
        for (px, &a) in cut.pixels_mut().zip(&mask.alpha) {
            let k = 0.15 + 0.85 * f32::from(a) / 255.0;
            for c in &mut px.0[..3] {
                *c = (f32::from(*c) * k) as u8;
            }
        }
        cut.save(out.join(format!("{}-cutout.png", model.id())))?;
        println!(
            "{:<44} {:?}{}: coverage {:.3}, {:.1} ms -> {}",
            model.name(),
            engine.provider(),
            if engine.is_half() { " fp16" } else { "" },
            mask.coverage(0.5),
            engine.timings().total_ms(),
            out.join(format!("{}.png", model.id())).display()
        );
    }
    Ok(())
}
