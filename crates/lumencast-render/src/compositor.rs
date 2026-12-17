//! Renders every surface of a project into the projector output texture.
//!
//! Per surface: a pattern is drawn by the generator shader into a small content texture, and a
//! trompe-l'œil scene by the scene pass ([`crate::trompe`]); an image or camera picture has its
//! own texture (see [`crate::media`]), which the surface samples directly at full resolution and
//! which is also copied into the content texture for the editor's preview. A missing picture
//! shows a dim test card. The surface shader then warps the content onto the output with alpha
//! blending. Masks come last, whatever the list order, as pure black. The surface pass uses 4x
//! MSAA (resolved into the output) so slanted surface edges are smooth, not stair-stepped.
//! A surface in a cue crossfade also renders its incoming look and is drawn mixing both (see
//! [`crate::crossfade`]). Soft edges fade a surface towards its outline in the surface shader
//! ([`crate::soft_edge`]); a projector's edge fade is drawn last ([`crate::edge_fade`]).

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use lumencast_core::surface::SCALE_MIN;
use lumencast_core::{Pattern, Projector, ReactTarget, SourceKind, Surface};

use crate::crossfade::{CrossfadePass, CrossfadeUniform, Crossfades};
use crate::edge_fade::EdgeFadePass;
use crate::geometry::{output_to_content, triangulate};
use crate::gpu::{self, DepthMode, PipelineDesc, RenderTarget, COLOR_FORMAT};
use crate::media::{ImageStatus, LiveInputs, Media};
use crate::soft_edge::{reference_size, SoftCache, SoftUniform};
use crate::trompe::{SceneLook, ScenePass, SceneUniform};

pub const CONTENT_SIZE: [u32; 2] = [1024, 576];
/// Samples per pixel for the surface pass when the GPU supports it.
pub const MSAA_SAMPLES: u32 = 4;
const MAX_VERTS: usize = 3 * 256;
/// Brightness of the test card a surface shows while its image or camera picture is missing.
pub const PLACEHOLDER_GAIN: f32 = 0.35;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GenUniform {
    time: f32,
    frame: u32,
    resolution: [f32; 2],
    color_a: [f32; 4],
    color_b: [f32; 4],
    mode: u32,
    speed: f32,
    scale: f32,
    gain: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SurfaceUniform {
    inv_h: [[f32; 4]; 4],
    params: [f32; 4],
    soft: SoftUniform,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MediaUniform {
    params: [f32; 4],
}

/// Values that change every frame.
pub struct FrameInfo<'a> {
    pub time: f32,
    pub frame: u32,
    pub live: &'a LiveInputs,
    /// Surfaces in a cue crossfade, with their incoming look.
    pub crossfades: &'a Crossfades,
    /// The whole project (people effects place surfaces in the room).
    pub project: &'a lumencast_core::Project,
}

/// GPU resources owned by one surface; created on first use, dropped when the surface goes.
struct SurfaceGpu {
    content: RenderTarget,
    gen_uniform: wgpu::Buffer,
    gen_bind: wgpu::BindGroup,
    surf_uniform: wgpu::Buffer,
    surf_bind: wgpu::BindGroup,
    /// What `surf_bind` samples: `None` = the content texture, `Some(id)` = media texture `id`.
    bound: Option<u64>,
    /// The texture `surf_bind` samples (for crossfades, which sample it too).
    sample_view: wgpu::TextureView,
    media_uniform: wgpu::Buffer,
    /// Copies media texture `.0` into the content texture (the preview).
    media_bind: Option<(u64, wgpu::BindGroup)>,
    vertices: wgpu::Buffer,
    vertex_count: u32,
    /// Soft edges as the shader needs them (rebuilt when the outline or settings change).
    soft: SoftCache,
    /// A mask's triangles with their opacity (made the first time the surface is a mask).
    mask_vertices: Option<wgpu::Buffer>,
    scene_uniform: wgpu::Buffer,
    scene_bind: wgpu::BindGroup,
    /// Pattern and scene clock: advances by the (React-adjusted) speed every second, so speed
    /// changes are smooth instead of jumping, and equals `time * speed` while the speed stays
    /// the same.
    phase: f64,
    last_time: Option<f32>,
    /// What a people source keeps between frames.
    fx: Option<Box<crate::people_fx::FxState>>,
    /// Head-coupled Scene: the smoothed eye (offset, height, distance).
    eye: Option<glam::Vec3>,
}

/// What [`Compositor::draw_overlays`] draws with.
struct OverlayPass {
    pipeline: wgpu::RenderPipeline,
    mask_pipeline: wgpu::RenderPipeline,
    edge_fade: EdgeFadePass,
}

/// The second set of GPU resources of a surface in a crossfade (its incoming look).
struct LayerGpu {
    gpu: SurfaceGpu,
    uniform: wgpu::Buffer,
    bind: Option<wgpu::BindGroup>,
    /// The mix of the last frame it was drawn in.
    mix: f32,
}

/// The passes that fill a surface's content texture.
struct Passes {
    gen_pipeline: wgpu::RenderPipeline,
    gen_layout: wgpu::BindGroupLayout,
    scene_pass: ScenePass,
    surf_layout: wgpu::BindGroupLayout,
    media_pipeline: wgpu::RenderPipeline,
    media_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    people: crate::people_fx::PeoplePass,
}

pub struct Compositor {
    passes: Passes,
    surf_pipeline: wgpu::RenderPipeline,
    /// Masks: black with a per-vertex opacity (Feather), in the same pass after the content.
    mask_pipeline: wgpu::RenderPipeline,
    crossfade: CrossfadePass,
    /// Projector edge fades, drawn last in each projector's pass.
    edge_fade: EdgeFadePass,
    surfaces: HashMap<u32, SurfaceGpu>,
    /// Incoming looks of surfaces in a crossfade.
    layers: HashMap<u32, LayerGpu>,
    /// Drawable walls' palette strips and hand cursors above "Don't light people", then the
    /// masks and edge fade again over them (single-sampled: drawn straight onto the output).
    overlay: OverlayPass,
    /// MSAA sample count of the surface pass: [`MSAA_SAMPLES`], or 1 without support.
    samples: u32,
    /// Per projector: the multisampled texture the surface pass draws into, and its size.
    msaa: HashMap<u32, ([u32; 2], wgpu::TextureView)>,
    /// Image files and camera pictures in use.
    pub media: Media,
}

fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    gpu::pipeline(
        device,
        PipelineDesc {
            label,
            module,
            entries: ["vs_main", "fs_main"],
            layout,
            buffers: &[],
            topology: wgpu::PrimitiveTopology::TriangleList,
            depth: DepthMode::None,
            format: COLOR_FORMAT,
            blend: None,
            samples: 1,
            constants: &[],
        },
    )
}

