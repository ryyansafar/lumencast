//! Trompe-l'œil scenes and masks, rendered headlessly and checked by pixel. Skipped (with a
//! note) when no GPU adapter is available. Set LUMENCAST_SNAPSHOT_DIR to keep the PNGs.

use glam::Vec2;
use lumencast_core::{Command, Pattern, Project, React, ReactTarget, Role, ScenePreset, Shape, SourceKind};
use lumencast_render::trompe::{SceneLook, ScenePass, SceneUniform};
use lumencast_render::{snapshot, Engine};

const W: usize = 1920;
const H: usize = 1080;

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    match snapshot::headless_device() {
        Ok((_i, _a, device, queue)) => Some((device, queue)),
        Err(e) => {
            eprintln!("no GPU available ({e}); skipping");
            None
        }
    }
}

/// One projector whose only surface covers the whole image and shows `preset` on a wall
/// 3.2 x 1.8 m, seen from 4 m away.
fn scene_project(preset: ScenePreset) -> Project {
    let mut p = Project::default();
    let s = &mut p.projectors[0].surfaces[0];
    s.shape = Shape::Quad { corners: [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y] };
    s.source.kind = SourceKind::scene(preset);
    s.world.size = Some([3.2, 1.8]);
    p
}

fn run(p: &mut Project, line: &str) {
    Command::parse(line).and_then(|c| c.apply(p)).unwrap_or_else(|e| panic!("{line}: {e}"));
}

fn render(engine: &mut Engine, device: &wgpu::Device, queue: &wgpu::Queue, p: &Project, t: f32) -> Vec<u8> {
    engine.render(device, queue, p, t, false);
    snapshot::read_rgba(device, queue, engine.output(p.projectors[0].id).unwrap()).unwrap()
}

/// A fresh engine's first frame at time `t` (the scene clock then equals `t * speed`).
fn first_frame(device: &wgpu::Device, queue: &wgpu::Queue, p: &Project, t: f32) -> Vec<u8> {
    render(&mut Engine::new(device), device, queue, p, t)
}

fn luma(px: &[u8]) -> f32 {
    0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2])
}

fn mean_luma(rgba: &[u8]) -> f32 {
    rgba.chunks(4).map(luma).sum::<f32>() / (rgba.len() / 4) as f32
}

