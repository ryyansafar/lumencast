//! The Look section's Video controls: the file and how it is doing, play / pause and the play
//! position, loop mode and speed, plus the bundled sample clips. Play, pause and seeking are live
//! (not saved, not undoable): they are handed back in [`SourceEnv::transport`] and carried out on
//! the renderer's player by the left panel.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{self, RichText};
use lumencast_core::effects::{VideoLoop, VIDEO_EXTENSIONS, VIDEO_SPEED_RANGE};
use lumencast_core::source::{file_name, store_media};
use lumencast_core::{SourceKind, Surface};
use lumencast_render::VideoStatus;

use crate::source_ui::SourceEnv;
use crate::theme::*;
use crate::widgets;

/// A live video command from the Look section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Transport {
    Play,
    Pause,
    Restart,
    Seek(Duration),
}

/// Where the bundled sample clips are: `$LUMENCAST_VIDEOS_DIR`, the app bundle's
/// `Resources/videos`, or the source tree's `lumencast-video/assets/videos`.
pub fn samples_dir() -> Option<PathBuf> {
    let env = std::env::var_os("LUMENCAST_VIDEOS_DIR").map(PathBuf::from);
    let bundle =
        std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("Resources").join("videos")));
    let tree = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../lumencast-video/assets/videos"));
    [env, bundle, tree].into_iter().flatten().find(|d| d.join("waves.mp4").is_file())
}

/// The bundled sample clips, by name ("Waves", "Plasma", "Aurora").
pub fn sample_clips() -> Vec<(String, PathBuf)> {
    let Some(dir) = samples_dir() else { return Vec::new() };
    ["waves", "plasma", "aurora"]
        .iter()
        .map(|n| {
            let mut name = n.to_string();
            name[..1].make_ascii_uppercase();
            (name, dir.join(format!("{n}.mp4")))
        })
        .filter(|(_, p)| p.is_file())
        .collect()
}

fn choose_video(project_dir: Option<&Path>) -> Option<String> {
    let file = rfd::FileDialog::new().add_filter("Movie (MP4 or MOV)", &VIDEO_EXTENSIONS).pick_file()?;
    Some(store_media(project_dir, &file))
}

fn clock(d: Duration) -> String {
    let s = d.as_secs_f32();
    format!("{}:{:04.1}", (s / 60.0) as u32, s % 60.0)
}

/// Sample clip buttons that put the clip on the surface.
fn sample_buttons(ui: &mut egui::Ui, s: &mut Surface) -> bool {
    let samples = sample_clips();
    if samples.is_empty() {
        return false;
    }
    let mut picked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Samples").color(TEXT_2));
        for (name, path) in samples {
            if ui.button(&name).on_hover_text(format!("A looping abstract clip ({name})")).clicked() {
                s.source.kind = SourceKind::video(path.to_string_lossy());
                picked = true;
            }
        }
    });
    picked
}

/// File, status, transport, loop and speed. Returns true when a file was picked for a surface
/// that had none yet.
pub fn video_controls(ui: &mut egui::Ui, s: &mut Surface, env: &mut SourceEnv, project_dir: Option<&Path>) -> bool {
    let SourceKind::Video { path, .. } = &s.source.kind else {
        ui.label(RichText::new("Drop an MP4 or MOV on the surface, or choose a file.").weak());
        let mut picked = false;
        if ui.button("Choose file…").clicked() {
            if let Some(path) = choose_video(project_dir) {
                s.source.kind = SourceKind::video(path);
                picked = true;
            }
        }
        return sample_buttons(ui, s) || picked;
    };
    let name = file_name(path).to_string();
    let full = path.clone();
    let (text, locate, playing) = match &env.video {
        Some(VideoStatus::Playing { width, height, position, duration, paused }) => {
            (RichText::new(format!("{name} · {width}×{height}")), false, Some((*position, *duration, *paused)))
        }
        Some(VideoStatus::Missing(_)) => {
            (RichText::new(format!("{name} can't be found.")).color(ui.visuals().warn_fg_color), true, None)
        }
        Some(VideoStatus::Unreadable(why)) => {
            let text = format!("{name} can't be played. {why}");
            (RichText::new(text).color(ui.visuals().error_fg_color), true, None)
        }
        Some(VideoStatus::Opening) | None => (RichText::new(format!("{name} · opening…")).weak(), false, None),
    };
    ui.label(text).on_hover_text(full.as_str());
    if let Some((position, duration, paused)) = playing {
        ui.horizontal(|ui| {
            let label = if paused { "Play" } else { "Pause" };
            if ui.button(label).on_hover_text("Live only: not saved").clicked() {
                env.transport = Some(if paused { Transport::Play } else { Transport::Pause });
            }
            if ui.button("Restart").clicked() {
                env.transport = Some(Transport::Restart);
            }
            let mut at = position.as_secs_f32();
            let len = duration.as_secs_f32().max(0.1);
            let scrub = egui::Slider::new(&mut at, 0.0..=len).show_value(false);
            if ui.add_sized([110.0, CONTROL_H], scrub).on_hover_text("Play position").changed() {
                env.transport = Some(Transport::Seek(Duration::from_secs_f32(at)));
            }
            ui.label(RichText::new(format!("{} / {}", clock(position), clock(duration))).font(mono()).color(TEXT_3));
        });
    }
    if let SourceKind::Video { loop_mode, speed, .. } = &mut s.source.kind {
        widgets::labelled(ui, "At the end", |ui| {
            egui::ComboBox::from_id_salt(("video-loop", s.id)).width(168.0).selected_text(loop_mode.label()).show_ui(
                ui,
                |ui| {
                    for m in VideoLoop::ALL {
                        ui.selectable_value(loop_mode, m, m.label());
                    }
                },
            );
        });
        let (lo, hi) = VIDEO_SPEED_RANGE;
        widgets::command_slider_row(ui, "Speed", speed, lo..=2.0, lo..=hi);
    }
    ui.horizontal(|ui| {
        if ui.button(if locate { "Locate…" } else { "Replace…" }).clicked() {
            if let Some(path) = choose_video(project_dir) {
                if let SourceKind::Video { path: p, .. } = &mut s.source.kind {
                    *p = path;
                }
            }
        }
        if ui.button("Remove").on_hover_text("Show the pattern again").clicked() {
            s.source.kind = SourceKind::Pattern;
        }
    });
    sample_buttons(ui, s);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_samples_are_found_in_the_source_tree() {
        let clips = sample_clips();
        let names: Vec<&str> = clips.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Waves", "Plasma", "Aurora"]);
        assert_eq!(clock(Duration::from_secs_f32(75.25)), "1:15.2");
    }
}
