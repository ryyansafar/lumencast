//! Headless screenshots of the editor UI for design review.
//!
//! Run with: `LUMENCAST_UI_SNAPSHOTS=1 cargo test -p lumencast-app ui_snapshots -- --nocapture`
//! Writes PNGs to `design/screenshots/`. Without the env var the test returns immediately,
//! so normal `cargo test` stays fast and works on CI without a GPU.

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::Harness;
use glam::Vec2;
use lumencast_core::{sample, OutputTarget};

use crate::app::App;
use crate::menubar::MenuStyle;
use crate::state::{Tool, View};
use crate::ui_harness::*;

fn enabled() -> bool {
    std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() == Ok("1")
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    std::fs::create_dir_all(&dir).expect("could not create design/screenshots");
    dir
}

/// A 1280x720 test poster (colour bands and a white frame) in a temp folder.
fn poster() -> PathBuf {
    let path = std::env::temp_dir().join(format!("lumencast-snapshot-poster-{}.png", std::process::id()));
    let img = image::RgbaImage::from_fn(1280, 720, |x, y| {
        let edge = x < 24 || y < 24 || x >= 1256 || y >= 696;
        let band = [[255, 94, 58], [255, 204, 0], [52, 199, 89], [10, 132, 255], [175, 82, 222]][(x / 256) as usize];
        if edge {
            image::Rgba([255, 255, 255, 255])
        } else {
            image::Rgba([band[0], band[1], band[2], 255])
        }
    });
    img.save(&path).expect("write the test poster");
    path
}

/// Saves what the edited projector shows (guides included) as `name`.
fn save_projector(h: &Harness<'static, App>, name: &str) {
    let app = h.state();
    let out = app.engine.output(app.st.projector).expect("rendered");
    let path = out_dir().join(name);
    lumencast_render::snapshot::save_png(&app.rs.device, &app.rs.queue, out, &path).unwrap();
    println!("wrote {} ({}x{})", path.display(), out.size[0], out.size[1]);
}

/// Presses at `from` and moves to `to` without letting go (a drag in progress).
fn hold_drag(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2) {
    let button = egui::PointerButton::Primary;
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button, pressed: true, modifiers: egui::Modifiers::NONE });
    for t in [0.25, 0.5, 0.75, 1.0] {
        h.event(egui::Event::PointerMoved(from + (to - from) * t));
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn raster_pos(h: &Harness<'static, App>, p: Vec2) -> egui::Pos2 {
    let raster = h.state().raster.expect("the map shows the raster");
    raster.min + egui::vec2(p.x, p.y) * raster.size()
}

fn save(h: &mut Harness<'static, App>, name: &str) {
    let img = h.render().unwrap_or_else(|e| panic!("rendering {name} failed: {e}"));
    let path = out_dir().join(name);
    img.save(&path).unwrap_or_else(|e| panic!("saving {} failed: {e}", path.display()));
    println!("wrote {} ({}x{})", path.display(), img.width(), img.height());
}

/// The editor with the "Boxes and wall" sample open, its wall selected.
fn sample_harness(advanced: bool) -> Harness<'static, App> {
    let mut h = harness(advanced, false);
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(&mut h);
    h
}

/// Adds a second projector, selects it and draws a pentagon-shaped surface on it.
fn add_second_projector_with_polygon(h: &mut Harness<'static, App>) {
    let app = h.state_mut();
    app.st.checkpoint();
    let id = app.st.project.add_projector();
    app.st.select_projector(id);
    let points = vec![
        Vec2::new(0.30, 0.30),
        Vec2::new(0.62, 0.22),
        Vec2::new(0.74, 0.52),
        Vec2::new(0.55, 0.78),
        Vec2::new(0.28, 0.66),
    ];
    let surface = app.st.project.add_polygon(id, "Backdrop arch", points).expect("add_polygon failed");
    app.st.selection.set([surface]);
}