fn pixel(rgba: &[u8], x: usize, y: usize) -> [u8; 3] {
    let i = (y * W + x) * 4;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

/// Mean x of the pixels in `area` (x0, y0, x1, y1) for which `keep` holds, and their count.
fn centroid_x(rgba: &[u8], area: [usize; 4], keep: impl Fn([u8; 3]) -> bool) -> (f32, usize) {
    centroid_x_at(rgba, area, |_, _, c| keep(c))
}

/// Like [`centroid_x`], with the pixel position passed to `keep` too.
fn centroid_x_at(rgba: &[u8], area: [usize; 4], keep: impl Fn(f32, f32, [u8; 3]) -> bool) -> (f32, usize) {
    let (mut sum, mut n) = (0.0, 0);
    for y in area[1]..area[3] {
        for x in area[0]..area[2] {
            if keep(x as f32, y as f32, pixel(rgba, x, y)) {
                sum += x as f32;
                n += 1;
            }
        }
    }
    (sum / n.max(1) as f32, n)
}

fn save(device: &wgpu::Device, queue: &wgpu::Queue, engine: &Engine, name: &str) {
    if let Ok(dir) = std::env::var("LUMENCAST_SNAPSHOT_DIR") {
        let path = std::path::Path::new(&dir).join(name);
        snapshot::save_png(device, queue, engine.output(1).unwrap(), &path).unwrap();
    }
}

#[test]
fn every_scene_lights_the_wall_and_is_the_same_at_the_same_time() {
    let Some((device, queue)) = gpu() else { return };
    for preset in ScenePreset::ALL {
        let p = scene_project(preset);
        let a = first_frame(&device, &queue, &p, 3.0);
        let b = first_frame(&device, &queue, &p, 3.0);
        assert!(a == b, "{preset:?}: two renders of the same moment differ");
        let lit = a.chunks(4).filter(|px| luma(px) > 40.0).count();
        assert!(lit * 100 > a.len() / 4, "{preset:?}: only {lit} pixels are lit");
        assert!(mean_luma(&a) > 6.0, "{preset:?}: mean brightness {}", mean_luma(&a));
        let later = first_frame(&device, &queue, &p, 7.5);
        assert!(a != later, "{preset:?}: nothing moves between 3 s and 7.5 s");
        let mut engine = Engine::new(&device);
        render(&mut engine, &device, &queue, &p, 3.0);
        save(&device, &queue, &engine, &format!("scene_{}.png", preset.key()));
    }
}

/// Every value the scene shader writes is a finite colour in 0..1, for every preset, at several
/// moments, from an awkward viewer (close, low and far to one side) too.
#[test]
fn scene_colours_are_finite() {
    let Some((device, queue)) = gpu() else { return };
    let size = [256u32, 144u32];
    let format = wgpu::TextureFormat::Rgba32Float;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("float scene"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let pass = ScenePass::with_format(&device, format);
    let (buffer, bind) = pass.uniforms(&device);
    let row = size[0] * 16;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("float readback"),
        size: u64::from(row * size[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for preset in ScenePreset::ALL {
        for (viewer, t) in [("viewer 1 4 1.3", 0.0), ("viewer 1 0.3 -2 6", 5.3), ("viewer 1 30 9 -30", 13.7)] {
            let mut p = scene_project(preset);
            run(&mut p, viewer);
            let s = p.surface(1).unwrap();
            let look = SceneLook::of(&s.source).unwrap();
            let u = SceneUniform::new(s, 16.0 / 9.0, look, t, 0, size);
            queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&u));
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            pass.draw(&mut enc, &view, &bind, preset);
            enc.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: Some(size[1]),
                    },
                },
                wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            );
            queue.submit(Some(enc.finish()));
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            {
                let data = slice.get_mapped_range().unwrap();
                let values: &[f32] = bytemuck::cast_slice(&data);
                let bad = values.iter().filter(|v| !v.is_finite() || **v < 0.0 || **v > 1.0).count();
                assert_eq!(bad, 0, "{preset:?} {viewer} t={t}: {bad} values outside 0..1 or not finite");
            }
            readback.unmap();
        }
    }
}

