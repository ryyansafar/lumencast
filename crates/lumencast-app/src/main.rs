//! lumencast editor: draw surfaces on the projector image, choose what each one shows, and send
//! the result to a real projector, a preview window, or a 3D practice room.

mod app;
mod autosave;
mod bars;
mod bottombar;
mod cameras;
mod canvas;
mod canvas_paint;
mod canvas_tools;
mod console;
mod control;
mod dropfiles;
mod edit;
mod edit_shape;
mod first_run;
mod guides;
mod health;
mod hint;
mod icons;
mod keys;
mod left_panel;
mod look;
mod masks;
mod menu_items;
mod menus;
mod output;
mod output_popover;
mod outputs_strip;
mod prefs;
mod project_io;
mod room;
mod room_panel;
mod room_viewer;
mod scene_ui;
mod selection;
mod show_view;
mod source_ui;
mod stage;
mod state;
mod testcard;
mod textures;
mod theme;
mod toasts;
mod topbar;
mod widgets;
mod windows;

#[cfg(test)]
mod scene_mask_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_checks;
#[cfg(test)]
mod ui_guides;
#[cfg(test)]
mod ui_harness;
#[cfg(test)]
mod ui_masks;
#[cfg(test)]
mod ui_selection;
#[cfg(test)]
mod ui_snapshots;

use std::path::PathBuf;

use eframe::egui;

use app::{App, Launch};
use control::Control;
use prefs::Prefs;

fn main() -> eframe::Result {
    env_logger::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_path = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from);
    let data_dir = prefs::data_dir();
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