impl Compositor {
    pub fn new(device: &wgpu::Device) -> Self {
        let gen_module = device.create_shader_module(wgpu::include_wgsl!("shaders/generators.wgsl"));
        let gen_layout = gpu::bind_layout(device, false);
        let gen_pipeline = fullscreen_pipeline(device, "generators", &gen_module, &gen_layout);
        let media_module = device.create_shader_module(wgpu::include_wgsl!("shaders/media.wgsl"));
        let media_layout = gpu::bind_layout(device, true);
        let media_pipeline = fullscreen_pipeline(device, "media preview", &media_module, &media_layout);
        let msaa_ok =
            COLOR_FORMAT.guaranteed_format_features(device.features()).flags.sample_count_supported(MSAA_SAMPLES);
        let samples = if msaa_ok { MSAA_SAMPLES } else { 1 };
        let surf_module = crate::soft_edge::shader_module(device, "surface", include_str!("shaders/surface.wgsl"));
        let surf_layout = gpu::bind_layout(device, true);
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: 8,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 0,
                shader_location: 0,
            }],
        };
        let surface_pipeline = |label: &str, entry: &str, samples: u32| {
            gpu::pipeline(
                device,
                PipelineDesc {
                    label,
                    module: &surf_module,
                    entries: ["vs_main", entry],
                    layout: &surf_layout,
                    buffers: &[Some(vertex_layout.clone())],
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    depth: DepthMode::None,
                    format: COLOR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    samples,
                    constants: &[],
                },
            )
        };
        let surf_pipeline = surface_pipeline("surfaces", "fs_main", samples);
        let overlay_pipeline = surface_pipeline("drawable wall overlays", "fs_overlay", 1);
        let mask_module = device.create_shader_module(wgpu::include_wgsl!("shaders/mask.wgsl"));
        let mask_layout = wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 0, shader_location: 0 },
                wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32, offset: 8, shader_location: 1 },
            ],
        };
        let masks_pipeline = |samples: u32| {
            gpu::pipeline(
                device,
                PipelineDesc {
                    label: "masks",
                    module: &mask_module,
                    entries: ["vs_main", "fs_main"],
                    layout: &surf_layout,
                    buffers: &[Some(mask_layout.clone())],
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    depth: DepthMode::None,
                    format: COLOR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    samples,
                    constants: &[],
                },
            )
        };
        let mask_pipeline = masks_pipeline(samples);
        let overlay = OverlayPass {
            pipeline: overlay_pipeline,
            mask_pipeline: masks_pipeline(1),
            edge_fade: EdgeFadePass::new(device, 1),
        };
        Self {
            mask_pipeline,
            overlay,
            passes: Passes {
                gen_pipeline,
                gen_layout,
                scene_pass: ScenePass::new(device),
                surf_layout,
                media_pipeline,
                media_layout,
                sampler: gpu::linear_sampler(device),
                people: crate::people_fx::PeoplePass::new(device),
            },
            surf_pipeline,
            crossfade: CrossfadePass::new(device, vertex_layout, samples),
            edge_fade: EdgeFadePass::new(device, samples),
            surfaces: HashMap::new(),
            layers: HashMap::new(),
            samples,
            msaa: HashMap::new(),
            media: Media::default(),
        }
    }

    /// MSAA samples per pixel used for surface edges (1 when the GPU has no support).
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// The content render target of a surface (to save what a Drawable wall shows).
    pub fn content(&self, id: u32) -> Option<&RenderTarget> {
        self.surfaces.get(&id).map(|s| &s.content)
    }

    /// Content texture of a surface (for previews), if it has been rendered at least once. For
    /// image and camera surfaces it holds a copy of the picture.
    pub fn content_view(&self, id: u32) -> Option<&wgpu::TextureView> {
        self.surfaces.get(&id).map(|s| &s.content.view)
    }

    /// How an image file is doing (`None` before a surface first showed it).
    pub fn image_status(&self, path: &str) -> Option<ImageStatus> {
        self.media.image_status(path)
    }

    /// Drops GPU resources of surfaces that no longer exist.
    pub fn retain(&mut self, alive: impl Fn(u32) -> bool) {
        self.surfaces.retain(|id, _| alive(*id));
        self.layers.retain(|id, _| alive(*id));
    }

    /// Surfaces drawn with a second (incoming) look right now.
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Ends the crossfades that are over: a surface whose fade finished (it was mostly the
    /// incoming look) keeps the incoming look's resources, so its animation clock goes on; a
    /// fade that was called off drops them. Call before rendering a frame.
    pub fn retire_layers(&mut self, crossfades: &Crossfades) {
        let done: Vec<u32> = self.layers.keys().copied().filter(|id| !crossfades.contains_key(id)).collect();
        for id in done {
            let Some(layer) = self.layers.remove(&id) else { continue };
            if layer.mix >= 0.5 && self.surfaces.contains_key(&id) {
                self.surfaces.insert(id, layer.gpu);
            }
        }
    }

    /// Wipes the strokes of a Drawable wall. False if the surface has none.
    pub fn clear_drawing(&mut self, id: u32) -> bool {
        let mut cleared = false;
        for g in [self.surfaces.get_mut(&id), self.layers.get_mut(&id).map(|l| &mut l.gpu)].into_iter().flatten() {
            if let Some(fx) = g.fx.as_mut() {
                fx.drawing.clear();
                cleared = true;
            }
        }
        cleared
    }

    /// The strokes painted on a Drawable wall this session (content coordinates).
    pub fn drawing_strokes(&self, id: u32) -> Vec<lumencast_core::effects::Stroke> {
        self.surfaces.get(&id).and_then(|g| g.fx.as_ref()).map(|fx| fx.drawing.strokes().to_vec()).unwrap_or_default()
    }

    /// Drops the multisampled textures of projectors that no longer exist.
    pub fn retain_projectors(&mut self, alive: impl Fn(u32) -> bool) {
        self.msaa.retain(|id, _| alive(*id));
        self.edge_fade.retain(&alive);
        self.overlay.edge_fade.retain(alive);
    }

    /// Renders one projector's surfaces into its output texture.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        projector: &Projector,
        output: &RenderTarget,
        info: &FrameInfo,
    ) {
        // Content in list order, then the masks (pure black, so their opacity does not count).
        // A surface fading in from hidden is drawn too.
        let shown = |s: &Surface| s.enabled && (s.is_mask() || s.opacity > 0.0);
        let incoming = |s: &Surface| info.crossfades.get(&s.id).filter(|_| !s.is_mask());
        let visible: Vec<&Surface> = if projector.blackout {
            Vec::new()
        } else {
            projector.draw_order().filter(|s| shown(s) || incoming(s).is_some_and(|x| shown(&x.surface))).collect()
        };
        let aspect = projector.aspect();

        for s in &visible {
            if !self.surfaces.contains_key(&s.id) {
                let gpu = self.passes.make_surface_gpu(device);
                self.surfaces.insert(s.id, gpu);
            }
            let g = self.surfaces.get_mut(&s.id).expect("inserted above");
            if s.is_mask() {
                write_mask(device, queue, g, s, glam::Vec2::new(projector.width as f32, projector.height as f32));
                continue;
            }
            let (brightness, mirror) =
                self.passes.draw_content(device, queue, enc, &mut self.media, g, s, aspect, info);
            write_surface(queue, g, s, (brightness, mirror), aspect);
            let Some(xf) = incoming(s) else { continue };
            let layer = self.layers.entry(s.id).or_insert_with(|| LayerGpu {
                gpu: self.passes.make_surface_gpu(device),
                uniform: gpu::uniform_buffer::<CrossfadeUniform>(device),
                bind: None,
                mix: 0.0,
            });
            let b = &xf.surface;
            let (b_brightness, b_mirror) =
                self.passes.draw_content(device, queue, enc, &mut self.media, &mut layer.gpu, b, aspect, info);
            let alpha = |s: &Surface| if s.enabled { s.opacity.clamp(0.0, 1.0) } else { 0.0 };
            let flag = |m: bool| f32::from(u8::from(m));
            let u = CrossfadeUniform {
                inv_h: output_to_content(&s.shape).map_or([[0.0; 4]; 4], |h| h.to_gpu()),
                a: [alpha(s), brightness.clamp(0.0, 1.0), flag(mirror), 0.0],
                b: [alpha(b), b_brightness.clamp(0.0, 1.0), flag(b_mirror), 0.0],
                mix: [xf.mix, 0.0, 0.0, 0.0],
                soft: g.soft.get(s, reference_size(aspect)),
            };
            queue.write_buffer(&layer.uniform, 0, bytemuck::bytes_of(&u));
            let sampler = &self.passes.sampler;
            layer.bind =
                Some(self.crossfade.bind(device, &layer.uniform, &g.sample_view, &layer.gpu.sample_view, sampler));
            layer.mix = xf.mix;
        }

        if self.samples > 1 && self.msaa.get(&projector.id).is_none_or(|(size, _)| *size != output.size) {
            let view = gpu::msaa_view(device, output.size, self.samples);
            self.msaa.insert(projector.id, (output.size, view));
        }
        let fade = self.edge_fade.prepare(device, queue, projector);
        let mut pass = match self.msaa.get(&projector.id).filter(|_| self.samples > 1) {
            Some((_, msaa)) => gpu::begin_resolve_pass(enc, msaa, &output.view, wgpu::Color::BLACK),
            None => gpu::begin_pass(enc, &output.view, None, Some(wgpu::Color::BLACK)),
        };
        // Which pipeline is set: 0 surfaces, 1 crossfades, 2 masks.
        let mut current = None;
        for s in &visible {
            let g = &self.surfaces[&s.id];
            if g.vertex_count == 0 {
                continue;
            }
            let layer = incoming(s).and_then(|_| self.layers.get(&s.id)).and_then(|l| l.bind.as_ref());
            let (kind, pipeline) = match (s.is_mask(), layer.is_some()) {
                (true, _) => (2, &self.mask_pipeline),
                (false, true) => (1, &self.crossfade.pipeline),
                (false, false) => (0, &self.surf_pipeline),
            };
            if current != Some(kind) {
                pass.set_pipeline(pipeline);
                current = Some(kind);
            }
            pass.set_bind_group(0, layer.unwrap_or(&g.surf_bind), &[]);
            match (&g.mask_vertices, s.is_mask()) {
                (Some(buffer), true) => pass.set_vertex_buffer(0, buffer.slice(..)),
                _ => pass.set_vertex_buffer(0, g.vertices.slice(..)),
            }
            pass.draw(0..g.vertex_count, 0..1);
        }
        if fade {
            self.edge_fade.draw(&mut pass, projector.id);
        }
    }
}

