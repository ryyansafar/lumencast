//! Whole-editor checks of the projector guides (they need a GPU and skip without one): the
//! crosshair on the projector output sits exactly under the canvas handle the mouse is on, Tab
//! and the arrows move a point by whole projector pixels, and guides never reach Show,
//! Blackout or a snapshot that did not ask for them.

use std::time::Duration;

use eframe::egui::{self, Key, Modifiers};
use egui_kittest::Harness;
use lumencast_core::sample;
use lumencast_render::guides::{pixel_of, to_pixels};
use lumencast_render::snapshot;

use crate::app::App;
use crate::ui_harness::*;

fn key(h: &Harness<'static, App>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
}

fn editor() -> Harness<'static, App> {
    let mut h = harness(false, false);
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(&mut h);
    h.state_mut().st.select_surface(Some(1));
    h.run_steps(3);
    h
}

/// The projector's output as the projector shows it (guides included).
fn output(h: &Harness<'static, App>) -> ([u32; 2], Vec<u8>) {
    let app = h.state();
    let out = app.engine.output(app.st.projector).expect("rendered");
    (out.size, snapshot::read_rgba(&app.rs.device, &app.rs.queue, out).unwrap())
}

fn white_in_column(size: [u32; 2], rgba: &[u8], x: u32) -> usize {
    (0..size[1]).filter(|y| rgba[((y * size[0] + x) * 4) as usize..][..3].iter().all(|c| *c >= 250)).count()
}

#[test]
fn the_projector_crosshair_is_under_the_canvas_handle() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let corner = h.state().st.project.surface(1).unwrap().shape.points()[2];
    let raster = h.state().raster.expect("the map shows the raster");
    let handle = raster.min + egui::vec2(corner.x * raster.width(), corner.y * raster.height());
    h.event(egui::Event::PointerMoved(handle));
    h.run_steps(3);
    assert!(h.state().engine.has_guides(h.state().st.projector));
    let (size, rgba) = output(&h);
    let [x, y] = pixel_of(corner, size);
    let px = to_pixels(corner, size);
    assert!((x as f32 + 0.5 - px.x).abs() <= 1.0 && (y as f32 + 0.5 - px.y).abs() <= 1.0);
    // The core is a ruler: white with a short black tick every 16 px (a quarter of it dark).
    let tall = white_in_column(size, &rgba, x);
    assert!(tall * 10 >= size[1] as usize * 7, "column {x} is white almost top to bottom ({tall} px)");
    for off in [x - 3, x + 3] {
        assert!(white_in_column(size, &rgba, off) * 4 < size[1] as usize, "column {off} is not the crosshair");
    }
    let row = &rgba[(y * size[0] * 4) as usize..((y + 1) * size[0] * 4) as usize];
    let wide = row.chunks(4).filter(|p| p[..3].iter().all(|c| *c >= 250)).count();
    assert!(wide * 10 >= size[0] as usize * 7, "row {y} is white almost edge to edge ({wide} px)");

    // The canvas shows the image without the guides (it draws its own handles).
    let app = h.state();
    let clean = app.engine.clean_output(app.st.projector).unwrap();
    let clean = snapshot::read_rgba(&app.rs.device, &app.rs.queue, clean).unwrap();
    assert!(white_in_column(size, &clean, x) * 2 < size[1] as usize);
}

#[test]
fn tab_picks_a_point_and_arrows_move_it_by_one_projector_pixel() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let size = [h.state().st.current().width, h.state().st.current().height];
    let before = h.state().st.project.surface(1).unwrap().shape.points().to_vec();
    key(&h, Key::Tab, Modifiers::NONE);
    key(&h, Key::Tab, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().st.selected_point(), Some(1), "two Tabs pick the second corner");
    assert_eq!(h.ctx.memory(|m| m.focused()), None, "Tab did not move the keyboard focus to a button");
    key(&h, Key::ArrowRight, Modifiers::NONE);
    key(&h, Key::ArrowDown, Modifiers::SHIFT);
    h.run_steps(2);
    let after = h.state().st.project.surface(1).unwrap().shape.points().to_vec();
    let moved = to_pixels(after[1], size) - to_pixels(before[1], size);
    assert!((moved - glam::Vec2::new(1.0, 10.0)).length() < 1e-2, "moved by {moved:?} px");
    assert_eq!((after[0], after[2], after[3]), (before[0], before[2], before[3]), "only that corner moved");
    let (out, rgba) = output(&h);
    let [x, _] = pixel_of(after[1], out);
    assert!(white_in_column(out, &rgba, x) * 10 >= out[1] as usize * 7, "the crosshair followed the corner");
    key(&h, Key::Tab, Modifiers::SHIFT);
    h.run_steps(2);
    assert_eq!(h.state().st.selected_point(), Some(0), "Shift+Tab goes back");
}

#[test]
fn guides_never_show_in_show_or_blackout_and_stay_out_of_snapshots() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    key(&h, Key::Tab, Modifiers::NONE);
    h.run_steps(2);
    let pid = h.state().st.projector;
    assert!(h.state().engine.has_guides(pid), "on by default while editing");

    // A control snapshot leaves the guides out unless asked for them.
    let corner = h.state().st.project.surface(1).unwrap().shape.points()[0];
    let dir = temp_data_dir();
    let shot = |h: &mut Harness<'static, App>, extra: &str| {
        let path = dir.join(format!("shot{}.png", extra.trim()));
        let (handler, rx) = lumencast_control::channel_handler(|| {}, Duration::from_secs(10));
        let line = format!("snapshot {pid} {}{extra}", path.display());
        let client = std::thread::spawn(move || handler(&line));
        let req = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        h.state_mut().handle_control(req);
        assert!(client.join().unwrap().starts_with("saved snapshot"));
        let img = image::open(&path).unwrap().to_rgba8();
        let size = [img.width(), img.height()];
        white_in_column(size, img.as_raw(), pixel_of(corner, size)[0]) * 10 >= size[1] as usize * 7
    };
    assert!(!shot(&mut h, ""), "a plain snapshot has no crosshair");
    assert!(shot(&mut h, " guides"), "asked for, the snapshot keeps the guides");
    assert!(h.state().engine.has_guides(pid), "the projector got its guides back after the snapshot");

    key(&h, Key::G, Modifiers::NONE);
    h.run_steps(2);
    assert!(!h.state().st.guides && !h.state().engine.has_guides(pid), "G switches them off");
    key(&h, Key::G, Modifiers::NONE);
    h.run_steps(2);
    assert!(h.state().engine.has_guides(pid));

    h.state_mut().toggle_blackout();
    h.run_steps(2);
    assert!(!h.state().engine.has_guides(pid));
    let (_, rgba) = output(&h);
    assert!(rgba.chunks(4).all(|p| p[..3] == [0, 0, 0]), "blackout stays pure black");
    h.state_mut().toggle_blackout();
    h.state_mut().enter_show(0.0);
    h.run_steps(2);
    assert!(!h.state().engine.has_guides(pid), "never in Show");
    h.state_mut().unlock();
    h.state_mut().st.view = crate::state::View::Room;
    h.run_steps(2);
    assert!(h.state().engine.has_guides(pid), "the 3D room shows them on the walls");
}