/// Moving to the side, things far behind the wall slide along with the viewer on the wall,
/// near ones less, the wall itself not at all; things in front of the wall slide the other way.
#[test]
fn moving_sideways_shows_parallax_in_the_right_direction() {
    let Some((device, queue)) = gpu() else { return };
    let px_per_m = W as f32 / 3.2;

    // Window: the far planet (red) moves further than the nearer moon (grey-blue).
    let mut p = scene_project(ScenePreset::Window);
    run(&mut p, "color 1 1 0 0");
    run(&mut p, "color2 1 0 0 1");
    let planet = |c: [u8; 3]| c[0] > 180 && u32::from(c[0]) > 2 * u32::from(c[1]);
    let moon = |c: [u8; 3]| c[2] > 150 && c[2] > c[0].saturating_add(30) && c[0] > 90 && c[1] > 90 && c[1] < 200;
    let planet_area = [900, 100, 1850, 800];
    let moon_area = [200, 600, 600, 950];
    let centred = first_frame(&device, &queue, &p, 1.0);
    run(&mut p, "viewer 1 4 1.3 0.5");
    let moved = first_frame(&device, &queue, &p, 1.0);
    let (p0, n0) = centroid_x(&centred, planet_area, planet);
    let (p1, n1) = centroid_x(&moved, planet_area, planet);
    let (m0, k0) = centroid_x(&centred, moon_area, moon);
    let (m1, k1) = centroid_x(&moved, moon_area, moon);
    assert!(n0 > 2000 && n1 > 2000 && k0 > 300 && k1 > 300, "planet {n0}/{n1} px, moon {k0}/{k1} px");
    let (far, near) = ((p1 - p0) / px_per_m, (m1 - m0) / px_per_m);
    // Something z metres behind the wall moves offset * z / (distance + z) on the wall.
    let expect = |z: f32| 0.5 * z / (4.0 + z);
    assert!(far > 0.0 && near > 0.0, "both follow the viewer: planet {far} m, moon {near} m");
    assert!(far > 1.8 * near, "the planet ({far} m) moves more than the moon ({near} m)");
    assert!((far - expect(27.5)).abs() < 0.3 * expect(27.5), "planet moved {far} m");
    assert!((near - expect(1.75)).abs() < 0.35 * expect(1.75), "moon moved {near} m");

    // Tunnel: the bright far end moves with the viewer, the hole's lip (on the wall) stays.
    let mut p = scene_project(ScenePreset::Tunnel);
    run(&mut p, "color 1 1 0 0");
    run(&mut p, "color2 1 0 0 1");
    let white = |c: [u8; 3]| c.iter().all(|v| *v >= 245);
    // The lip is a ring 0.46 x 1.8 m in radius around the centre of the wall.
    let hole = 0.46 * 1.8 * px_per_m;
    let lip = |x: f32, y: f32, c: [u8; 3]| {
        let r = (x - W as f32 / 2.0).hypot(y - H as f32 / 2.0);
        (r - hole).abs() < 12.0 && (200..245).contains(&c[0]) && (200..245).contains(&c[1]) && c[2] >= 245
    };
    let all = [0, 0, W, H];
    let centred = first_frame(&device, &queue, &p, 1.0);
    run(&mut p, "viewer 1 4 1.3 0.3");
    let moved = first_frame(&device, &queue, &p, 1.0);
    let (e0, n0) = centroid_x(&centred, all, white);
    let (e1, n1) = centroid_x(&moved, all, white);
    assert!(n0 > 100 && n1 > 100, "far end {n0}/{n1} px");
    let end = (e1 - e0) / px_per_m;
    let len = 22.0; // tunnel length at depth 0.5
    assert!((end - 0.3 * len / (4.0 + len)).abs() < 0.06, "the far end moved {end} m");
    let (l0, k0) = centroid_x_at(&centred, all, lip);
    let (l1, k1) = centroid_x_at(&moved, all, lip);
    assert!(k0 > 1000 && k1 > 1000, "lip {k0}/{k1} px");
    assert!((l1 - l0).abs() < 4.0, "the lip is on the wall and stays put: moved {} px", l1 - l0);

    // Cubes float in front of the wall: they slide against the viewer.
    let mut p = scene_project(ScenePreset::Cubes);
    run(&mut p, "color 1 1 0 0");
    let cube = |c: [u8; 3]| c[0] > 120 && u32::from(c[0]) > 2 * u32::from(c[1]) + 20;
    let centred = first_frame(&device, &queue, &p, 1.0);
    run(&mut p, "viewer 1 4 1.3 0.5");
    let moved = first_frame(&device, &queue, &p, 1.0);
    let (c0, n0) = centroid_x(&centred, all, cube);
    let (c1, n1) = centroid_x(&moved, all, cube);
    assert!(n0 > 2000 && n1 > 2000, "cubes {n0}/{n1} px");
    assert!(c1 < c0 - 20.0, "the cubes moved against the viewer: {} px", c1 - c0);
}

