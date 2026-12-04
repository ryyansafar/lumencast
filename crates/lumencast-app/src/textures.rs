//! Registers renderer textures with egui and re-registers them when they are recreated.

use std::collections::HashMap;

use eframe::{egui, egui_wgpu::RenderState, wgpu};
use lumencast_render::RenderTarget;

#[derive(Default)]
pub struct TextureCache {
    targets: HashMap<(&'static str, u32), (u64, egui::TextureId)>,
    previews: HashMap<u32, egui::TextureId>,
}

impl TextureCache {
    pub fn target(&mut self, rs: &RenderState, key: (&'static str, u32), target: &RenderTarget) -> egui::TextureId {
        if let Some((gen, id)) = self.targets.get(&key) {
            if *gen == target.generation {
                return *id;
            }
            rs.renderer.write().free_texture(id);
        }
        let id = rs.renderer.write().register_native_texture(&rs.device, &target.view, wgpu::FilterMode::Linear);
        self.targets.insert(key, (target.generation, id));
        id
    }

    /// Preview of a surface's content. Content textures live as long as their surface.
    pub fn preview(&mut self, rs: &RenderState, surface: u32, view: &wgpu::TextureView) -> egui::TextureId {
        *self
            .previews
            .entry(surface)
            .or_insert_with(|| rs.renderer.write().register_native_texture(&rs.device, view, wgpu::FilterMode::Linear))
    }

    /// Frees textures of projectors that no longer exist.
    pub fn retain_targets(&mut self, rs: &RenderState, alive: impl Fn(u32) -> bool) {
        let per_projector = |k: &str| k == "output" || k == "clean";
        let dead: Vec<(&'static str, u32)> =
            self.targets.keys().copied().filter(|(k, id)| per_projector(k) && !alive(*id)).collect();
        for key in dead {
            if let Some((_, tex)) = self.targets.remove(&key) {
                rs.renderer.write().free_texture(&tex);
            }
        }
    }

    /// Frees previews of surfaces that no longer exist.
    pub fn retain_previews(&mut self, rs: &RenderState, alive: impl Fn(u32) -> bool) {
        let dead: Vec<u32> = self.previews.keys().copied().filter(|id| !alive(*id)).collect();
        for id in dead {
            if let Some(tex) = self.previews.remove(&id) {
                rs.renderer.write().free_texture(&tex);
            }
        }
    }
}

/// Largest rect of the given aspect ratio centred inside `outer`.
pub fn fit_rect(outer: egui::Rect, aspect: f32) -> egui::Rect {
    let mut size = outer.size();
    if size.x / size.y.max(1.0) > aspect {
        size.x = size.y * aspect;
    } else {
        size.y = size.x / aspect;
    }
    egui::Rect::from_center_size(outer.center(), size)
}

pub fn uv01() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}