#[test]
fn ui_snapshots() {
    if !enabled() {
        println!("LUMENCAST_UI_SNAPSHOTS is not set — skipping (this test needs a GPU)");
        return;
    }

    // 1 and 2. Map view, Simple and Advanced. The stability rule: every control of the Simple
    //    screenshot is at the same place in the Advanced one, and the stage did not move.
    let simple = {
        let mut h = sample_harness(false);
        h.run_steps(5);
        save(&mut h, "01_default.png");
        (widget_rects(&h), h.state().raster)
    };
    {
        let mut h = sample_harness(true);
        h.run_steps(5);
        save(&mut h, "02_advanced.png");
        let advanced = widget_rects(&h);
        assert_eq!(simple.1, h.state().raster, "the stage moved when Advanced was turned on");
        for (label, rect) in &simple.0 {
            assert!(
                advanced.iter().any(|(l, r)| l == label && (r.min - rect.min).length() < 0.5),
                "'{label}' at {rect:?} moved when Advanced was turned on"
            );
        }
    }

    // 3. Two projectors, the second one selected with a polygon surface.
    {
        let mut h = sample_harness(false);
        add_second_projector_with_polygon(&mut h);
        close_output_windows(&mut h);
        h.run_steps(6);
        save(&mut h, "03_two_projectors.png");
    }

    // 4. The 3D room with two projectors, nothing selected: the projector's placement.
    {
        let mut h = sample_harness(false);
        add_second_projector_with_polygon(&mut h);
        h.state_mut().st.view = View::Room;
        h.state_mut().st.selection.clear();
        close_output_windows(&mut h);
        h.run_steps(6);
        save(&mut h, "04_room.png");
    }

    // 5. Pen tool with three points placed on the canvas.
    {
        let mut h = sample_harness(false);
        h.run_steps(2);
        h.state_mut().st.tool = Tool::Pen;
        for pos in [egui::pos2(650.0, 400.0), egui::pos2(880.0, 380.0), egui::pos2(760.0, 560.0)] {
            click(&h, pos);
            h.run_steps(3);
        }
        h.run_steps(2);
        save(&mut h, "05_pen_tool.png");
    }

    // 6. A new project: one projector, no surfaces — the empty raster.
    {
        let mut h = harness(false, false);
        h.state_mut().new_project();
        close_output_windows(&mut h);
        h.run_steps(6);
        save(&mut h, "06_empty_projector.png");
    }

    // 7. A projector sent to a display that is not connected: Missing chip and the bar.
    {
        let mut h = sample_harness(false);
        h.state_mut().st.project.projectors[0].target = OutputTarget::Display { name: "Panasonic PT-RZ".into() };
        h.run_steps(5);
        save(&mut h, "07_missing_display.png");
    }

    // 8. Look section with Source = Camera and React to movement on, before camera access was
    //    asked for (the surface shows the dim test card until the camera runs).
    {
        let mut h = sample_harness(true);
        command(&mut h, "source 1 camera");
        command(&mut h, "react 1 on brightness");
        h.run_steps(5);
        save(&mut h, "08_look_camera.png");
    }

    // 9. Look section with Source = Image: the picture is warped onto the surface.
    {
        let mut h = sample_harness(false);
        let file = poster();
        command(&mut h, &format!("source 1 image {}", file.display()));
        h.run_steps(5);
        save(&mut h, "09_look_image.png");
        std::fs::remove_file(file).ok();
    }

    // 10. Show (locked), one projector live on the EPSON and one in a preview window.
    {
        let mut h = sample_harness(false);
        add_second_projector_with_polygon(&mut h);
        h.state_mut().st.project.projectors[0].target = OutputTarget::Display { name: "EPSON PJ".into() };
        close_output_windows(&mut h);
        h.state_mut().enter_show(0.0);
        h.run_steps(6);
        save(&mut h, "10_show_locked.png");
    }

    // 11. Blackout on, in Map view.
    {
        let mut h = sample_harness(false);
        h.state_mut().toggle_blackout();
        h.run_steps(5);
        save(&mut h, "11_blackout.png");
    }

    // 12. First run: where should the light go?
    {
        let mut h = harness(false, true);
        h.run_steps(4);
        save(&mut h, "12_first_run.png");
    }

    // 14. What the projector shows while a corner is edited: the guides over the content (the
    //     mouse on the bottom-right handle), as a PNG of the projector output itself.
    {
        let mut h = sample_harness(false);
        h.state_mut().st.select_surface(Some(1));
        h.run_steps(2);
        let corner = h.state().st.project.surface(1).unwrap().shape.points()[2];
        let raster = h.state().raster.expect("the map shows the raster");
        h.event(egui::Event::PointerMoved(raster.min + egui::vec2(corner.x, corner.y) * raster.size()));
        h.run_steps(3);
        save(&mut h, "14_map_guides_editor.png");
        let app = h.state();
        let out = app.engine.output(app.st.projector).expect("rendered");
        let path = out_dir().join("14_projector_guides.png");
        lumencast_render::snapshot::save_png(&app.rs.device, &app.rs.queue, out, &path).unwrap();
        println!("wrote {} ({}x{})", path.display(), out.size[0], out.size[1]);
    }

    // 15. "Allow camera" was pressed but macOS showed no prompt: the Look section says what to do.
    {
        let mut h = sample_harness(true);
        command(&mut h, "source 1 camera");
        let cameras = crate::cameras::Cameras::offline(lumencast_camera::Permission::NotAsked).with_failed_request();
        h.state_mut().cameras = cameras;
        h.run_steps(5);
        save(&mut h, "15_camera_no_prompt.png");
    }

    // 16. Right-click on a surface: the surface menu beside the pointer, shortcuts on the right.
    {
        let mut h = sample_harness(false);
        h.run_steps(3);
        let c = h.state().st.project.surface(2).unwrap().shape.centroid();
        let raster = h.state().raster.expect("the map shows the raster");
        let pos = raster.min + egui::vec2(c.x, c.y) * raster.size();
        h.event(egui::Event::PointerMoved(pos));
        for pressed in [true, false] {
            let button = egui::PointerButton::Secondary;
            h.event(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run_steps(6);
        save(&mut h, "16_context_menu.png");
    }

    // 17. Three surfaces selected (Cmd+A): every outline highlighted, Look edits all three.
    {
        let mut h = sample_harness(false);
        h.state_mut().st.select_all();
        h.run_steps(5);
        save(&mut h, "17_three_selected.png");
    }

    // 13. The output popover of a projector on a display that is not connected.
    {
        let mut h = sample_harness(false);
        h.state_mut().st.project.projectors[0].target = OutputTarget::Display { name: "EPSON PJ".into() };
        h.state_mut().out.displays.truncate(1);
        h.run_steps(3);
        h.state_mut().ui.chip_popover = Some(1);
        h.run_steps(4);
        save(&mut h, "13_output_popover.png");
    }

    // 18. Look with Source = Scene: the left panel scrolled down to the Viewer block.
    {
        let mut h = sample_harness(false);
        command(&mut h, "source 1 scene window");
        command(&mut h, "size 1 3 1.7");
        h.run_steps(3);
        h.event(egui::Event::PointerMoved(egui::pos2(150.0, 700.0)));
        for _ in 0..8 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -150.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(2);
        }
        h.run_steps(6);
        save(&mut h, "18_look_scene.png");
    }

    // 19. A mask over the box in front of the wall (selected), the wall showing a scene.
    {
        let mut h = sample_harness(false);
        command(&mut h, "source 1 scene tunnel");
        command(&mut h, "role 2 mask");
        h.state_mut().st.select_surface(Some(2));
        h.run_steps(5);
        save(&mut h, "19_canvas_mask.png");
    }

    // 20 and 21. The 3D room with the viewer of the wall's scene, then seen from that viewer.
    {
        let mut h = sample_harness(false);
        command(&mut h, "source 1 scene window");
        h.state_mut().st.view = View::Room;
        h.state_mut().st.selection.clear();
        h.run_steps(6);
        save(&mut h, "20_room_viewer.png");
        h.state_mut().room.from_viewer = true;
        h.run_steps(6);
        save(&mut h, "21_room_from_viewer.png");
    }

    // 22. The Keyboard shortcuts overlay (?).
    {
        let mut h = sample_harness(false);
        h.state_mut().ui.shortcuts_open = true;
        h.run_steps(5);
        save(&mut h, "22_shortcuts_overlay.png");
    }

    // 23. The projector while a corner is dragged: full crosshair, the ring, the two edges at the
    //     corner thickened and the X / Y readout in projector pixels.
    {
        let mut h = sample_harness(false);
        h.state_mut().st.select_surface(Some(1));
        h.run_steps(2);
        let corner = h.state().st.project.surface(1).unwrap().shape.points()[2];
        let from = raster_pos(&h, corner);
        hold_drag(&mut h, from, from + egui::vec2(30.0, 16.0));
        save(&mut h, "23_corner_drag_editor.png");
        save_projector(&h, "23_projector_corner_drag.png");
    }

    // 24. The projector while a whole surface is dragged: the 18 % tint and the centre crosshair.
    {
        let mut h = sample_harness(false);
        h.state_mut().st.select_surface(Some(2));
        h.run_steps(2);
        let c = h.state().st.project.surface(2).unwrap().shape.centroid();
        let from = raster_pos(&h, c);
        hold_drag(&mut h, from, from + egui::vec2(-40.0, -20.0));
        save_projector(&h, "24_projector_surface_drag.png");
    }

    // 25. Dragging the right edge of the wall by its middle handle (editor and projector).
    {
        let mut h = sample_harness(false);
        h.state_mut().st.select_surface(Some(1));
        h.run_steps(2);
        let pts = h.state().st.project.surface(1).unwrap().shape.points().to_vec();
        let from = raster_pos(&h, (pts[1] + pts[2]) / 2.0);
        hold_drag(&mut h, from, from + egui::vec2(36.0, 0.0));
        save(&mut h, "25_edge_drag.png");
        save_projector(&h, "25_projector_edge_drag.png");
    }

    // 26. The transform box around a multi-selection (canvas only).
    {
        let mut h = sample_harness(false);
        h.state_mut().st.selection.set([2, 3]);
        h.run_steps(5);
        save(&mut h, "26_transform_box.png");
    }

    // 27. The Windows / Linux layout: the menu bar at the top left, Edit open.
    {
        let mut h = sample_harness(false);
        h.state_mut().menu_style = MenuStyle::InWindow;
        h.run_steps(3);
        let edit = widget_rects(&h).into_iter().find(|(l, r)| l == "Edit" && r.top() < 48.0).map(|(_, r)| r);
        if let Some(r) = edit {
            click(&h, r.center());
        }
        h.run_steps(4);
        save(&mut h, "27_menu_bar_windows_linux.png");
    }

    // 28. The Windows / Linux Surface menu with a mask selected: New Mask (M), Make Normal Surface.
    {
        let mut h = sample_harness(false);
        h.state_mut().menu_style = MenuStyle::InWindow;
        command(&mut h, "role 2 mask");
        h.state_mut().st.select_surface(Some(2));
        h.run_steps(3);
        let surface = widget_rects(&h).into_iter().find(|(l, r)| l == "Surface" && r.top() < 48.0).map(|(_, r)| r);
        if let Some(r) = surface {
            click(&h, r.center());
        }
        h.run_steps(4);
        save(&mut h, "28_surface_menu_mask.png");
    }

    // Each scene as the projector shows it, on a full-raster wall 3.2 x 1.8 m.
    {
        let dir = out_dir().join("scenes");
        std::fs::create_dir_all(&dir).expect("could not create design/screenshots/scenes");
        let mut h = harness(false, false);
        h.state_mut().open_sample(sample::one_wall(), None, false);
        close_output_windows(&mut h);
        command(&mut h, "points 1 0 0 1 0 1 1 0 1");
        command(&mut h, "size 1 3.2 1.8");
        for preset in lumencast_core::ScenePreset::ALL {
            command(&mut h, &format!("source 1 scene {}", preset.key()));
            h.run_steps(3);
            let app = h.state();
            let out = app.engine.clean_output(app.st.projector).expect("rendered");
            let path = dir.join(format!("{}.png", preset.key()));
            lumencast_render::snapshot::save_png(&app.rs.device, &app.rs.queue, out, &path).unwrap();
            println!("wrote {}", path.display());
        }
    }
}
