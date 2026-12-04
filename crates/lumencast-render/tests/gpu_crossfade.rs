//! Cue crossfades on the GPU: a crossfade halfway is the average of the two looks (in linear
//! light), only surfaces in a crossfade are drawn twice, and a fade where only numbers change
//! interpolates without a second layer.

use glam::Vec2;
use lumencast_core::{Command, CuePlayer, Pattern, Project, Shape};
use lumencast_render::{crossfades, snapshot, wgpu, Crossfade, Engine};

const FULL: [Vec2; 4] = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
const POINTS: [Vec2; 5] =
    [Vec2::new(0.5, 0.5), Vec2::new(0.13, 0.21), Vec2::new(0.71, 0.33), Vec2::new(0.42, 0.8), Vec2::new(0.9, 0.9)];

fn to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// One small projector with one surface covering it.
fn project() -> Project {
    let mut p = Project::default();
    p.projectors[0].width = 320;
    p.projectors[0].height = 180;
    p.projectors[0].surfaces[0].shape = Shape::Quad { corners: FULL };
    p
}

fn run(p: &mut Project, line: &str) {
    Command::parse(line).and_then(|c| c.apply(p)).unwrap();
}

fn pixels(engine: &mut Engine, device: &wgpu::Device, queue: &wgpu::Queue, p: &Project) -> Vec<[f32; 3]> {
    engine.render(device, queue, p, 0.0, false);
    let out = engine.output(p.projectors[0].id).unwrap();
    let rgba = snapshot::read_rgba(device, queue, out).unwrap();
    let [w, h] = out.size;
    POINTS
        .iter()
        .map(|uv| {
            let (x, y) = (((uv.x * w as f32) as u32).min(w - 1), ((uv.y * h as f32) as u32).min(h - 1));
            let i = ((y * w + x) * 4) as usize;
            [to_linear(rgba[i]), to_linear(rgba[i + 1]), to_linear(rgba[i + 2])]
        })
        .collect()
}

#[test]
fn a_crossfade_halfway_is_the_average_of_both_looks() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    // Outgoing: the test card (a pattern with detail everywhere). Incoming: a solid colour.
    let a = project();
    let id = a.projectors[0].surfaces[0].id;
    assert_eq!(a.surface(id).unwrap().source.pattern, Pattern::TestCard);
    let mut b = a.clone();
    run(&mut b, &format!("pattern {id} solid"));
    run(&mut b, &format!("color {id} 0.2 0.4 1"));

    let only_a = pixels(&mut Engine::new(&device), &device, &queue, &a);
    let only_b = pixels(&mut Engine::new(&device), &device, &queue, &b);

    let mut engine = Engine::new(&device);
    engine.crossfades.insert(id, Crossfade { surface: b.surface(id).unwrap().clone(), mix: 0.5 });
    let mixed = pixels(&mut engine, &device, &queue, &a);
    assert_eq!(engine.compositor.layer_count(), 1, "only the fading surface is drawn twice");
    for (i, ((pa, pb), pm)) in only_a.iter().zip(&only_b).zip(&mixed).enumerate() {
        for c in 0..3 {
            let want = (pa[c] + pb[c]) / 2.0;
            assert!((pm[c] - want).abs() < 0.02, "point {i} channel {c}: {} vs average {want}", pm[c]);
        }
    }

    engine.crossfades.insert(id, Crossfade { surface: b.surface(id).unwrap().clone(), mix: 1.0 });
    let end = pixels(&mut engine, &device, &queue, &a);
    for (pe, pb) in end.iter().zip(&only_b) {
        assert!(pe.iter().zip(pb).all(|(x, y)| (x - y).abs() < 0.01), "mix 1 shows the incoming look");
    }
    // The fade is over: the project now holds the incoming look and nothing is drawn twice.
    engine.crossfades.clear();
    let after = pixels(&mut engine, &device, &queue, &b);
    assert_eq!(engine.compositor.layer_count(), 0);
    assert!(after.iter().zip(&only_b).all(|(x, y)| x.iter().zip(y).all(|(p, q)| (p - q).abs() < 0.01)));
}

#[test]
fn a_fade_from_hidden_and_a_numbers_only_fade() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else {
        eprintln!("no GPU available; skipping");
        return;
    };
    let mut p = project();
    let id = p.projectors[0].surfaces[0].id;
    run(&mut p, &format!("pattern {id} solid"));
    run(&mut p, &format!("color {id} 1 0 0"));
    run(&mut p, "cue-record 1");
    run(&mut p, &format!("color {id} 0 0 1"));
    run(&mut p, "cue-record 2");
    let mut player = CuePlayer::default();
    player.jump(&p.cues, &p, 1.0, 0.0).unwrap();
    player.go(&p.cues, &p, 10.0).unwrap();
    let mut frame = p.clone();
    let layers = player.apply_frame(&mut frame, 11.0);
    assert!(layers.is_empty(), "red to blue only changes numbers");
    let mut engine = Engine::new(&device);
    engine.crossfades = crossfades(&frame, &layers);
    let mid = pixels(&mut engine, &device, &queue, &frame);
    assert_eq!(engine.compositor.layer_count(), 0, "interpolated, not drawn twice");
    assert!((mid[0][0] - 0.5).abs() < 0.02 && mid[0][1] < 0.01 && (mid[0][2] - 0.5).abs() < 0.02, "{:?}", mid[0]);

    // Fading a hidden surface in through a crossfade (another pattern) draws it although the
    // outgoing look is hidden.
    let mut hidden = p.clone();
    run(&mut hidden, &format!("hide {id}"));
    let incoming = p.surface(id).unwrap().clone();
    engine.crossfades.insert(id, Crossfade { surface: incoming, mix: 0.25 });
    let quarter = pixels(&mut engine, &device, &queue, &hidden);
    assert!((quarter[0][2] - 0.25).abs() < 0.02, "a quarter of the incoming blue: {:?}", quarter[0]);
}
