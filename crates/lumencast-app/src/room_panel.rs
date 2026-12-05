//! PROJECTOR · P2 in the room (design spec §4.13): where the selected projector stands in the
//! 3D room, shown in Room view when no surface is selected.

use eframe::egui::{self, RichText};
use lumencast_core::Placement;

use crate::state::EditorState;
use crate::theme::*;
use crate::widgets;

/// The back wall of the practice room is at z = -3 m.
const WALL_Z: f32 = -3.0;
const LENSES: [(&str, f32); 5] = [
    ("Standard 1.2", 1.2),
    ("Standard (1.5)", 1.5),
    ("Short throw (0.8)", 0.8),
    ("Ultra short (0.4)", 0.4),
    ("Long (2.0)", 2.0),
];

/// Width and height of the image on the back wall, in metres.
pub fn image_on_wall(pl: &Placement, aspect: f32) -> (f32, f32) {
    let distance = (pl.position[2] - WALL_Z).max(0.0);
    let width = distance / pl.throw_ratio.max(0.01);
    (width, width / aspect.max(0.01))
}

pub fn show(ui: &mut egui::Ui, st: &mut EditorState, status: &str) {
    let current = st.current().clone();
    widgets::overline(ui, &format!("Projector · P{} in the room", current.id));
    let mut pl = current.placement.clone();
    let mut room = st.project.room.clone();
    let mut distance = pl.position[2] - WALL_Z;
    if widgets::slider_row(ui, "Distance from wall (m)", egui::Slider::new(&mut distance, 0.5..=11.0)).changed() {
        pl.position[2] = distance + WALL_Z;
    }
    widgets::slider_row(ui, "Height (m)", egui::Slider::new(&mut pl.position[1], 0.1..=3.4));
    widgets::slider_row(ui, "Left / right (m)", egui::Slider::new(&mut pl.position[0], -6.0..=6.0));
    widgets::slider_row(ui, "Turn (°)", egui::Slider::new(&mut pl.yaw_deg, -90.0..=90.0));
    widgets::slider_row(ui, "Tilt (°)", egui::Slider::new(&mut pl.pitch_deg, -60.0..=60.0));
    let lens = LENSES.iter().find(|(_, r)| (r - pl.throw_ratio).abs() < 1e-3).map(|(l, _)| l.to_string());
    widgets::labelled(ui, "Lens", |ui| {
        let custom_id = ui.scope_id().with("custom-lens");
        let mut custom_open = ui.data(|d| d.get_temp::<bool>(custom_id)).unwrap_or(lens.is_none());
        let shown = lens.clone().filter(|_| !custom_open).unwrap_or_else(|| format!("Custom ({:.2})", pl.throw_ratio));
        ui.vertical(|ui| {
            egui::ComboBox::from_id_salt("lens").width(168.0).selected_text(shown).show_ui(ui, |ui| {
                for (label, ratio) in LENSES {
                    if ui.selectable_value(&mut pl.throw_ratio, ratio, label).clicked() {
                        custom_open = false;
                    }
                }
                if ui.selectable_label(custom_open || lens.is_none(), "Custom…").clicked() {
                    custom_open = true;
                    ui.close();
                }
            });
            ui.data_mut(|d| d.insert_temp(custom_id, custom_open));
            if custom_open || lens.is_none() {
                ui.add(
                    egui::DragValue::new(&mut pl.throw_ratio)
                        .range(0.3..=3.0)
                        .speed(0.01)
                        .max_decimals(2)
                        .prefix("ratio "),
                );
            }
        });
    });
    let (w, h) = image_on_wall(&pl, current.aspect());
    ui.label(RichText::new(format!("Image on the wall: {w:.2} m × {h:.2} m")).color(TEXT_2));
    if current.placement == Placement::default() {
        ui.label(
            RichText::new("Type the real distance to your wall to see the true image size.").small().color(TEXT_2),
        );
    }
    if st.advanced {
        widgets::hairline(ui, GAP_12);
        widgets::overline(ui, "Advanced");
        widgets::slider_row(ui, "Throw ratio", egui::Slider::new(&mut pl.throw_ratio, 0.3..=3.0));
        widgets::slider_row(ui, "Lens shift", egui::Slider::new(&mut pl.lens_shift_v, -0.6..=0.6));
        widgets::slider_row(ui, "Brightness", egui::Slider::new(&mut pl.brightness, 0.0..=4.0));
        widgets::slider_row(ui, "Room light", egui::Slider::new(&mut room.ambient, 0.0..=0.5));
        ui.horizontal(|ui| {
            if ui.button("Load 3D model…").clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("glTF", &["glb", "gltf"]).pick_file() {
                    room.model_path = Some(path.display().to_string());
                }
            }
            if room.model_path.is_some() && ui.button("Remove model").clicked() {
                room.model_path = None;
            }
        });
        if !status.is_empty() {
            ui.label(RichText::new(status).small().color(TEXT_2));
        }
    }
    box_section(ui, &mut room);
    let changed = pl != current.placement || room != st.project.room;
    if changed {
        st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
        st.current_mut().placement = pl;
        st.project.room = room;
    }
}

/// BOX IN THE ROOM: the project's box (an object to map onto), with where it stands and its
/// size, or a button to add one. The room shows no box unless the project has one.
fn box_section(ui: &mut egui::Ui, room: &mut lumencast_core::RoomConfig) {
    use lumencast_core::project::{RoomBox, ROOM_BOX_SIZE, ROOM_BOX_X, ROOM_BOX_Z};
    widgets::hairline(ui, GAP_12);
    widgets::overline(ui, "Box in the room");
    let Some(b) = room.room_box.as_mut() else {
        ui.label(RichText::new("A box to practise mapping onto an object.").small().color(TEXT_2));
        if ui.button("Add a box").clicked() {
            room.room_box = Some(RoomBox::default());
        }
        return;
    };
    let size = ROOM_BOX_SIZE.0..=ROOM_BOX_SIZE.1;
    widgets::slider_row(ui, "Left / right (m)", egui::Slider::new(&mut b.x, ROOM_BOX_X.0..=ROOM_BOX_X.1));
    widgets::slider_row(ui, "From the wall (m)", egui::Slider::new(&mut b.z, ROOM_BOX_Z.0..=ROOM_BOX_Z.1))
        .on_hover_text("From the back wall to the middle of the box");
    widgets::slider_row(ui, "Width (m)", egui::Slider::new(&mut b.size[0], size.clone()));
    widgets::slider_row(ui, "Height (m)", egui::Slider::new(&mut b.size[1], size.clone()));
    widgets::slider_row(ui, "Depth (m)", egui::Slider::new(&mut b.size[2], size));
    if ui.button("Remove box").clicked() {
        room.room_box = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_throw_ratio_is_a_named_lens() {
        assert!(LENSES.iter().any(|(_, r)| (*r - 1.2).abs() < 1e-3));
        assert_eq!(LENSES[0].0, "Standard 1.2");
    }

    #[test]
    fn image_size_on_the_wall() {
        let pl = Placement { position: [0.0, 1.4, 0.0], throw_ratio: 1.5, ..Placement::default() };
        let (w, h) = image_on_wall(&pl, 16.0 / 9.0);
        assert!((w - 2.0).abs() < 1e-4 && (h - 1.125).abs() < 1e-4, "{w} {h}");
    }
}
