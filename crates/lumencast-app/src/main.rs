//! lumencast editor: draw surfaces on the projector image, choose what each one shows, and send
//! the result to a real projector, a preview window, or a 3D practice room.

mod actions;
mod actions_run;
mod activity;
mod app;
mod autosave;
mod background;
mod bars;
mod bottombar;
mod calib_wizard;
mod camera_align;
mod camera_align_ui;
mod camera_light;
mod camera_touch;
mod camera_wizard;
mod camera_wizard_ui;
mod cameras;
mod cameras_panel;
mod canvas;
mod canvas_handles;
mod canvas_paint;
mod canvas_tools;
mod console;
mod control;
mod cues;
mod cues_panel;
mod cues_show;
mod draw_camera_ui;
mod dropfiles;
mod edit;
mod edit_shape;
mod events_out;
mod events_ui;
mod first_run;
mod guide_fx;
mod guides;
mod health;
mod help;
mod hint;
mod icons;
mod job_thread;
mod keys;
mod left_panel;
mod look;
mod mask_worker;
mod masks;
mod menu_items;
mod menubar;
mod menus;
mod midi;
#[cfg(target_os = "macos")]
mod native_menu;
mod output;
mod output_popover;
mod outputs_strip;
mod people;
mod people_live;
mod people_mask_live;
mod people_mask_status;
mod people_mask_ui;
mod people_ui;
mod phone;
mod phone_camera;
mod phone_camera_live;
mod phone_cert;
mod prefs;
mod project_io;
mod projection_live;
mod remote;
mod remote_ui;
mod room;
mod room_panel;
mod room_people;
mod room_viewer;
mod scene_ui;
mod selection;
mod shadow_outline_live;
mod shadow_outline_ui;
mod shortcuts;
mod show_view;
mod soft_edges_ui;
mod source_ui;
mod space_panel;
mod space_ui;
mod stage;
mod state;
mod tap_source;
mod testcard;
mod textures;
mod theme;
mod toasts;
mod topbar;
mod transform;
mod video_ui;
mod widgets;
mod windows;

#[cfg(test)]
mod phone_camera_tests;
#[cfg(test)]
mod scene_mask_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_background;
#[cfg(test)]
mod ui_camera_loss;
#[cfg(test)]
mod ui_checks;
#[cfg(test)]
mod ui_cues;
#[cfg(test)]
mod ui_guides;
#[cfg(test)]
mod ui_harness;
#[cfg(test)]
mod ui_masks;
#[cfg(test)]
mod ui_menus;
#[cfg(test)]
mod ui_people;
#[cfg(test)]
mod ui_people_mask;
#[cfg(test)]
mod ui_phone_camera;
#[cfg(test)]
mod ui_projection;
#[cfg(test)]
mod ui_selection;
#[cfg(test)]
mod ui_shadow_outline;
#[cfg(test)]
mod ui_snapshots;
#[cfg(test)]
mod ui_soft_edges;
#[cfg(test)]
mod ui_space;
#[cfg(test)]
mod ui_status;
#[cfg(test)]
mod ui_touch;

use std::path::PathBuf;

use eframe::egui;

use app::{App, Launch};
use control::Control;
use prefs::Prefs;

fn main() -> eframe::Result {
    let data_dir = prefs::data_dir();
    help::start_logging(&data_dir);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_path = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from);
    let prefs = Prefs::load(&data_dir);
    // No file argument: open the last project; with no last project either, ask the first-run
    // question (unless an untitled project is waiting to be recovered).
    let recent = arg_path.is_none().then(|| prefs.recent_project()).flatten();
    let first_run = arg_path.is_none() && recent.is_none() && autosave::find_recovery(None, &data_dir).is_none();
    let launch = Launch {
        path: arg_path.or(recent),
        room: args.iter().any(|a| a == "--room"),
        advanced: args.iter().any(|a| a == "--advanced").then_some(true),
        data_dir,
        first_run,
    };
    let with_control = !args.iter().any(|a| a == "--no-control");
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: editor_viewport(&lumencast_render::displays::list()),
        ..Default::default()
    };
    eframe::run_native(
        "lumencast",
        options,
        Box::new(move |cc| {
            let rs = cc.wgpu_render_state.clone().ok_or("this computer's graphics driver does not support wgpu")?;
            let mut app = App::new(&cc.egui_ctx, rs, launch);
            #[cfg(target_os = "macos")]
            app.install_native_menu();
            if with_control {
                app.control = Some(Control::start(cc.egui_ctx.clone()));
            }
            Ok(Box::new(app))
        }),
    )
}

/// The editor window always opens on the main display (the laptop screen), never on whichever
/// screen macOS picks, which is often the projector.
fn editor_viewport(displays: &[lumencast_render::displays::Display]) -> egui::ViewportBuilder {
    const WANTED: [f32; 2] = [1440.0, 900.0];
    let builder = egui::ViewportBuilder::default().with_title("Lumencast").with_min_inner_size([1280.0, 720.0]);
    let Some(main) = displays.iter().find(|d| d.primary).or(displays.first()) else {
        return builder.with_inner_size(WANTED);
    };
    let (w, h) = (main.width as f32, main.height as f32);
    let size = [WANTED[0].min(w - 40.0).max(640.0), WANTED[1].min(h - 80.0).max(480.0)];
    let pos = [main.x as f32 + (w - size[0]) / 2.0, main.y as f32 + ((h - size[1]) / 2.0).max(30.0)];
    builder.with_inner_size(size).with_position(pos)
}
