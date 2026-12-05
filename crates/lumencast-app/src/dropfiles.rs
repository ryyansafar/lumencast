//! Dropping PNG and JPEG images or MP4 and MOV movies on the editor: the file goes on the surface
//! under the pointer, on a new full-size surface when dropped on empty raster, or on the selected
//! surface when the pointer is not over the raster (for example over the Look section).

use std::path::Path;

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use glam::Vec2;
use lumencast_core::effects::check_video_path;
use lumencast_core::source::{check_image_path, file_name, store_media};
use lumencast_core::SourceKind;

use crate::state::EditorState;

/// Where a dragged file would go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropTarget {
    Surface(u32),
    /// A new surface covering the whole projector image.
    NewSurface,
}

/// The pointer position (window points) while files are dragged over the window. winit sends no
/// pointer moves during a drag from another app, so on macOS the system cursor is read instead.
pub fn drag_pointer(ctx: &egui::Context) -> Option<Pos2> {
    #[cfg(target_os = "macos")]
    if let Some(p) = macos_cursor(ctx) {
        return Some(p);
    }
    ctx.input(|i| i.pointer.latest_pos())
}

#[cfg(target_os = "macos")]
fn macos_cursor(ctx: &egui::Context) -> Option<Pos2> {
    use core_graphics::event::CGEvent;
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    // Global position in points, origin at the top-left of the main display (like the window
    // position egui reports, which is divided by the zoom factor).
    let at = CGEvent::new(source).ok()?.location();
    let inner = ctx.input(|i| i.viewport().inner_rect)?;
    let zoom = ctx.zoom_factor();
    Some(Pos2::new(at.x as f32 / zoom, at.y as f32 / zoom) - inner.min.to_vec2())
}

/// What a drop at `pointer` would do; `raster` is the projector image on screen (Map view only).
pub fn target(st: &EditorState, raster: Option<Rect>, pointer: Option<Pos2>) -> DropTarget {
    match (raster, pointer) {
        (Some(r), Some(p)) if r.contains(p) => {
            let n = Vec2::new((p.x - r.min.x) / r.width(), (p.y - r.min.y) / r.height());
            // A mask never shows a picture, so drops go to the content under it.
            st.current().hit_test_content(n).map_or(DropTarget::NewSurface, DropTarget::Surface)
        }
        _ => st.primary().map_or(DropTarget::NewSurface, DropTarget::Surface),
    }
}

fn showable(path: &str) -> bool {
    check_image_path(path).is_ok() || check_video_path(path).is_ok()
}

/// The first dropped file that is an image or a movie, else the first file (so its error can
/// be shown).
pub fn pick<'a>(files: impl IntoIterator<Item = &'a Path>) -> Option<&'a Path> {
    let files: Vec<&Path> = files.into_iter().collect();
    files.iter().copied().find(|f| showable(&f.to_string_lossy())).or(files.first().copied())
}

/// Puts the dropped `file` on `target` as one undo step. Returns the status bar message.
pub fn apply(st: &mut EditorState, file: &Path, target: DropTarget) -> String {
    let text = file.to_string_lossy();
    let video = check_video_path(&text).is_ok();
    if !video {
        if let Err(e) = check_image_path(&text) {
            return format!("Can't show that file: {e} (or an MP4 or MOV movie)");
        }
    }
    let path = store_media(st.path.as_deref().and_then(Path::parent), file);
    let name = file_name(&text).to_string();
    st.checkpoint();
    let id = match target {
        DropTarget::Surface(id) if st.project.surface(id).is_some() => id,
        _ => {
            let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            match st.project.add_quad(st.projector, &stem, [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]) {
                Ok(id) => id,
                Err(e) => return format!("Could not add a surface: {e}"),
            }
        }
    };
    let Some(s) = st.project.surface_mut(id) else { return format!("There is no surface S{id}") };
    s.source.kind = if video { SourceKind::video(path) } else { SourceKind::Image { path } };
    let label = format!("S{id} '{}'", s.name);
    st.select_surface(Some(id));
    format!("Showing {name} on {label}")
}

