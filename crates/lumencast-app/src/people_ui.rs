//! The Look section's controls for the sources that follow people (Silhouette, Follow spot,
//! Footsteps, Drawable wall).

use eframe::egui::{self, RichText};
use lumencast_core::effects::{DrawingFx, FollowSpotFx, FootstepsFx};
use lumencast_core::{SourceKind, Surface};

use crate::source_ui::SourceEnv;
use crate::theme::*;
use crate::widgets;

/// The effects offered under People, with the kind each one starts as.
fn effects() -> [(&'static str, SourceKind); 4] {
    [
        ("Silhouette", SourceKind::Silhouette(Box::default())),
        ("Follow spot", SourceKind::FollowSpot(FollowSpotFx::default())),
        ("Footsteps", SourceKind::Footsteps(FootstepsFx::default())),
        ("Drawable wall", SourceKind::Drawing(DrawingFx::default())),
    ]
}

/// The effect picker and its settings.
pub fn controls(ui: &mut egui::Ui, s: &mut Surface, _env: &mut SourceEnv) {
    let current = s.source.kind.label();
    widgets::labelled(ui, "Effect", |ui| {
        egui::ComboBox::from_id_salt(("people-effect", s.id)).width(168.0).selected_text(current).show_ui(ui, |ui| {
            for (label, kind) in effects() {
                if ui.selectable_label(current == label, label).clicked() && current != label {
                    s.source.kind = kind;
                }
            }
        });
    });
    ui.label(RichText::new("Follows the people a camera sees.").small().color(TEXT_2));
}
