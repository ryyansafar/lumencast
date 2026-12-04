//! GPU time of each trompe-l'œil scene at the content resolution (1024 x 576):
//! `cargo run --release -p lumencast-render --example scene_timing`.
//!
//! Each preset is drawn in batches of 40 and 240 passes; the difference divided by 200 is the
//! time of one pass, without the fixed cost of submitting and waiting. Several moments are
//! measured, so busy ones (bricks in flight) count too.

use std::time::Instant;

use lumencast_core::{Command, Project, ScenePreset};
use lumencast_render::compositor::CONTENT_SIZE;
use lumencast_render::trompe::{SceneLook, ScenePass, SceneUniform};
use lumencast_render::{snapshot, RenderTarget};

struct Bench<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    pass: &'a ScenePass,
    target: &'a RenderTarget,
    bind: &'a wgpu::BindGroup,
}

impl Bench<'_> {
    /// Milliseconds for `n` passes of `preset`, from submit to done.
    fn batch(&self, preset: ScenePreset, n: usize) -> f64 {
        let start = Instant::now();
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("timing") });
        for _ in 0..n {
            self.pass.draw(&mut enc, &self.target.view, self.bind, preset);
        }
        self.queue.submit(Some(enc.finish()));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finished");
        start.elapsed().as_secs_f64() * 1000.0
    }
}

fn main() {
    let (_instance, adapter, device, queue) = snapshot::headless_device().expect("a GPU");
    let info = adapter.get_info();
    println!("{} ({:?}), {}x{} content", info.name, info.backend, CONTENT_SIZE[0], CONTENT_SIZE[1]);
    let pass = ScenePass::new(&device);
    let target = RenderTarget::new(&device, CONTENT_SIZE, false);
    let (buffer, bind) = pass.uniforms(&device);
    let bench = Bench { device: &device, queue: &queue, pass: &pass, target: &target, bind: &bind };
    for preset in ScenePreset::ALL {
        let mut p = Project::default();
        Command::parse(&format!("source 1 scene {}", preset.key())).and_then(|c| c.apply(&mut p)).unwrap();
        let s = p.surface(1).unwrap();
        let mut times = Vec::new();
        for t in [1.0, 4.0, 5.5, 7.5, 12.0] {
            let u = SceneUniform::new(s, 16.0 / 9.0, SceneLook::of(&s.source).unwrap(), t, 0, CONTENT_SIZE);
            queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&u));
            bench.batch(preset, 10);
            let short = bench.batch(preset, 40);
            let long = bench.batch(preset, 240);
            times.push((long - short) / 200.0);
        }
        let worst = times.iter().copied().fold(0.0, f64::max);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        println!("{:<16} mean {mean:.3} ms   worst {worst:.3} ms per frame", preset.label());
    }
}
