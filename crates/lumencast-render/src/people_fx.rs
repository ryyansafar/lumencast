//! The sources that follow people (Silhouette, Follow spot, Footsteps, Drawable wall), drawn
//! into a surface's content texture from the frame's [`PeopleFrame`].
//!
//! A Silhouette keeps a few small simulation textures per surface (512 x 288): the person mask in
//! the surface's content space (smoothed over time, with its motion and a wide blur), an echo ring
//! of 12 past masks, a wave simulation for Ripples and a particle feedback buffer. The camera's
//! mask is mapped onto the surface with [`FxMapping`]: the camera's picture (or a crop of it)
//! covers the surface without calibration, or the room's geometry places it exactly once the
//! camera is calibrated. Follow spot and Footsteps are drawn in one pass from a list of spots or
//! prints; a Drawable wall paints segments into a canvas that fades or persists. Everything
//! outside an effect is black (no light).

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use lumencast_core::effects::{
    Backdrop, Drawing, DrawingFx, FollowSpotFx, Footsteps, FootstepsFx, FxMapping, HandSample, PalettePos,
    SilhouetteFx, SilhouetteStyle, SpotAt, ECHO_COPIES, MAX_SWATCHES,
};
use lumencast_core::people::{CameraPeople, Plane, LEFT_WRIST, RIGHT_WRIST};
use lumencast_core::{PeopleFrame, Project, SourceKind, Surface};

use crate::gpu::{self, DepthMode, PipelineDesc, COLOR_FORMAT};

/// Size of the simulation textures.
pub const FX_SIZE: [u32; 2] = [512, 288];
/// Size of the echo copies.
const ECHO_SIZE: [u32; 2] = [256, 144];
const SIM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const ECHO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Most spots, prints (two slots each) or segments (two slots each) per frame.
const ITEMS: usize = 128;
/// The Drawable wall's palette swatches live in the last [`MAX_SWATCHES`] item slots, so segments
/// (which fill from the start) and the palette never share a slot in one uniform write.
const SWATCH_BASE: usize = ITEMS - MAX_SWATCHES;
/// Wave steps per frame.
const WAVE_STEPS: usize = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FxUniform {
    head: [[f32; 4]; 19],
    items: [[f32; 4]; ITEMS],
}

const P0: usize = 3;
const COLOR_A: usize = 10;
const COLOR_B: usize = 11;
const AGES: usize = 12;
const P7: usize = 15;
const COUNTS: usize = 16;
/// Drawable wall: brush style, spread, drips, palette count.
const DRAW0: usize = 17;
/// Drawable wall: palette position, palette on, frame, unused.
const DRAW1: usize = 18;
/// Head slots the Drawable wall's hand cursors use (p1..p6 and the echo ages).
const CURSOR_SLOTS: [usize; 9] = [4, 5, 6, 7, 8, 9, 12, 13, 14];

