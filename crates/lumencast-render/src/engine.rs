//! The engine renders each projector into one canonical output texture at that projector's
//! resolution. Every view (real projector, virtual window, 3D room, CLI player, snapshots)
//! reads those textures.
//!
//! Editing guides ([`crate::guides`]) set by the host are drawn into the output textures on top
//! of the surfaces (never into a blacked-out projector), so real projectors, preview windows and
//! the 3D room all show them. [`Engine::clean_output`] gives the same frame without them.

use std::collections::HashMap;
use std::path::PathBuf;

use lumencast_core::Project;

use crate::compositor::{Compositor, FrameInfo};
use crate::crossfade::Crossfades;
use crate::gpu::RenderTarget;
use crate::guides::{GuidePass, Guides};
use crate::media::LiveInputs;
use crate::people_mask::{PeopleMaskPass, PeopleMasks};
use crate::playground::Playground;
use crate::shadow_outline::{ShadowOutlinePass, ShadowOutlines};

pub struct Engine {
    pub outputs: HashMap<u32, RenderTarget>,
    pub compositor: Compositor,
    pub playground: Playground,
    /// Camera pictures and movement for the next frames, set by the host (which owns the
    /// cameras). Without them camera surfaces show a dim test card and React stays at rest.
    pub live: LiveInputs,
    /// Editing guides per projector for the next frames, set by the host (empty: none).
    pub guides: Guides,
    /// Surfaces in a cue crossfade for the next frames, with their incoming look, set by the
    /// host (see [`crate::crossfade::crossfades`]; empty: none).
    pub crossfades: Crossfades,
    /// "Don't light people" masks per projector for the next frames, set by the host (empty:
    /// none). Drawn over the finished output, before the guides.
    pub people_masks: PeopleMasks,
    /// Shadow outlines per projector for the next frames, set by the host (empty: none). Drawn
    /// after the people masks, before the guides.
    pub shadow_outlines: ShadowOutlines,
    guide_pass: GuidePass,
    mask_pass: PeopleMaskPass,
    outline_pass: ShadowOutlinePass,
    frame: u32,
}

impl Engine {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            outputs: HashMap::new(),
            compositor: Compositor::new(device),
            playground: Playground::new(device),
            live: LiveInputs::default(),
            guides: Guides::new(),
            crossfades: Crossfades::new(),
            people_masks: PeopleMasks::new(),
            shadow_outlines: ShadowOutlines::new(),
            guide_pass: GuidePass::new(device),
            mask_pass: PeopleMaskPass::new(device),
            outline_pass: ShadowOutlinePass::new(device),
            frame: 0,
        }
    }

    pub fn frame(&self) -> u32 {
        self.frame
    }

    /// What the projector shows, guides included.
    pub fn output(&self, projector: u32) -> Option<&RenderTarget> {
        self.outputs.get(&projector)
    }

    /// The projector's image without this frame's guides (the same as [`Self::output`] when it
    /// has none).
    pub fn clean_output(&self, projector: u32) -> Option<&RenderTarget> {
        self.guide_pass.clean(projector).or_else(|| self.output(projector))
    }

    /// True if guides were drawn into the projector's output in the last frame.
    pub fn has_guides(&self, projector: u32) -> bool {
        self.guide_pass.clean(projector).is_some()
    }

    /// The folder relative image paths are relative to: the project file's folder (`None` for
    /// a project that was never saved: the current folder).
    pub fn set_media_root(&mut self, root: Option<PathBuf>) {
        self.compositor.media.root = root;
    }

    /// Decode image files on the calling thread, so the very first frame already shows them
    /// (offline renders). Live hosts load them in the background so a frame is never delayed.
    pub fn set_blocking_loads(&mut self, blocking: bool) {
        self.compositor.media.blocking = blocking;
    }

    /// Renders one frame of every projector. `with_room` also renders the 3D practice room.
    /// Returns a status message when the room's 3D model was (re)loaded.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &Project,
        time: f32,
        with_room: bool,
    ) -> Option<Result<String, String>> {
        self.frame = self.frame.wrapping_add(1);
        self.outputs.retain(|id, _| project.projector(*id).is_some());
        self.compositor.retain(|id| project.surface(id).is_some());
        self.compositor.retain_projectors(|id| project.projector(id).is_some());
        self.crossfades.retain(|id, _| project.surface(*id).is_some());
        let incoming = self.crossfades.values().map(|x| &x.surface);
        self.compositor.media.retain(project.surfaces().chain(incoming), &self.live);
        self.compositor.retire_layers(&self.crossfades);
        for p in &project.projectors {
            let size = [p.width, p.height];
            self.outputs.entry(p.id).or_insert_with(|| RenderTarget::new(device, size, false)).resize(device, size);
        }
        let model_status = if with_room { self.playground.sync_model(device, &project.room) } else { None };
        if with_room {
            let root = self.compositor.media.root.as_deref();
            let blocking = self.compositor.media.blocking;
            self.playground.sync_scan(device, queue, project.space.scan.as_ref(), root, blocking);
        }

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("lumencast frame") });
        let info = FrameInfo { time, frame: self.frame, live: &self.live, crossfades: &self.crossfades, project };
        for p in &project.projectors {
            let out = &self.outputs[&p.id];
            self.compositor.render(device, queue, &mut enc, p, out, &info);
        }
        self.people_layers(device, queue, &mut enc, project, time);
        let guides = &self.guides;
        let wanted = |id: u32| {
            let lit = project.projector(id).is_some_and(|p| !p.blackout);
            lit && guides.get(&id).is_some_and(|g| !g.is_empty())
        };
        self.guide_pass.begin(wanted);
        for p in project.projectors.iter().filter(|p| wanted(p.id)) {
            self.guide_pass.draw(device, queue, &mut enc, p.id, &self.outputs[&p.id], &self.guides[&p.id]);
        }
        if with_room {
            self.playground.render(device, queue, &mut enc, project, &self.outputs);
        }
        queue.submit(Some(enc.finish()));
        model_status
    }

    /// "Don't light people" and the shadow outlines over the composited outputs (never into a
    /// blacked-out projector).
    fn people_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        project: &Project,
        time: f32,
    ) {
        let masks = &self.people_masks;
        self.mask_pass.retain(|id| masks.contains_key(&id));
        let outlines = &self.shadow_outlines;
        self.outline_pass.retain(|id| outlines.contains_key(&id));
        let lit: Vec<u32> = project.projectors.iter().filter(|p| !p.blackout).map(|p| p.id).collect();
        let mut drawn = Vec::new();
        for id in &lit {
            if let Some(o) = outlines.get(id).filter(|o| self.outline_pass.prepare(device, *id, o)) {
                self.outline_pass.capture(device, enc, *id, &self.outputs[id], o);
                drawn.push(*id);
            }
        }
        for id in &lit {
            if let Some(m) = masks.get(id) {
                self.mask_pass.draw(device, queue, enc, *id, &self.outputs[id], m);
            }
        }
        for id in drawn {
            self.outline_pass.draw(device, queue, enc, id, &self.outputs[&id], &outlines[&id], time);
        }
        // A Drawable wall's palette strip and hand cursors stay above the people mask.
        for p in project.projectors.iter().filter(|p| lit.contains(&p.id) && masks.contains_key(&p.id)) {
            self.compositor.draw_overlays(device, queue, enc, p, &self.outputs[&p.id]);
        }
    }
}
