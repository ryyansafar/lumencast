//! "Shadow outline" in the editor: for every projector whose outline is on, the people mask's
//! processing (shared with "Don't light people", which may be off) hands over its distance
//! field; the outline's moving parts (sparks, past outlines) are stepped here and everything
//! goes to the renderer with the homographies both ways.

use std::time::Instant;

use glam::{DMat3, DVec2};
use lumencast_core::people_mask_fx::{MaskFrame, MaskParams, FIELD_RANGE_CELLS};
use lumencast_core::shadow_outline::{OutlineStyle, ShadowOutline};
use lumencast_core::shadow_outline_fx::{OutlineParams, OutlineProcessor};
use lumencast_core::Homography;
use lumencast_render::shadow_outline::ShadowOutlineInput;

/// One projector's outline at work.
#[derive(Default)]
pub struct LiveOutline {
    processor: OutlineProcessor,
    /// CPU time of the last step, milliseconds.
    pub cost_ms: f32,
    /// Sparks alive in the last frame.
    pub sparks: usize,
    pub style: OutlineStyle,
}

/// What the outline needs from the people mask this frame.
pub struct OutlineFrame<'a> {
    pub now: f64,
    pub frame: &'a MaskFrame,
    pub params: MaskParams,
    /// Field cells per projector pixel at 1080 lines.
    pub cells_per_px: f32,
    /// Projector image → camera picture.
    pub to_camera: &'a DMat3,
}

impl LiveOutline {
    /// Steps the moving parts and returns what the renderer draws (`None`: nothing yet).
    pub fn update(&mut self, settings: &ShadowOutline, f: &OutlineFrame) -> Option<ShadowOutlineInput> {
        let started = Instant::now();
        self.style = settings.style;
        let params = OutlineParams {
            edge_cells: f.params.grow_cells,
            cells_per_px: f.cells_per_px,
            thickness: settings.thickness,
            speed: settings.speed,
            sparks: settings.style == OutlineStyle::Sparks,
            echo: settings.style == OutlineStyle::Echo,
        };
        self.processor.update(f.now, f.frame, params);
        let sparks = self.processor.sparks();
        let echoes = self.processor.echoes(f.now);
        self.sparks = sparks.len();
        self.cost_ms = started.elapsed().as_secs_f32() * 1000.0;
        if f.frame.field.width == 0 {
            return None;
        }
        let proj_to_cam = Homography(*f.to_camera).oriented_at(DVec2::splat(0.5));
        let cam_to_proj = proj_to_cam.inverse()?.oriented_at(DVec2::splat(0.5));
        Some(ShadowOutlineInput {
            settings: settings.clone(),
            field: f.frame.field.clone(),
            range_cells: FIELD_RANGE_CELLS,
            cam_from_proj: proj_to_cam.to_gpu(),
            proj_from_cam: cam_to_proj.to_gpu(),
            envelope: f.frame.envelope,
            edge_cells: f.params.grow_cells,
            cells_per_px: f.cells_per_px,
            sparks,
            echoes,
        })
    }

    /// `glow, 0.21 ms, 312 sparks` for the status line.
    pub fn describe(&self) -> String {
        let sparks =
            if self.style == OutlineStyle::Sparks { format!(", {} sparks", self.sparks) } else { String::new() };
        format!("{}, {:.2} ms{sparks}", self.style.word(), self.cost_ms)
    }
}