impl Compositor {
    /// After "Don't light people" darkened projector `projector`'s output: draws its Drawable
    /// walls' palette strips and hand cursors again on top (so a hand reaching for a swatch never
    /// erases it), then its masks and edge fade over them as in the surface pass. The paint stays
    /// under the people mask. Nothing happens without a Drawable wall overlay.
    pub fn draw_overlays(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        projector: &Projector,
        output: &RenderTarget,
    ) {
        if projector.blackout {
            return;
        }
        let shown = |s: &Surface| s.enabled && (s.is_mask() || s.opacity > 0.0);
        let visible: Vec<&Surface> = projector.draw_order().filter(|s| shown(s)).collect();
        let mut binds = Vec::new();
        for s in visible.iter().filter(|s| matches!(s.source.kind, lumencast_core::SourceKind::Drawing(_))) {
            let Some(g) = self.surfaces.get(&s.id).filter(|g| g.vertex_count > 0) else { continue };
            let Some(view) = g.fx.as_ref().and_then(|fx| fx.overlay()) else { continue };
            let bind =
                gpu::bind_group(device, &self.passes.surf_layout, &g.surf_uniform, Some((view, &self.passes.sampler)));
            binds.push((s.id, bind));
        }
        if binds.is_empty() {
            return;
        }
        let fade = self.overlay.edge_fade.prepare(device, queue, projector);
        let mut pass = gpu::begin_pass(enc, &output.view, None, None);
        pass.set_pipeline(&self.overlay.pipeline);
        for (id, bind) in &binds {
            let g = &self.surfaces[id];
            pass.set_bind_group(0, bind, &[]);
            pass.set_vertex_buffer(0, g.vertices.slice(..));
            pass.draw(0..g.vertex_count, 0..1);
        }
        pass.set_pipeline(&self.overlay.mask_pipeline);
        for s in visible.iter().filter(|s| s.is_mask()) {
            let Some(g) = self.surfaces.get(&s.id).filter(|g| g.vertex_count > 0) else { continue };
            pass.set_bind_group(0, &g.surf_bind, &[]);
            match &g.mask_vertices {
                Some(buffer) => pass.set_vertex_buffer(0, buffer.slice(..)),
                None => pass.set_vertex_buffer(0, g.vertices.slice(..)),
            }
            pass.draw(0..g.vertex_count, 0..1);
        }
        if fade {
            self.overlay.edge_fade.draw(&mut pass, projector.id);
        }
    }
}

