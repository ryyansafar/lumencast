//! The output tap reads small copies of a projector's output back without waiting: a frame of
//! known colours must come back halved, with the time it was drawn, and the copy nearest a
//! given time is the one handed out. Skips without a GPU.

use lumencast_render::gpu::{begin_pass, RenderTarget};
use lumencast_render::output_tap::{OutputTap, TAP_COLS};
use lumencast_render::{snapshot, wgpu};

/// Fills the target with one colour.
fn fill(device: &wgpu::Device, queue: &wgpu::Queue, rt: &RenderTarget, rgb: [f64; 3]) {
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let clear = wgpu::Color { r: rgb[0], g: rgb[1], b: rgb[2], a: 1.0 };
    drop(begin_pass(&mut enc, &rt.view, None, Some(clear)));
    queue.submit(Some(enc.finish()));
}

#[test]
fn copies_come_back_small_with_their_time() {
    let Ok((_i, _a, device, queue)) = snapshot::headless_device() else { return };
    let rt = RenderTarget::new(&device, [1280, 720], false);
    let mut tap = OutputTap::new();
    // Red at t = 1, then blue at t = 1.1 (linear 0.214 is sRGB 128).
    fill(&device, &queue, &rt, [1.0, 0.0, 0.0]);
    tap.capture(&device, &queue, 1, &rt, 1.0);
    fill(&device, &queue, &rt, [0.0, 0.0, 0.214]);
    tap.capture(&device, &queue, 1, &rt, 1.1);
    tap.capture(&device, &queue, 1, &rt, 1.1);
    for _ in 0..200 {
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        tap.poll(&device);
        if tap.len(1) == 2 {
            break;
        }
    }
    assert_eq!(tap.len(1), 2, "both copies arrived (the repeated time was skipped)");
    let red = tap.frame_at(1, 0.95).unwrap();
    assert_eq!((red.width, red.height), (TAP_COLS, 90));
    assert_eq!(red.time, 1.0);
    assert_eq!(&red.rgba[..4], &[255, 0, 0, 255]);
    let blue = tap.frame_at(1, 1.2).unwrap();
    let px = &blue.rgba[(45 * TAP_COLS as usize + 80) * 4..][..3];
    assert!(px[0] < 2 && px[1] < 2 && (126..=130).contains(&px[2]), "{px:?}");
    tap.retain(&[]);
    assert!(tap.frame_at(1, 1.0).is_none() && tap.is_empty());
}
