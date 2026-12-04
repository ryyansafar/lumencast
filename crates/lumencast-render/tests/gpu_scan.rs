//! A venue scan in the 3D room: the generated GLB fixture is loaded, aligned with clicks on
//! its floor and wall, drawn, and clicked on. Skipped (with a note) when no GPU is available.

use glam::Vec3;
use lumencast_core::space::{world_from_room, ScanAlign, ScanRef};
use lumencast_core::Project;
use lumencast_render::scan_fixture::{room_point, write_room_glb, POSTER};
use lumencast_render::{snapshot, Engine};

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    match snapshot::headless_device() {
        Ok((_i, _a, device, queue)) => Some((device, queue)),
        Err(e) => {
            eprintln!("no GPU available ({e}); skipping");
            None
        }
    }
}

/// A project whose space holds the fixture, aligned by three floor clicks and two along the
/// bottom of the main wall (made in the file's own coordinates, right end first).
fn aligned_project(path: &std::path::Path) -> Project {
    let mut p = Project::default();
    let floor = [Vec3::new(0.6, 0.0, 0.8), Vec3::new(3.1, 0.0, 1.1), Vec3::new(1.7, 0.0, 2.6)].map(room_point);
    let wall = [Vec3::new(3.5, 0.0, 0.0), Vec3::new(0.4, 0.0, 0.0)].map(room_point);
    let mut scan = ScanRef { align: Some(ScanAlign { floor, wall }), ..ScanRef::new(path.display().to_string()) };
    assert!(scan.update_transform(room_point(Vec3::new(2.0, 1.2, 1.5))));
    p.space.scan = Some(scan);
    p
}

#[test]
fn an_aligned_scan_is_drawn_and_clicks_land_on_it() {
    let Some((device, queue)) = gpu() else { return };
    let path = std::env::temp_dir().join(format!("lumencast-gpu-scan-{}.glb", std::process::id()));
    write_room_glb(&path).unwrap();
    let project = aligned_project(&path);
    let mut engine = Engine::new(&device);
    engine.set_blocking_loads(true);
    engine.playground.target.resize(&device, [640, 360]);
    engine.render(&device, &queue, &project, 0.0, true);
    let pg = &engine.playground;
    let scan = pg.scan().unwrap_or_else(|| panic!("not loaded: {}", pg.scan_status));
    assert!(pg.scan_status.contains("1 texture"), "{}", pg.scan_status);
    assert!(pg.scan_visible() && !scan.is_points());

    // A click straight down onto the floor, and one onto the poster on the main wall.
    let floor = world_from_room(Vec3::new(2.0, 0.0, 1.5));
    let hit = pg.hit_scan(floor + Vec3::new(0.0, 3.0, 0.4), Vec3::new(0.0, -3.0, -0.4).normalize()).unwrap();
    assert!(hit.world.distance(floor) < 2e-3, "{} vs {floor}", hit.world);
    assert!(hit.normal.distance(Vec3::Y) < 1e-3, "the floor faces up: {}", hit.normal);
    let poster = world_from_room(Vec3::new(0.5 * (POSTER[0] + POSTER[2]), 1.4, 0.0));
    let on_wall = pg.hit(poster + Vec3::new(0.3, 0.1, 3.0), -Vec3::new(0.3, 0.1, 3.0).normalize()).unwrap();
    assert!((on_wall.z - (poster.z + 0.01)).abs() < 2e-3, "the poster is 1 cm off the wall: {on_wall}");
    let (on_plane, normal) = pg.scan_plane(&hit, 0.5).expect("the floor is flat");
    assert!(normal.distance(Vec3::Y) < 1e-3 && on_plane.y.abs() < 1e-3, "{on_plane} {normal}");

    // Drawn: most of the view is scan, not the dark background.
    let rgba = snapshot::read_rgba(&device, &queue, &engine.playground.target).unwrap();
    let lit = rgba.as_chunks::<4>().0.iter().filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 40).count();
    assert!(lit * 4 > rgba.len() / 4, "only {lit} of {} pixels show the scan", rgba.len() / 4);
    if let Ok(dir) = std::env::var("LUMENCAST_SNAPSHOT_DIR") {
        let out = std::path::Path::new(&dir).join("scan_room.png");
        snapshot::save_png(&device, &queue, &engine.playground.target, &out).unwrap();
    }

    // Hidden: the practice room is back, and clicks land on it instead.
    engine.playground.show_scan = false;
    assert!(!engine.playground.scan_visible());
    std::fs::remove_file(path).ok();
}

#[test]
fn a_missing_scan_says_so_and_leaves_the_practice_room() {
    let Some((device, queue)) = gpu() else { return };
    let mut project = Project::default();
    project.space.scan = Some(ScanRef::new("/nowhere/room.glb".into()));
    let mut engine = Engine::new(&device);
    engine.set_blocking_loads(true);
    engine.render(&device, &queue, &project, 0.0, true);
    assert!(engine.playground.scan_status.starts_with("Could not load the scan"), "{}", engine.playground.scan_status);
    assert!(!engine.playground.scan_visible());
    let hit = engine.playground.hit(Vec3::new(0.0, 1.5, 0.0), Vec3::NEG_Z).unwrap();
    assert!((hit.z + 3.0).abs() < 1e-3, "the practice room's back wall: {hit}");
}