fn texture(device: &wgpu::Device, size: [u32; 2], format: wgpu::TextureFormat, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("people fx"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Two textures used in turn (read last frame's, write this frame's).
struct PingPong {
    views: [wgpu::TextureView; 2],
    _textures: [wgpu::Texture; 2],
    current: usize,
}

impl PingPong {
    /// Two cleared textures (wgpu zero-initialises them).
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let textures = [texture(device, size, SIM_FORMAT, 1), texture(device, size, SIM_FORMAT, 1)];
        let views = [0, 1].map(|i| textures[i].create_view(&wgpu::TextureViewDescriptor::default()));
        Self { views, _textures: textures, current: 0 }
    }

    fn read(&self) -> &wgpu::TextureView {
        &self.views[self.current]
    }

    fn write(&self) -> &wgpu::TextureView {
        &self.views[1 - self.current]
    }

    fn flip(&mut self) {
        self.current = 1 - self.current;
    }
}

struct Echo {
    _texture: wgpu::Texture,
    layers: Vec<wgpu::TextureView>,
    array: wgpu::TextureView,
    /// When each copy was made (negative: empty).
    born: [f64; ECHO_COPIES],
    head: usize,
    last: f64,
}

/// What a people source keeps between frames on one surface.
pub struct FxState {
    uniform: wgpu::Buffer,
    kind: u8,
    sil: Option<PingPong>,
    wave: Option<PingPong>,
    parts: Option<PingPong>,
    canvas: Option<PingPong>,
    echo: Option<Echo>,
    mask: Option<(wgpu::Texture, wgpu::TextureView, [u32; 2], u64)>,
    /// The Pattern backdrop of a Reveal or distorted Ripples.
    pub(crate) backdrop: Option<crate::gpu::RenderTarget>,
    last_time: Option<f64>,
    pub footsteps: Footsteps,
    pub drawing: Drawing,
    drawn_generation: u64,
    /// Smoothed hand tips of a drawing camera.
    tips: lumencast_core::hand_tip::TipTracker,
    /// A Drawable wall's palette strip and hand cursors alone (coverage in alpha), drawn again
    /// above "Don't light people" so a hand reaching for a swatch never erases it.
    overlay: Option<crate::gpu::RenderTarget>,
    /// The overlay holds this frame's strip or cursors.
    overlay_on: bool,
}

fn kind_key(kind: &SourceKind) -> u8 {
    match kind {
        SourceKind::Silhouette(_) => 1,
        SourceKind::FollowSpot(_) => 2,
        SourceKind::Footsteps(_) => 3,
        SourceKind::Drawing(_) => 4,
        _ => 0,
    }
}

/// The pipelines and shared resources of the people effects.
pub struct PeoplePass {
    layout: wgpu::BindGroupLayout,
    pipelines: HashMap<&'static str, wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    blank: wgpu::TextureView,
    blank_array: wgpu::TextureView,
}

/// Everything a people source needs to draw one frame.
pub struct FxInput<'a> {
    pub project: &'a Project,
    pub people: &'a PeopleFrame,
    pub time: f64,
    pub brightness: f32,
    /// The texture shown through a Reveal or distorted Ripples (image or video), if any.
    pub backdrop: Option<&'a wgpu::TextureView>,
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex = |binding, dim| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    };
    let d2 = wgpu::TextureViewDimension::D2;
    let entries = [
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        tex(1, d2),
        tex(2, d2),
        tex(3, d2),
        tex(4, d2),
        tex(5, wgpu::TextureViewDimension::D2Array),
        wgpu::BindGroupLayoutEntry {
            binding: 6,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("people fx"), entries: &entries })
}

impl PeoplePass {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/people.wgsl"));
        let layout = layout(device);
        let mut pipelines = HashMap::new();
        let targets: [(&'static str, wgpu::TextureFormat); 10] = [
            ("fs_mask", SIM_FORMAT),
            ("fs_echo_copy", ECHO_FORMAT),
            ("fs_wave", SIM_FORMAT),
            ("fs_particles", SIM_FORMAT),
            ("fs_silhouette", COLOR_FORMAT),
            ("fs_spots", COLOR_FORMAT),
            ("fs_steps", COLOR_FORMAT),
            ("fs_draw", SIM_FORMAT),
            ("fs_draw_show", COLOR_FORMAT),
            ("fs_draw_overlay", COLOR_FORMAT),
        ];
        for (entry, format) in targets {
            let p = gpu::pipeline(
                device,
                PipelineDesc {
                    label: entry,
                    module: &module,
                    entries: ["vs_main", entry],
                    layout: &layout,
                    buffers: &[],
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    depth: DepthMode::None,
                    format,
                    blend: None,
                    samples: 1,
                    constants: &[],
                },
            );
            pipelines.insert(entry, p);
        }
        let blank = texture(device, [1, 1], SIM_FORMAT, 1).create_view(&wgpu::TextureViewDescriptor::default());
        let blank_array = texture(device, [1, 1], ECHO_FORMAT, 1).create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self { layout, pipelines, sampler: gpu::linear_sampler(device), blank, blank_array }
    }

