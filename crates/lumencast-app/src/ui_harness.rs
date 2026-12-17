//! Shared set-up for the headless UI tests (`ui_snapshots`, `ui_checks`): the whole editor in an
//! egui_kittest harness at 1440 × 900, with fixed displays, no cameras and a temp data folder.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui;
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use lumencast_render::displays::Display;

use crate::app::{App, Launch};

pub const WIDTH: f32 = 1440.0;
pub const HEIGHT: f32 = 900.0;
pub const PPP: f32 = 2.0;

/// True if this machine has a GPU the harness can render with.
pub fn gpu_available() -> bool {
    lumencast_render::snapshot::headless_device().is_ok()
}

/// A fresh, empty data folder so tests never read or write the real preferences.
pub fn temp_data_dir() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lumencast-ui-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp data dir");
    dir
}

/// The laptop screen and one projector, the same on every machine.
pub fn fake_displays() -> Vec<Display> {
    vec![
        Display { name: "Built-in Display".into(), x: 0, y: 0, width: 1512, height: 982, scale: 2.0, primary: true },
        Display { name: "EPSON PJ".into(), x: 1512, y: 0, width: 1920, height: 1200, scale: 1.0, primary: false },
    ]
}

/// On a real desktop the projector outputs are separate OS windows; egui's test context would
/// embed them inside the main window. Turn embedding off so the screenshots show the editor
/// window as it really looks.
fn editor_context_setup(ctx: &egui::Context) {
    ctx.set_embed_viewports(false);
}

pub fn harness(advanced: bool, first_run: bool) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(WIDTH, HEIGHT))
        .with_pixels_per_point(PPP)
        .with_accessibility_check(false)
        .with_context_setup(editor_context_setup)
        .wgpu()
        .build_eframe(move |cc| {
            let rs = cc.wgpu_render_state.clone().expect("egui_kittest did not provide a wgpu render state");
            let launch =
                Launch { path: None, room: false, advanced: Some(advanced), data_dir: temp_data_dir(), first_run };
            let mut app = App::new(&cc.egui_ctx, rs, launch);
            // No real cameras in tests: the first-run state, before access was asked for.
            app.cameras = crate::cameras::Cameras::offline(lumencast_camera::Permission::NotAsked);
            app.engine.set_blocking_loads(true);
            app.out.displays = fake_displays();
            app.out.frozen = true;
            app.stats.frozen = true;
            app.output_windows = false;
            app
        })
}

/// The projector output windows are separate OS windows in the real app; mark preview windows
/// closed so the test context does not embed them (the stage still shows the same image).
pub fn close_output_windows(h: &mut Harness<'static, App>) {
    let app = h.state_mut();
    let ids: Vec<u32> = app.st.project.projectors.iter().map(|p| p.id).collect();
    for id in ids {
        app.out.closed.insert(id);
    }
}

/// Show asks `Save before going live?` for an untitled or changed project: answer
/// `Go live anyway` (call after pressing 3).
pub fn go_live_anyway(h: &mut Harness<'static, App>) {
    if h.state().show.save_prompt {
        h.get_by_label("Go live anyway").click();
        h.run_steps(2);
    }
}

/// Runs one line of the command language on the harness's project.
pub fn command(h: &mut Harness<'static, App>, line: &str) {
    let app = h.state_mut();
    lumencast_core::Command::parse(line).and_then(|c| c.apply(&mut app.st.project)).unwrap();
}

/// Sends one line through the control port's handler (as the CLI or an agent would) and
/// returns the reply.
pub fn control(h: &mut Harness<'static, App>, line: &str) -> String {
    use std::time::Duration;
    let (handler, rx) = lumencast_control::channel_handler(|| {}, Duration::from_secs(10));
    let owned = line.to_string();
    let client = std::thread::spawn(move || handler(&owned));
    let req = rx.recv_timeout(Duration::from_secs(5)).expect("the control request arrives");
    h.state_mut().handle_control(req);
    client.join().expect("the control client finishes")
}

/// Queues a mouse click (move + press + release) at a logical position.
pub fn click(h: &Harness<'static, App>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
}

/// Every labelled widget and where it is on screen.
pub fn widget_rects(h: &Harness<'static, App>) -> Vec<(String, egui::Rect)> {
    let by = By::new().predicate(|n| n.label().is_some_and(|l| !l.is_empty()));
    let mut out: Vec<(String, egui::Rect)> =
        h.query_all(by).map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect())).collect();
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.min.y.total_cmp(&b.1.min.y)));
    out
}
