//! How long a pose model takes to load on CoreML with and without the compiled-model cache.
//!
//! `cargo run --release -p lumencast-pose --example load_time -- [rtmo-s|rtmo-t|movenet]`

use std::time::Instant;

use lumencast_pose::{CoreMlSettings, PoseConfig, PoseEngine, PoseModel, Provider};

fn main() {
    let model = match std::env::args().nth(1).as_deref() {
        Some("rtmo-t") => PoseModel::RtmoT,
        Some("movenet") => PoseModel::MoveNetMultiPose,
        _ => PoseModel::RtmoS,
    };
    let cache = std::env::temp_dir().join(format!("lumencast-coreml-cache-test-{}", std::process::id()));
    for (label, cache_dir) in
        [("no cache", None), ("cache, first", Some(cache.clone())), ("cache, again", Some(cache.clone()))]
    {
        let cfg = PoseConfig {
            provider: Provider::CoreMl,
            coreml: CoreMlSettings { cache_dir, ..Default::default() },
            ..PoseConfig::with_model(model)
        };
        let t = Instant::now();
        match PoseEngine::new(cfg) {
            Ok(_) => println!("{} {label:<14} {:.2} s", model.name(), t.elapsed().as_secs_f32()),
            Err(e) => println!("{} {label:<14} failed: {e}", model.name()),
        }
    }
    let _ = std::fs::remove_dir_all(&cache);
}
