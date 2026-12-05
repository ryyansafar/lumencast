//! Help: the user guide (docs/guide, opened with the OS's own viewer), Report a problem (the log
//! folder), About Lumencast, and the File menu's Import Image… and Export Snapshot….
//!
//! The guide is looked for next to the program: inside the macOS bundle
//! (`Lumencast.app/Contents/Resources/guide`, copied there by `scripts/bundle-macos.sh`), beside
//! the binary (`guide/` or `docs/guide/`), and last in the source tree it was built from.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use eframe::egui::{self, RichText};

use crate::app::App;
use crate::dropfiles::{self, DropTarget};
use crate::theme::*;
use crate::toasts::Toast;

const REPO_GUIDE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/guide/README.md");
/// The log file in the log folder (written on every launch, the previous one kept as `.1`).
const LOG_FILE: &str = "lumencast.log";

/// Where the user guide may be, best first, for a program at `exe`.
pub fn guide_candidates(exe: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = exe.parent() {
        out.push(dir.join("../Resources/guide/README.md"));
        out.push(dir.join("guide/README.md"));
        out.push(dir.join("docs/guide/README.md"));
    }
    out.push(PathBuf::from(REPO_GUIDE));
    out
}

/// The first candidate that exists.
pub fn find_guide(exe: &Path, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    guide_candidates(exe).into_iter().find(|p| exists(p))
}

/// The log folder in the data folder.
pub fn log_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

/// Opens a file or folder with the OS's own app for it.
pub fn open_with_os(path: &Path) -> std::io::Result<()> {
    let mut cmd = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    } else {
        std::process::Command::new("xdg-open")
    };
    cmd.arg(path).spawn().map(|_| ())
}

/// Writes the log both to the terminal (as before) and to the log folder, so Report a problem
/// has something to show. Call once at start-up.
pub fn start_logging(data_dir: &Path) {
    let dir = log_dir(data_dir);
    let file = std::fs::create_dir_all(&dir).ok().and_then(|_| {
        let path = dir.join(LOG_FILE);
        let _ = std::fs::rename(&path, dir.join(format!("{LOG_FILE}.1")));
        File::create(path).ok()
    });
    let mut builder = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"));
    if let Some(file) = file {
        builder.target(env_logger::Target::Pipe(Box::new(Tee(Mutex::new(file)))));
    }
    builder.init();
}

/// Writes to stderr and a file.
struct Tee(Mutex<File>);

impl Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        if let Ok(mut f) = self.0.lock() {
            let _ = f.write_all(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if let Ok(mut f) = self.0.lock() {
            f.flush()?;
        }
        std::io::stderr().flush()
    }
}

impl App {
    /// Help > User Guide.
    pub fn open_user_guide(&mut self) {
        let exe = std::env::current_exe().unwrap_or_default();
        match find_guide(&exe, Path::exists) {
            Some(path) => match open_with_os(&path) {
                Ok(()) => self.st.status = "Opened the user guide".into(),
                Err(e) => self.st.status = format!("Could not open the user guide: {e}"),
            },
            None => {
                let text = "The user guide was not found next to Lumencast. It is in docs/guide in the source.";
                self.ui.toasts.push(Toast::error(text));
                self.st.status = text.into();
            }
        }
    }

    /// Help > Report a Problem: opens the log folder, to attach the log to a report.
    pub fn report_problem(&mut self) {
        let dir = log_dir(&self.data_dir);
        let _ = std::fs::create_dir_all(&dir);
        self.st.status = match open_with_os(&dir) {
            Ok(()) => format!("The log folder is open: attach {LOG_FILE} to your report"),
            Err(e) => format!("Could not open the log folder {}: {e}", dir.display()),
        };
    }

    /// File > Import Image…: onto the primary surface, or a new full-size one.
    pub fn import_image(&mut self) {
        let dialog = rfd::FileDialog::new()
            .add_filter("Image or movie", &["png", "jpg", "jpeg", "mp4", "mov", "m4v"])
            .add_filter("Image", &["png", "jpg", "jpeg"])
            .add_filter("Movie", &lumencast_core::effects::VIDEO_EXTENSIONS);
        let Some(file) = dialog.pick_file() else { return };
        let target = self.st.primary().map_or(DropTarget::NewSurface, DropTarget::Surface);
        self.st.status = dropfiles::apply(&mut self.st, &file, target);
    }

    /// File > Export Snapshot…: the projector being edited as a PNG, without the guides.
    pub fn export_snapshot(&mut self) {
        let name = format!("P{}.png", self.st.projector);
        let Some(path) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(name).save_file() else {
            return;
        };
        let Some(out) = self.engine.clean_output(self.st.projector) else { return };
        self.st.status = match lumencast_render::snapshot::save_png(&self.rs.device, &self.rs.queue, out, &path) {
            Ok(()) => format!("Saved {}", crate::project_io::file_name(&path)),
            Err(e) => format!("Could not save the snapshot: {e}"),
        };
    }

    /// The About Lumencast window.
    pub fn about_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.about_open;
        egui::Window::new(RichText::new("About Lumencast").font(emphasis()))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new(format!("Lumencast {}", env!("CARGO_PKG_VERSION"))).font(display_title()));
                ui.label(
                    RichText::new("Projection mapping for walls, objects and rooms. GPL-3.0-or-later.").color(TEXT_2),
                );
                ui.add_space(GAP_8);
                for (label, url) in [
                    ("ryyansafar.site", "https://ryyansafar.site"),
                    ("GitHub", "https://github.com/ryyansafar"),
                    ("Buy me a coffee", "https://buymeacoffee.com/ryyansafar"),
                    ("PayPal", "https://www.paypal.com/paypalme/ryyansafar"),
                    ("Razorpay", "https://razorpay.me/@ryyansafar"),
                ] {
                    ui.hyperlink_to(label, url);
                }
            });
        self.ui.about_open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_is_found_in_the_bundle_then_beside_the_binary_then_the_source() {
        let exe = Path::new("/Applications/Lumencast.app/Contents/MacOS/lumencast");
        let bundle = PathBuf::from("/Applications/Lumencast.app/Contents/MacOS/../Resources/guide/README.md");
        assert_eq!(find_guide(exe, |p| p == bundle || p.ends_with("docs/guide/README.md")), Some(bundle.clone()));
        let beside = PathBuf::from("/opt/lumencast/guide/README.md");
        assert_eq!(find_guide(Path::new("/opt/lumencast/lumencast"), |p| p == beside), Some(beside));
        let repo = find_guide(Path::new("/nowhere/lumencast"), Path::exists).expect("the source tree has the guide");
        assert!(repo.ends_with("docs/guide/README.md"));
        assert_eq!(find_guide(exe, |_| false), None, "nothing found: the editor says so");
    }
}