    pub fn state(&self, device: &wgpu::Device) -> FxState {
        FxState {
            uniform: gpu::uniform_buffer::<FxUniform>(device),
            kind: 0,
            sil: None,
            wave: None,
            parts: None,
            canvas: None,
            echo: None,
            mask: None,
            backdrop: None,
            last_time: None,
            footsteps: Footsteps::default(),
            drawing: Drawing::default(),
            drawn_generation: 0,
            tips: Default::default(),
            overlay: None,
            overlay_on: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pass(
        &self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        entry: &str,
        target: &wgpu::TextureView,
        uniform: &wgpu::Buffer,
        tex: [Option<&wgpu::TextureView>; 4],
        echoes: Option<&wgpu::TextureView>,
    ) {
        let t = |i: usize| wgpu::BindingResource::TextureView(tex[i].unwrap_or(&self.blank));
        let entries = [
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: t(0) },
            wgpu::BindGroupEntry { binding: 2, resource: t(1) },
            wgpu::BindGroupEntry { binding: 3, resource: t(2) },
            wgpu::BindGroupEntry { binding: 4, resource: t(3) },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(echoes.unwrap_or(&self.blank_array)),
            },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.sampler) },
        ];
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(entry),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = gpu::begin_pass(enc, target, None, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipelines[entry]);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Draws people source `s` into `content` for this frame.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        st: &mut FxState,
        s: &Surface,
        input: &FxInput,
        content: &wgpu::TextureView,
    ) {
        let key = kind_key(&s.source.kind);
        if st.kind != key {
            *st = self.state(device);
            st.kind = key;
        }
        let dt = st.last_time.map_or(1.0 / 60.0, |t| (input.time - t).clamp(0.0, 0.25));
        st.last_time = Some(input.time);
        st.overlay_on = false;
        let Some(view) = s.source.kind.camera_view() else { return };
        let draw = crate::people_draw::drawing_camera(input.project, s);
        let camera = input.people.camera(draw.map_or(view.camera.as_deref(), |d| d.camera.as_deref()));
        let mapping = match draw {
            Some(d) => {
                let aspect = camera.map_or(16.0 / 9.0, |c| c.aspect);
                FxMapping::drawing(input.project, s, view, d.camera.as_deref(), aspect)
            }
            None => FxMapping::of(input.project, s, view, camera),
        };
        let aspect = surface_aspect(input.project, s);
        let mut u = base_uniform(s, &mapping, input, dt as f32, aspect);
        match &s.source.kind {
            SourceKind::Silhouette(fx) => self.silhouette(device, queue, enc, st, fx, camera, &mut u, input, content),
            SourceKind::FollowSpot(fx) => {
                spot_items(fx, &mapping, camera, input.people, &mut u);
                queue.write_buffer(&st.uniform, 0, bytemuck::bytes_of(&u));
                self.pass(device, enc, "fs_spots", content, &st.uniform, [None; 4], None);
            }
            SourceKind::Footsteps(fx) => {
                step_items(fx, &mapping, camera, input, st, &mut u);
                queue.write_buffer(&st.uniform, 0, bytemuck::bytes_of(&u));
                self.pass(device, enc, "fs_steps", content, &st.uniform, [None; 4], None);
            }
            SourceKind::Drawing(fx) => {
                self.drawing(device, queue, enc, st, (s, fx), &mapping, camera, &mut u, input, content)
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn silhouette(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        st: &mut FxState,
        fx: &SilhouetteFx,
        camera: Option<&CameraPeople>,
        u: &mut FxUniform,
        input: &FxInput,
        content: &wgpu::TextureView,
    ) {
        silhouette_uniform(fx, u);
        let mask = camera.and_then(|c| c.mask.as_ref());
        if let Some(m) = mask.filter(|m| m.width > 0 && m.height > 0 && m.alpha.len() >= (m.width * m.height) as usize)
        {
            let size = [m.width, m.height];
            if st.mask.as_ref().is_none_or(|(_, _, s, _)| *s != size) {
                let t = texture(device, size, ECHO_FORMAT, 1);
                let v = t.create_view(&wgpu::TextureViewDescriptor::default());
                st.mask = Some((t, v, size, u64::MAX));
            }
            let (tex, _, _, counter) = st.mask.as_mut().expect("set above");
            if *counter != m.counter {
                queue.write_texture(
                    tex.as_image_copy(),
                    &m.alpha[..(m.width * m.height) as usize],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(m.width),
                        rows_per_image: Some(m.height),
                    },
                    wgpu::Extent3d { width: m.width, height: m.height, depth_or_array_layers: 1 },
                );
                *counter = m.counter;
            }
            u.head[P0 + 1][3] = 1.0;
        } else {
            u.head[P0 + 1][3] = 0.0;
        }
        let needs_echo = fx.style == SilhouetteStyle::Echoes || fx.echo;
        let sil = st.sil.get_or_insert_with(|| PingPong::new(device, FX_SIZE));
        if needs_echo && st.echo.is_none() {
            let t = texture(device, ECHO_SIZE, ECHO_FORMAT, ECHO_COPIES as u32);
            let layers = (0..ECHO_COPIES as u32)
                .map(|i| {
                    t.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_array_layer: i,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect();
            let array = t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
            st.echo = Some(Echo { _texture: t, layers, array, born: [-1.0; ECHO_COPIES], head: 0, last: -1e9 });
        }
        if let Some(e) = &st.echo {
            for (i, born) in e.born.iter().enumerate() {
                u.head[AGES + i / 4][i % 4] = if *born < 0.0 { -1.0 } else { (input.time - born) as f32 };
            }
        }
        queue.write_buffer(&st.uniform, 0, bytemuck::bytes_of(u));
        let mask_view = st.mask.as_ref().map(|m| &m.1);
        self.pass(device, enc, "fs_mask", sil.write(), &st.uniform, [None, Some(sil.read()), mask_view, None], None);
        sil.flip();
        let sil_view = sil.read();
        if needs_echo {
            if let Some(e) = st.echo.as_mut() {
                let interval = f64::from(fx.trail) / ECHO_COPIES as f64;
                if input.time - e.last >= interval {
                    let i = e.head;
                    self.pass(
                        device,
                        enc,
                        "fs_echo_copy",
                        &e.layers[i],
                        &st.uniform,
                        [Some(sil_view), None, None, None],
                        None,
                    );
                    e.born[i] = input.time;
                    e.head = (i + 1) % ECHO_COPIES;
                    e.last = input.time;
                }
            }
        }
        let wave = (fx.style == SilhouetteStyle::Ripples)
            .then(|| st.wave.get_or_insert_with(|| PingPong::new(device, FX_SIZE)));
        if let Some(w) = wave {
            for _ in 0..WAVE_STEPS {
                self.pass(
                    device,
                    enc,
                    "fs_wave",
                    w.write(),
                    &st.uniform,
                    [Some(sil_view), Some(w.read()), None, None],
                    None,
                );
                w.flip();
            }
        }
        let parts = (fx.style == SilhouetteStyle::Particles)
            .then(|| st.parts.get_or_insert_with(|| PingPong::new(device, FX_SIZE)));
        if let Some(p) = parts {
            self.pass(
                device,
                enc,
                "fs_particles",
                p.write(),
                &st.uniform,
                [Some(sil_view), Some(p.read()), None, None],
                None,
            );
            p.flip();
        }
        let backdrop = input.backdrop.or_else(|| st.backdrop.as_ref().map(|b| &b.view));
        let tex =
            [Some(sil_view), st.wave.as_ref().map(PingPong::read), st.parts.as_ref().map(PingPong::read), backdrop];
        self.pass(device, enc, "fs_silhouette", content, &st.uniform, tex, st.echo.as_ref().map(|e| &e.array));
    }

    #[allow(clippy::too_many_arguments)]
    fn drawing(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        st: &mut FxState,
        (s, fx): (&Surface, &DrawingFx),
        mapping: &FxMapping,
        camera: Option<&CameraPeople>,
        u: &mut FxUniform,
        input: &FxInput,
        content: &wgpu::TextureView,
    ) {
        let draw = crate::people_draw::drawing_camera(input.project, s);
        let hands = match draw {
            Some(d) => crate::people_draw::camera_samples(
                d,
                input.project,
                s,
                fx,
                mapping,
                camera,
                input.people,
                &mut st.tips,
                input.time,
            ),
            None => hand_samples(fx, mapping, camera, input.people),
        };
        let opts = lumencast_core::effects::PaintOpts {
            hold: fx.hold,
            continuous: fx.style.continuous(),
            palette: fx.palette.on.then_some(&fx.palette),
            fallback: [s.source.color_a, s.source.color_b],
        };
        st.drawing.update(&hands, input.time, &opts);
        let cursors = match draw {
            Some(d) if d.cursor => {
                crate::people_draw::cursors(&hands, &st.drawing, fx.brush / mapping.size.y.max(0.05))
            }
            _ => Vec::new(),
        };
        st.drawing.forget_faded(input.time, fx.fade);
        let fresh = st.generation_changed();
        let canvas = st.canvas.get_or_insert_with(|| PingPong::new(device, FX_SIZE));
        let segments = st.drawing.take_segments();
        let width = fx.brush / mapping.size.y.max(0.05);
        // Segments fill the start of `items`; the palette swatches sit in a reserved tail so one
        // uniform write serves both the draw and show passes (queue writes are not interleaved
        // with the passes between them).
        let n = segments.len().min(SWATCH_BASE / 2);
        for (i, seg) in segments.iter().take(n).enumerate() {
            u.items[2 * i] = [seg.a.x, seg.a.y, seg.b.x, seg.b.y];
            u.items[2 * i + 1] = [width, seg.rgb[0], seg.rgb[1], seg.rgb[2]];
        }
        let dt = u.head[P0][1];
        let decay = if fresh {
            0.0
        } else if fx.fade <= 0.0 {
            1.0
        } else {
            (-dt * 3.0 / fx.fade).exp()
        };
        let colour = crate::people_draw::cursor_colour(s.source.color_a, s.source.color_b) as f32;
        u.head[COUNTS] = [cursors.len() as f32, colour, n as f32, decay];
        let swatches = fx.palette.shown();
        let flag = |b: bool| f32::from(u8::from(b));
        // A frame tick so the spray grain shifts frame to frame (so held paint fills in).
        let frame_tick = (input.time * 30.0).rem_euclid(4096.0) as f32;
        u.head[DRAW0] = [flag(fx.style.continuous()), fx.spread, flag(fx.drips), swatches.len() as f32];
        u.head[DRAW1] = [flag(fx.palette.position == PalettePos::Top), flag(fx.palette.on), frame_tick, 0.0];
        for (slot, c) in CURSOR_SLOTS.iter().zip(&cursors) {
            u.head[*slot] = *c;
        }
        if fx.palette.on && !swatches.is_empty() {
            let active = st.drawing.swatch_active(swatches.len());
            for (i, (c, &on)) in swatches.iter().zip(&active).enumerate() {
                u.items[SWATCH_BASE + i] = [c[0], c[1], c[2], flag(on)];
            }
        }
        queue.write_buffer(&st.uniform, 0, bytemuck::bytes_of(u));
        self.pass(device, enc, "fs_draw", canvas.write(), &st.uniform, [None, Some(canvas.read()), None, None], None);
        canvas.flip();
        self.pass(device, enc, "fs_draw_show", content, &st.uniform, [Some(canvas.read()), None, None, None], None);
        if (fx.palette.on && !swatches.is_empty()) || !cursors.is_empty() {
            let size = crate::compositor::CONTENT_SIZE;
            let overlay = st.overlay.get_or_insert_with(|| crate::gpu::RenderTarget::new(device, size, false));
            self.pass(device, enc, "fs_draw_overlay", &overlay.view, &st.uniform, [None; 4], None);
            st.overlay_on = true;
        }
    }
}

impl FxState {
    /// This frame's palette strip and hand cursors alone (coverage in alpha), if it has any.
    pub fn overlay(&self) -> Option<&wgpu::TextureView> {
        self.overlay.as_ref().filter(|_| self.overlay_on).map(|o| &o.view)
    }

    /// True once after [`Drawing::clear`] was called (the canvas must be wiped).
    fn generation_changed(&mut self) -> bool {
        let changed = self.drawing.generation != self.drawn_generation;
        self.drawn_generation = self.drawing.generation;
        changed
    }

    /// True when a Pattern backdrop is needed this frame.
    pub fn wants_pattern_backdrop(s: &Surface) -> bool {
        matches!(&s.source.kind, SourceKind::Silhouette(fx)
            if fx.backdrop == Backdrop::Pattern && (fx.style == SilhouetteStyle::Reveal || (fx.style == SilhouetteStyle::Ripples && fx.distort)))
    }
}

fn surface_aspect(project: &Project, s: &Surface) -> f32 {
    let aspect = project.owner_of(s.id).and_then(|p| project.projector(p)).map_or(16.0 / 9.0, |p| p.aspect());
    s.image_aspect(aspect).max(0.05)
}

fn base_uniform(s: &Surface, mapping: &FxMapping, input: &FxInput, dt: f32, aspect: f32) -> FxUniform {
    let mut u = FxUniform::zeroed();
    let m = mapping.to_camera;
    u.head[0] = [m.x_axis.x, m.x_axis.y, m.x_axis.z, 0.0];
    u.head[1] = [m.y_axis.x, m.y_axis.y, m.y_axis.z, 0.0];
    u.head[2] = [m.z_axis.x, m.z_axis.y, m.z_axis.z, 0.0];
    u.head[P0] = [(input.time % 3600.0) as f32, dt, 0.0, 0.0];
    let [a, b] = [s.source.color_a, s.source.color_b];
    u.head[COLOR_A] = [a[0], a[1], a[2], input.brightness];
    u.head[COLOR_B] = [b[0], b[1], b[2], aspect];
    u.head[P7] = [1.5, 0.0, 1.0 / FX_SIZE[0] as f32, 1.0 / FX_SIZE[1] as f32];
    u
}

fn silhouette_uniform(fx: &SilhouetteFx, u: &mut FxUniform) {
    let flag = |b: bool| f32::from(u8::from(b));
    u.head[P0][2] = fx.style.shader_index() as f32;
    u.head[P0][3] = fx.palette.shader_index() as f32;
    u.head[P0 + 1] = [fx.threshold, fx.feather, 0.25, 0.0];
    u.head[P0 + 2] = [fx.flow_speed, fx.flow_scale, fx.motion_boost, fx.hue_shift];
    u.head[P0 + 3] = [fx.echo_fade, fx.thickness, fx.glow, fx.cycle];
    u.head[P0 + 4] = [fx.lines as f32, fx.wave_speed, fx.damping, fx.strength];
    u.head[P0 + 5] = [flag(fx.distort), flag(fx.cutout), fx.edge_glow, fx.amount];
    u.head[P0 + 6] = [fx.size, fx.drift, flag(fx.echo), flag(fx.outline)];
    u.head[AGES] = [-1.0; 4];
    u.head[AGES + 1] = [-1.0; 4];
    u.head[AGES + 2] = [-1.0; 4];
    u.head[P7][0] = fx.trail;
}

/// Where a person is for an effect: their room point in room mode, else their picture point,
/// each turned into content coordinates.
fn person_points(
    mapping: &FxMapping,
    camera: Option<&CameraPeople>,
    people: &PeopleFrame,
    at: SpotAt,
) -> Vec<(u64, Vec2, f32)> {
    let mut out = Vec::new();
    if let Some(room) = mapping.room.filter(|_| !people.room.is_empty()) {
        for p in &people.room {
            let head = p.head.unwrap_or(p.feet + Vec3::Y * 1.6);
            let point = match (at, room.plane) {
                (_, Plane::Floor) | (SpotAt::Feet, _) => p.feet,
                (SpotAt::Head, _) => head,
                (SpotAt::Body, _) => p.feet.lerp(head, 0.62),
            };
            if let Some(c) = mapping.room_to_content(point) {
                out.push((p.id, c, 1.7 / mapping.size.y.max(0.05)));
            }
        }
        return out;
    }
    let Some(camera) = camera else { return out };
    for p in &camera.people {
        let uv = match at {
            SpotAt::Body => p.centroid,
            SpotAt::Feet => p.feet_point(),
            SpotAt::Head => p.head(),
        };
        let (Some(c), Some(top), Some(bottom)) = (
            mapping.camera_to_content(uv),
            mapping.camera_to_content(p.bbox[0]),
            mapping.camera_to_content(Vec2::new(p.bbox[0].x, p.bbox[1].y)),
        ) else {
            continue;
        };
        // How tall the person looks on the surface, in content heights.
        let tall = (bottom.y - top.y).abs().max(0.05);
        out.push((u64::from(p.id), c, tall));
    }
    out
}

fn spot_items(
    fx: &FollowSpotFx,
    mapping: &FxMapping,
    camera: Option<&CameraPeople>,
    people: &PeopleFrame,
    u: &mut FxUniform,
) {
    let points = person_points(mapping, camera, people, fx.at);
    let n = points.len().min(ITEMS);
    for (i, (_, c, tall)) in points.iter().take(n).enumerate() {
        // The spot's size is in metres on a person 1.7 m tall.
        let radius = fx.size / 1.7 * tall;
        u.items[i] = [c.x, c.y, radius, 0.0];
    }
    u.head[P0 + 2] = [fx.softness, fx.intensity, 0.0, 0.0];
    u.head[COUNTS] = [n as f32, 0.0, 0.0, 0.0];
}

fn step_items(
    fx: &FootstepsFx,
    mapping: &FxMapping,
    camera: Option<&CameraPeople>,
    input: &FxInput,
    st: &mut FxState,
    u: &mut FxUniform,
) {
    let size = mapping.size.max(Vec2::splat(0.1));
    let wall = mapping.room.is_some_and(|r| r.plane == Plane::Wall);
    // Positions in metres in the surface's plane (walls in room mode: along the bottom edge).
    let feet: Vec<(u64, Vec2)> = person_points(mapping, camera, input.people, SpotAt::Feet)
        .into_iter()
        .map(|(id, c, _)| {
            let c = if wall { Vec2::new(c.x, 0.9) } else { c };
            (id, c * size)
        })
        .collect();
    st.footsteps.update(&feet, input.time, fx.spacing, fx.fade);
    let mut n = 0;
    let len = fx.size / size.y;
    for p in st.footsteps.prints() {
        if n >= ITEMS / 2 {
            break;
        }
        let c = p.at / size;
        let dir = Vec2::new(p.dir.x / size.x, p.dir.y / size.y).normalize_or(Vec2::Y);
        // Content y grows downwards; a print points the way the person walked.
        u.items[2 * n] = [c.x, c.y, dir.x, dir.y];
        u.items[2 * n + 1] = [len, Footsteps::alpha(p, input.time, fx.fade), f32::from(u8::from(p.left)), 0.0];
        n += 1;
    }
    u.head[COUNTS] = [0.0, n as f32, 0.0, 0.0];
}

fn hand_samples(
    fx: &DrawingFx,
    mapping: &FxMapping,
    camera: Option<&CameraPeople>,
    people: &PeopleFrame,
) -> Vec<HandSample> {
    let mut out = Vec::new();
    if let Some(room) = mapping.room.filter(|_| !people.room.is_empty()) {
        for p in &people.room {
            for (hand, at) in p.hands.iter().enumerate() {
                let Some(at) = at else { continue };
                let Some(c) = mapping.room_to_content(*at) else { continue };
                let touching = room.distance(*at).abs() <= fx.reach;
                out.push(HandSample { person: p.id, hand: hand as u8, at: c, touching: Some(touching) });
            }
        }
        return out;
    }
    let Some(camera) = camera else { return out };
    for p in &camera.people {
        for (hand, joint) in [(0u8, LEFT_WRIST), (1u8, RIGHT_WRIST)] {
            let Some(k) = p.seen(joint).filter(|k| k.score > 0.3) else { continue };
            let Some(c) = mapping.camera_to_content(k.pos()) else { continue };
            out.push(HandSample { person: u64::from(p.id), hand, at: c, touching: None });
        }
    }
    out
}