/// Outline and label for where a dragged file would land.
pub fn paint_hint(ctx: &egui::Context, st: &EditorState, raster: Rect, target: DropTarget, accent: Color32) {
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop-hint")));
    let to_screen = |p: Vec2| raster.min + egui::vec2(p.x * raster.width(), p.y * raster.height());
    let (label, at) = match target {
        DropTarget::Surface(id) => {
            let Some(s) = st.project.surface(id) else { return };
            let points: Vec<Pos2> = s.shape.points().iter().map(|p| to_screen(*p)).collect();
            painter.add(egui::Shape::closed_line(points, Stroke::new(2.0, accent)));
            (format!("Show on {}", s.name), to_screen(s.shape.centroid()))
        }
        DropTarget::NewSurface => {
            painter.rect_stroke(raster, 0.0, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
            ("Drop to add a full-size surface with this file".to_string(), raster.center())
        }
    };
    let galley = painter.layout_no_wrap(label, egui::FontId::proportional(14.0), Color32::WHITE);
    let pill = Rect::from_center_size(at, galley.size() + egui::vec2(16.0, 8.0));
    painter.rect_filled(pill, 6.0, Color32::from_black_alpha(170));
    painter.galley(pill.min + egui::vec2(8.0, 4.0), galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use lumencast_core::Project;

    use super::*;

    fn raster() -> Rect {
        Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(1600.0, 900.0))
    }

    #[test]
    fn drops_land_on_the_surface_under_the_pointer_or_a_new_one() {
        let st = EditorState::new(Project::default(), None);
        let s1 = st.project.projectors[0].surfaces[0].id;
        assert_eq!(target(&st, Some(raster()), Some(egui::pos2(900.0, 550.0))), DropTarget::Surface(s1));
        assert_eq!(target(&st, Some(raster()), Some(egui::pos2(110.0, 110.0))), DropTarget::NewSurface);
        assert_eq!(target(&st, Some(raster()), Some(egui::pos2(10.0, 10.0))), DropTarget::Surface(s1), "selected");
        assert_eq!(target(&st, None, None), DropTarget::Surface(s1));
    }

    #[test]
    fn dropping_an_image_sets_the_source_as_one_undo_step() {
        let dir = std::env::temp_dir().join(format!("lumencast-drop-{}", std::process::id()));
        let mut st = EditorState::new(Project::default(), Some(dir.join("show.ron")));
        let s1 = st.project.projectors[0].surfaces[0].id;
        let msg = apply(&mut st, &dir.join("media/poster.png"), DropTarget::Surface(s1));
        assert!(msg.contains("poster.png") && msg.contains(&format!("S{s1}")), "{msg}");
        assert_eq!(st.project.surface(s1).unwrap().source.kind, SourceKind::Image { path: "media/poster.png".into() });
        st.undo();
        assert_eq!(st.project.surface(s1).unwrap().source.kind, SourceKind::Pattern);

        let before = st.project.surface_count();
        apply(&mut st, Path::new("/elsewhere/logo.JPG"), DropTarget::NewSurface);
        assert_eq!(st.project.surface_count(), before + 1);
        let new = st.selection.primary().unwrap();
        let s = st.project.surface(new).unwrap();
        assert_eq!(s.name, "logo");
        assert_eq!(s.source.kind, SourceKind::Image { path: "/elsewhere/logo.JPG".into() });

        let msg = apply(&mut st, Path::new("/x/notes.txt"), DropTarget::Surface(new));
        assert!(msg.contains("PNG or JPEG") && msg.contains("MP4"), "{msg}");
        let files = [PathBuf::from("/a/notes.txt"), PathBuf::from("/a/b.png")];
        assert_eq!(pick(files.iter().map(PathBuf::as_path)), Some(Path::new("/a/b.png")));
        let files = [PathBuf::from("/a/notes.txt"), PathBuf::from("/a/clip.MOV")];
        assert_eq!(pick(files.iter().map(PathBuf::as_path)), Some(Path::new("/a/clip.MOV")));
        let msg = apply(&mut st, Path::new("/x/clip.mov"), DropTarget::Surface(new));
        assert!(msg.contains("clip.mov"), "{msg}");
        assert_eq!(st.project.surface(new).unwrap().source.kind, SourceKind::video("/x/clip.mov"));
    }
}
