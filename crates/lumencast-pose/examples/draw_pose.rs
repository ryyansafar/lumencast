//! Runs a pose model on a picture and writes a copy with the skeletons drawn on, to check
//! the keypoints by eye.
//!
//! `cargo run --release -p lumencast-pose --example draw_pose -- [IN] [OUT.png] [rtmo-s|rtmo-t|movenet] [cpu]`
//!
//! IN defaults to the test photo from `scripts/fetch-models.sh`, OUT to `pose.png`.

use image::{Rgba, RgbaImage};
use lumencast_pose::{find_model, PoseConfig, PoseEngine, PoseModel, Provider, COCO17_SKELETON};

fn line(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), c: Rgba<u8>) {
    let steps = (a.0 - b.0).abs().max((a.1 - b.1).abs()).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        dot(img, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), 1, c);
    }
}

fn dot(img: &mut RgbaImage, p: (f32, f32), r: i32, c: Rgba<u8>) {
    for dy in -r..=r {
        for dx in -r..=r {
            let (x, y) = (p.0 as i32 + dx, p.1 as i32 + dy);
            if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
                img.put_pixel(x as u32, y as u32, c);
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let input = match args.first() {
        Some(p) => p.into(),
        None => find_model("test/people-walking.jpg")?,
    };
    let output = args.get(1).cloned().unwrap_or_else(|| "pose.png".into());
    let model = match args.get(2).map(String::as_str) {
        Some("rtmo-t") => PoseModel::RtmoT,
        Some("movenet") => PoseModel::MoveNetMultiPose,
        _ => PoseModel::RtmoS,
    };
    let provider = if args.get(3).map(String::as_str) == Some("cpu") { Provider::Cpu } else { Provider::Auto };
    let mut img = image::open(&input)?.to_rgba8();
    let mut engine = PoseEngine::new(PoseConfig { provider, ..PoseConfig::with_model(model) })?;
    let people = engine.detect(img.as_raw(), img.width(), img.height())?;
    let (w, h) = (img.width() as f32, img.height() as f32);
    let px = |x: f32, y: f32| (x * w, y * h);
    for (i, p) in people.iter().enumerate() {
        let colour = [Rgba([255, 60, 60, 255]), Rgba([60, 200, 255, 255]), Rgba([120, 255, 80, 255])][i % 3];
        println!("person {i}: score {:.2}, box {:?}", p.score, p.bbox);
        for (a, b) in COCO17_SKELETON {
            let (ka, kb) = (p.keypoint(a), p.keypoint(b));
            if ka.seen() && kb.seen() {
                line(&mut img, px(ka.x, ka.y), px(kb.x, kb.y), colour);
            }
        }
        for k in p.keypoints.iter().filter(|k| k.seen()) {
            dot(&mut img, px(k.x, k.y), 3, colour);
        }
        let (a, b) = (px(p.bbox.min.x, p.bbox.min.y), px(p.bbox.max.x, p.bbox.max.y));
        for (s, e) in
            [((a.0, a.1), (b.0, a.1)), ((b.0, a.1), (b.0, b.1)), ((b.0, b.1), (a.0, b.1)), ((a.0, b.1), (a.0, a.1))]
        {
            line(&mut img, s, e, colour);
        }
        if let Some(head) = p.head_point() {
            dot(&mut img, px(head.x, head.y), 6, Rgba([255, 255, 0, 255]));
        }
        if let Some(feet) = p.feet_point() {
            dot(&mut img, px(feet.x, feet.y), 6, Rgba([255, 0, 255, 255]));
        }
    }
    img.save(&output)?;
    println!("{} people on {:?} → {output}", people.len(), engine.provider());
    Ok(())
}