impl Passes {
    fn make_surface_gpu(&self, device: &wgpu::Device) -> SurfaceGpu {
        let content = RenderTarget::new(device, CONTENT_SIZE, false);
        let gen_uniform = gpu::uniform_buffer::<GenUniform>(device);
        let gen_bind = gpu::bind_group(device, &self.gen_layout, &gen_uniform, None);
        let surf_uniform = gpu::uniform_buffer::<SurfaceUniform>(device);
        let surf_bind = gpu::bind_group(device, &self.surf_layout, &surf_uniform, Some((&content.view, &self.sampler)));
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("surface vertices"),
            size: (MAX_VERTS * 8) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (scene_uniform, scene_bind) = self.scene_pass.uniforms(device);
        let sample_view = content.view.clone();
        SurfaceGpu {
            content,
            gen_uniform,
            gen_bind,
            surf_uniform,
            surf_bind,
            bound: None,
            sample_view,
            media_uniform: gpu::uniform_buffer::<MediaUniform>(device),
            media_bind: None,
            vertices,
            vertex_count: 0,
            soft: SoftCache::default(),
            mask_vertices: None,
            scene_uniform,
            scene_bind,
            phase: 0.0,
            last_time: None,
            fx: None,
            eye: None,
        }
    }

    /// Fills `g`'s content texture with what `s` shows (or binds its picture) and returns the
    /// brightness after React and whether the picture is mirrored.
    #[allow(clippy::too_many_arguments)]
    fn draw_content(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        media: &mut Media,
        g: &mut SurfaceGpu,
        s: &Surface,
        aspect: f32,
        info: &FrameInfo,
    ) -> (f32, bool) {
        if s.source.kind.follows_people() {
            let looks = Looks::of(s, info.live);
            self.draw_people(device, queue, enc, media, g, s, info);
            return (looks.brightness, false);
        }
        let picture = match &s.source.kind {
            SourceKind::Pattern | SourceKind::Scene { .. } => None,
            SourceKind::Video { path, loop_mode, speed } => {
                media.video(device, queue, path, *loop_mode, *speed, info.time).map(|t| (t.id, t.view.clone()))
            }
            SourceKind::Silhouette(_)
            | SourceKind::FollowSpot(_)
            | SourceKind::Footsteps(_)
            | SourceKind::Drawing(_) => None,
            SourceKind::Image { path } => media.image(device, queue, path).map(|t| (t.id, t.view.clone())),
            SourceKind::Camera { .. } => info.live.frames.get(&s.id).map(|f| {
                let t = media.camera(device, queue, f);
                (t.id, t.view.clone())
            }),
        };
        // While a new image loads, keep showing whatever picture the surface had.
        let keep = picture.is_none()
            && match &s.source.kind {
                SourceKind::Image { path } => media.is_loading(path),
                SourceKind::Video { path, .. } => {
                    matches!(media.video_status(path), None | Some(crate::video::VideoStatus::Opening))
                }
                _ => false,
            };
        let looks = Looks::of(s, info.live);
        let mirror = picture.is_some() && matches!(s.source.kind, SourceKind::Camera { mirror: true, .. });
        match &picture {
            Some((id, view)) => {
                if g.bound != Some(*id) {
                    let source = Some((view, &self.sampler));
                    g.surf_bind = gpu::bind_group(device, &self.surf_layout, &g.surf_uniform, source);
                    g.bound = Some(*id);
                    g.sample_view = view.clone();
                }
                if g.media_bind.as_ref().map(|b| b.0) != Some(*id) {
                    let source = Some((view, &self.sampler));
                    g.media_bind = Some((*id, gpu::bind_group(device, &self.media_layout, &g.media_uniform, source)));
                }
                let params = [f32::from(u8::from(mirror)), 0.0, 0.0, 0.0];
                queue.write_buffer(&g.media_uniform, 0, bytemuck::bytes_of(&MediaUniform { params }));
                let bind = &g.media_bind.as_ref().expect("set above").1;
                let mut pass = gpu::begin_pass(enc, &g.content.view, None, Some(wgpu::Color::BLACK));
                pass.set_pipeline(&self.media_pipeline);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
            None if keep && g.bound.is_some() => {}
            None => {
                if g.bound.is_some() {
                    let source = Some((&g.content.view, &self.sampler));
                    g.surf_bind = gpu::bind_group(device, &self.surf_layout, &g.surf_uniform, source);
                    g.bound = None;
                    g.sample_view = g.content.view.clone();
                }
                if let Some(scene) = looks.scene {
                    let time = advance(g, info.time, looks.speed);
                    let followed = follow_viewer(g, s, info);
                    let u = SceneUniform::new(
                        followed.as_ref().unwrap_or(s),
                        aspect,
                        scene,
                        time,
                        info.frame,
                        CONTENT_SIZE,
                    );
                    queue.write_buffer(&g.scene_uniform, 0, bytemuck::bytes_of(&u));
                    self.scene_pass.draw(enc, &g.content.view, &g.scene_bind, scene.preset);
                } else {
                    write_generator(queue, g, s, &looks, info);
                    let mut pass = gpu::begin_pass(enc, &g.content.view, None, Some(wgpu::Color::BLACK));
                    pass.set_pipeline(&self.gen_pipeline);
                    pass.set_bind_group(0, &g.gen_bind, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
        (looks.brightness, mirror)
    }
}

impl Passes {
    /// Draws a people source into `g`'s content texture (with its backdrop, if it has one).
    #[allow(clippy::too_many_arguments)]
    fn draw_people(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        media: &mut Media,
        g: &mut SurfaceGpu,
        s: &Surface,
        info: &FrameInfo,
    ) {
        use lumencast_core::effects::{Backdrop, VideoLoop};
        if g.bound.is_some() {
            let source = Some((&g.content.view, &self.sampler));
            g.surf_bind = gpu::bind_group(device, &self.surf_layout, &g.surf_uniform, source);
            g.bound = None;
            g.sample_view = g.content.view.clone();
        }
        let backdrop = match &s.source.kind {
            SourceKind::Silhouette(fx) => match &fx.backdrop {
                Backdrop::Image { path } => media.image(device, queue, path).map(|t| t.view.clone()),
                Backdrop::Video { path } => {
                    media.video(device, queue, path, VideoLoop::Loop, 1.0, info.time).map(|t| t.view.clone())
                }
                Backdrop::Pattern => None,
            },
            _ => None,
        };
        let st = g.fx.get_or_insert_with(|| Box::new(self.people.state(device)));
        if crate::people_fx::FxState::wants_pattern_backdrop(s) {
            let target = st.backdrop.get_or_insert_with(|| RenderTarget::new(device, CONTENT_SIZE, false));
            let src = &s.source;
            let gen = GenUniform {
                time: info.time * src.speed,
                frame: info.frame,
                resolution: [CONTENT_SIZE[0] as f32, CONTENT_SIZE[1] as f32],
                color_a: [src.color_a[0], src.color_a[1], src.color_a[2], 1.0],
                color_b: [src.color_b[0], src.color_b[1], src.color_b[2], 1.0],
                mode: src.pattern.shader_index(),
                speed: 1.0,
                scale: src.scale,
                gain: 1.0,
            };
            queue.write_buffer(&g.gen_uniform, 0, bytemuck::bytes_of(&gen));
            let mut pass = gpu::begin_pass(enc, &target.view, None, Some(wgpu::Color::BLACK));
            pass.set_pipeline(&self.gen_pipeline);
            pass.set_bind_group(0, &g.gen_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let input = crate::people_fx::FxInput {
            project: info.project,
            people: &info.live.people,
            time: f64::from(info.time),
            brightness: 1.0,
            backdrop: backdrop.as_ref(),
        };
        self.people.draw(device, queue, enc, st, s, &input, &g.content.view);
    }
}

/// A surface's look after React to movement: brightness for every source, speed and size for
/// patterns and scenes (a scene's size is its depth; its punch follows the brightness). Each
/// runs from `rest` x its value (nothing moves) to the value itself.
struct Looks {
    brightness: f32,
    speed: f32,
    scale: f32,
    scene: Option<SceneLook>,
}

impl Looks {
    fn of(s: &Surface, live: &LiveInputs) -> Self {
        let src = &s.source;
        let mut looks = Looks { brightness: 1.0, speed: src.speed, scale: src.scale, scene: SceneLook::of(src) };
        if let Some(react) = s.active_react() {
            let level = react.level(live.movement.get(&s.id).copied().unwrap_or(0.0));
            let animated = src.kind.animated();
            match (react.target, looks.scene.as_mut()) {
                (ReactTarget::Brightness, scene) => {
                    looks.brightness = level;
                    if let Some(scene) = scene {
                        scene.punch *= level;
                    }
                }
                (ReactTarget::Speed, _) if animated => looks.speed *= level,
                (ReactTarget::Size, Some(scene)) => scene.depth *= level,
                (ReactTarget::Size, None) if animated => looks.scale = (looks.scale * level).max(SCALE_MIN),
                _ => {}
            }
        }
        looks
    }
}

/// Head-coupled Scene: a copy of `s` whose viewer is the primary viewer's head (smoothed), when
/// the surface follows viewers, someone is tracked and the surface's place in the room is known.
/// Otherwise `None` (the fixed viewer is used).
fn follow_viewer(g: &mut SurfaceGpu, s: &Surface, info: &FrameInfo) -> Option<Surface> {
    if !s.world.follow_viewer {
        g.eye = None;
        return None;
    }
    let people = &info.live.people;
    let head = people.primary().map(|p| p.head.unwrap_or(p.feet + glam::Vec3::Y * 1.6));
    let target = head.and_then(|h| lumencast_core::people::viewer_from_head(info.project, s.id, h));
    let Some((viewer, size)) = target else {
        g.eye = None;
        return None;
    };
    let now = glam::Vec3::new(viewer.offset, viewer.height, viewer.distance);
    // Smooth over about 0.1 s; the people frame is already predicted ahead.
    let eye = g.eye.map_or(now, |prev| prev.lerp(now, 0.35));
    g.eye = Some(eye);
    let mut out = s.clone();
    out.world.size = Some(size);
    out.world.viewer = lumencast_core::Viewer { offset: eye.x, height: eye.y, distance: eye.z };
    Some(out)
}

/// Advances a surface's pattern or scene clock to `time` at `speed` and returns it.
fn advance(g: &mut SurfaceGpu, time: f32, speed: f32) -> f32 {
    let dt = match g.last_time {
        Some(prev) => (time - prev).max(0.0),
        None => time.max(0.0),
    };
    g.last_time = Some(time);
    g.phase += f64::from(dt) * f64::from(speed);
    g.phase as f32
}

fn write_generator(queue: &wgpu::Queue, g: &mut SurfaceGpu, s: &Surface, looks: &Looks, info: &FrameInfo) {
    let time = advance(g, info.time, looks.speed);
    let src = &s.source;
    // An image or camera surface without a picture shows a dim test card.
    let placeholder = src.kind != SourceKind::Pattern;
    let pattern = if placeholder { Pattern::TestCard } else { src.pattern };
    let gen = GenUniform {
        time,
        frame: info.frame,
        resolution: [CONTENT_SIZE[0] as f32, CONTENT_SIZE[1] as f32],
        color_a: [src.color_a[0], src.color_a[1], src.color_a[2], 1.0],
        color_b: [src.color_b[0], src.color_b[1], src.color_b[2], 1.0],
        mode: pattern.shader_index(),
        speed: 1.0,
        scale: looks.scale,
        gain: if placeholder { PLACEHOLDER_GAIN } else { 1.0 },
    };
    queue.write_buffer(&g.gen_uniform, 0, bytemuck::bytes_of(&gen));
}

/// A mask's triangles, grown and feathered in pixels of an output of `size`.
fn write_mask(device: &wgpu::Device, queue: &wgpu::Queue, g: &mut SurfaceGpu, s: &Surface, size: glam::Vec2) {
    use crate::mask_edge::{mask_mesh, max_mask_vertices, MaskVertex};
    const MAX_MASK_VERTS: usize = max_mask_vertices(lumencast_core::command::MAX_POINTS);
    let buffer = g.mask_vertices.get_or_insert_with(|| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mask vertices"),
            size: (MAX_MASK_VERTS * std::mem::size_of::<MaskVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    });
    let mut mesh = mask_mesh(s.shape.points(), size, s.mask_edge);
    mesh.truncate(MAX_MASK_VERTS - MAX_MASK_VERTS % 3);
    if !mesh.is_empty() {
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(&mesh));
    }
    g.vertex_count = mesh.len() as u32;
}

/// Writes a surface's uniforms (`look` = brightness and mirror; `aspect` measures soft edges)
/// and triangles.
fn write_surface(queue: &wgpu::Queue, g: &mut SurfaceGpu, s: &Surface, (brightness, mirror): (f32, bool), aspect: f32) {
    // A degenerate shape gets a zero matrix, which the shader discards entirely.
    let inv_h = output_to_content(&s.shape).map_or([[0.0; 4]; 4], |h| h.to_gpu());
    // A mask is opaque black: its content times a brightness of 0.
    let (opacity, brightness) = if s.is_mask() { (1.0, 0.0) } else { (s.opacity, brightness) };
    let params = [opacity.clamp(0.0, 1.0), brightness.clamp(0.0, 1.0), f32::from(u8::from(mirror)), 0.0];
    let soft = g.soft.get(s, reference_size(aspect));
    queue.write_buffer(&g.surf_uniform, 0, bytemuck::bytes_of(&SurfaceUniform { inv_h, params, soft }));

    let mut tris = triangulate(s.shape.points());
    tris.truncate(MAX_VERTS - MAX_VERTS % 3);
    let flat: Vec<[f32; 2]> = tris.iter().map(|p| p.to_array()).collect();
    queue.write_buffer(&g.vertices, 0, bytemuck::cast_slice(&flat));
    g.vertex_count = flat.len() as u32;
}

#[cfg(test)]
mod generator_shader_tests {
    #[test]
    fn rings_and_pulse_use_both_colours_and_pulse_uses_size() {
        let wgsl = include_str!("shaders/generators.wgsl");
        let rings = wgsl.split("fn rings").nth(1).unwrap().split("fn stripes").next().unwrap();
        assert!(rings.contains("ring = u.color_b.rgb"), "rings alternate colour B");
        assert!(!rings.contains("u.color_b.rgb * 0.0"), "colour B is not just multiplied by zero");
        let pulse = wgsl.split("fn pulse").nth(1).unwrap().split("fn outline_grid").next().unwrap();
        assert!(pulse.contains("mix(u.color_b.rgb, u.color_a.rgb"), "pulse blends the two colours");
        assert!(pulse.contains("radius = clamp(0.12 * s"), "pulse size follows the scale uniform");
        assert!(wgsl.contains("pulse(in.uv, t, s)"));
    }
}