/// A mask listed first is still drawn last: pure black over the content, whatever its opacity.
#[test]
fn a_mask_is_black_over_content_even_when_listed_first() {
    let Some((device, queue)) = gpu() else { return };
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    let small = [Vec2::new(0.4, 0.4), Vec2::new(0.6, 0.4), Vec2::new(0.6, 0.6), Vec2::new(0.4, 0.6)];
    p.projectors[0].surfaces[0].shape = Shape::Quad { corners: small };
    p.projectors[0].surfaces[0].role = Role::Mask;
    p.projectors[0].surfaces[0].opacity = 0.0;
    p.projectors[0].surfaces[0].source.pattern = Pattern::Solid;
    p.projectors[0].surfaces[0].source.color_a = [1.0, 0.0, 0.0];
    let wall = p.add_quad(pid, "Wall", [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]).unwrap();
    {
        let s = p.surface_mut(wall).unwrap();
        s.source.pattern = Pattern::Solid;
        s.source.color_a = [1.0, 1.0, 1.0];
    }
    let mut engine = Engine::new(&device);
    let rgba = render(&mut engine, &device, &queue, &p, 0.0);
    assert_eq!(pixel(&rgba, W / 2, H / 2), [0, 0, 0], "inside the mask");
    assert_eq!(pixel(&rgba, W / 5, H / 2), [255, 255, 255], "outside the mask");
    save(&device, &queue, &engine, "mask.png");

    // A scene under the mask is masked too; a hidden mask lets the light through.
    run(&mut p, &format!("source {wall} scene room"));
    let rgba = render(&mut engine, &device, &queue, &p, 1.0);
    assert_eq!(pixel(&rgba, W / 2, H / 2), [0, 0, 0]);
    run(&mut p, "hide 1");
    run(&mut p, &format!("source {wall} pattern"));
    let rgba = render(&mut engine, &device, &queue, &p, 2.0);
    assert_eq!(pixel(&rgba, W / 2, H / 2), [255, 255, 255], "a hidden mask masks nothing");
    run(&mut p, "show 1");
    run(&mut p, "role 1 content");
    run(&mut p, "opacity 1 1");
    let rgba = render(&mut engine, &device, &queue, &p, 3.0);
    assert_eq!(pixel(&rgba, W / 2, H / 2), [255, 255, 255], "as content listed first, the wall covers it");
    run(&mut p, &format!("hide {wall}"));
    let rgba = render(&mut engine, &device, &queue, &p, 3.0);
    assert_eq!(pixel(&rgba, W / 2, H / 2), [255, 0, 0], "and it shows its own colour");
}

#[test]
fn react_to_movement_still_drives_a_scene() {
    let Some((device, queue)) = gpu() else { return };
    let mut p = scene_project(ScenePreset::Room);
    let sid = p.projectors[0].surfaces[0].id;
    p.surface_mut(sid).unwrap().react = Some(React { target: ReactTarget::Brightness, rest: 0.2, ..React::default() });
    let mut engine = Engine::new(&device);
    let still = mean_luma(&render(&mut engine, &device, &queue, &p, 1.0));
    engine.live.movement.insert(sid, 1.0);
    let moving = mean_luma(&render(&mut engine, &device, &queue, &p, 1.0));
    assert!(moving > 2.0 * still, "movement brightens the scene: {still} -> {moving}");

    // Speed: standing still at rest level 0 freezes the scene; movement runs it again.
    p.surface_mut(sid).unwrap().react = Some(React { target: ReactTarget::Speed, rest: 0.0, ..React::default() });
    let mut engine = Engine::new(&device);
    let a = render(&mut engine, &device, &queue, &p, 1.0);
    let b = render(&mut engine, &device, &queue, &p, 2.0);
    assert!(a == b, "no movement: the scene stands still");
    engine.live.movement.insert(sid, 1.0);
    let c = render(&mut engine, &device, &queue, &p, 3.0);
    assert!(b != c, "movement makes it run again");

    // Size: the depth follows the movement (no movement at rest 0: a flat room).
    p.surface_mut(sid).unwrap().react = Some(React { target: ReactTarget::Size, rest: 0.0, ..React::default() });
    let mut engine = Engine::new(&device);
    let flat = render(&mut engine, &device, &queue, &p, 1.0);
    engine.live.movement.insert(sid, 1.0);
    let deep = render(&mut engine, &device, &queue, &p, 1.0);
    assert!(flat != deep, "movement changes the depth");
}

/// The scene clock advances by the speed, so a speed change continues from where the scene was
/// instead of jumping to `time * speed`.
#[test]
fn changing_the_speed_does_not_make_a_scene_jump() {
    let Some((device, queue)) = gpu() else { return };
    let mut p = scene_project(ScenePreset::Tunnel);
    let mut engine = Engine::new(&device);
    let before = render(&mut engine, &device, &queue, &p, 4.0);
    run(&mut p, "speed 1 3");
    let after = render(&mut engine, &device, &queue, &p, 4.0);
    assert!(before == after, "same moment, new speed: no jump");
    let later = render(&mut engine, &device, &queue, &p, 4.5);
    assert!(after != later);
}
