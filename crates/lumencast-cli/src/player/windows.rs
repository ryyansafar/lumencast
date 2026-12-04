//! One output window per projector: placement on the right monitor, its wgpu surface and the
//! blit of the projector's output into it.

use std::sync::Arc;

use anyhow::{anyhow, Result};
use lumencast_core::{OutputTarget, Projector};
use lumencast_render::blit::Blitter;
use lumencast_render::wgpu;
use lumencast_render::{displays, RenderTarget};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

pub const VIRTUAL_SIZE: (f64, f64) = (960.0, 540.0);

/// The shared GPU objects.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// A window that has been created but whose surface is not configured yet (the device may not
/// exist until the first surface is known).
pub struct NewWindow {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub projector: u32,
    pub target: OutputTarget,
    /// Where it ended up, for the start-up banner.
    pub placement: String,
}

pub struct OutputWindow {
    pub window: Arc<Window>,
    pub projector: u32,
    pub target: OutputTarget,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    blitter: Blitter,
}

/// Opens the window for `p`, or returns `None` for room-only projectors. `index` staggers
/// normal windows so they don't open exactly on top of each other.
pub fn open(
    event_loop: &ActiveEventLoop,
    instance: &wgpu::Instance,
    p: &Projector,
    index: usize,
) -> Result<Option<NewWindow>> {
    let title = format!("{} — lumencast", p.name);
    let offset = 60.0 + 40.0 * (index % 10) as f64;
    let mut attrs = Window::default_attributes()
        .with_title(title)
        .with_inner_size(LogicalSize::new(VIRTUAL_SIZE.0, VIRTUAL_SIZE.1))
        .with_position(LogicalPosition::new(offset, offset));
    let placement = match &p.target {
        OutputTarget::RoomOnly => return Ok(None),
        OutputTarget::Virtual => "virtual window 960x540".to_string(),
        OutputTarget::Display { name } => match find_monitor(event_loop, name) {
            Some(m) => {
                attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(Some(m))));
                format!("fullscreen on display '{name}'")
            }
            None => {
                log::warn!("display '{name}' for '{}' is not connected; opening a normal window instead", p.name);
                format!("normal window (display '{name}' not found)")
            }
        },
    };
    let window = Arc::new(event_loop.create_window(attrs).map_err(|e| anyhow!("could not open a window: {e}"))?);
    let surface =
        instance.create_surface(window.clone()).map_err(|e| anyhow!("could not attach the GPU to the window: {e}"))?;
    Ok(Some(NewWindow { window, surface, projector: p.id, target: p.target.clone(), placement }))
}

/// Finds a monitor by name; falls back to matching the position and size reported by
/// `lumencast_render::displays` for that name (the two libraries may name monitors differently).
fn find_monitor(event_loop: &ActiveEventLoop, name: &str) -> Option<MonitorHandle> {
    let monitors: Vec<MonitorHandle> = event_loop.available_monitors().collect();
    if let Some(m) = monitors.iter().find(|m| m.name().as_deref() == Some(name)) {
        return Some(m.clone());
    }
    let all = displays::list();
    let d = displays::find(&all, name)?;
    let near = |a: f64, b: f64| (a - b).abs() <= 2.0;
    monitors.into_iter().find(|m| {
        let (pos, size, s) = (m.position(), m.size(), m.scale_factor());
        let logical = near(pos.x as f64 / s, d.x as f64)
            && near(pos.y as f64 / s, d.y as f64)
            && near(size.width as f64 / s, d.width as f64)
            && near(size.height as f64 / s, d.height as f64);
        let physical = near(pos.x as f64, d.x as f64)
            && near(pos.y as f64, d.y as f64)
            && near(size.width as f64, d.width as f64 * d.scale as f64);
        logical || physical
    })
}

impl OutputWindow {
    pub fn new(gpu: &Gpu, w: NewWindow) -> Result<Self> {
        let caps = w.surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| anyhow!("this GPU cannot draw into the window"))?;
        let size = w.window.inner_size();
        let mut config = w
            .surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| anyhow!("this GPU cannot draw into the window"))?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        w.surface.configure(&gpu.device, &config);
        let blitter = Blitter::new(&gpu.device, format);
        Ok(Self { window: w.window, projector: w.projector, target: w.target, surface: w.surface, config, blitter })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&gpu.device, &self.config);
    }

    fn reconfigure(&mut self, gpu: &Gpu) {
        let size = self.window.inner_size();
        self.resize(gpu, size.width, size.height);
    }

    /// Draws `src` letterboxed into the window and presents it.
    pub fn draw(&mut self, gpu: &Gpu, src: Option<&RenderTarget>) {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) => t,
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                self.present(gpu, t, src);
                self.reconfigure(gpu);
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Outdated => return self.reconfigure(gpu),
            wgpu::CurrentSurfaceTexture::Lost => {
                log::info!("window surface lost; recreating it");
                match gpu.instance.create_surface(self.window.clone()) {
                    Ok(s) => {
                        self.surface = s;
                        self.reconfigure(gpu);
                    }
                    Err(e) => log::error!("could not recreate the window surface: {e}"),
                }
                return;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                log::error!("the GPU rejected the window surface; skipping a frame");
                return;
            }
        };
        self.present(gpu, frame, src);
    }

    fn present(&mut self, gpu: &Gpu, frame: wgpu::SurfaceTexture, src: Option<&RenderTarget>) {
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("present") });
        let dst_size = [self.config.width, self.config.height];
        match src {
            Some(src) => self.blitter.draw(
                &gpu.device,
                &gpu.queue,
                &mut enc,
                &src.view,
                src.generation,
                src.aspect(),
                &view,
                dst_size,
            ),
            None => drop(lumencast_render::gpu::begin_pass(&mut enc, &view, None, Some(wgpu::Color::BLACK))),
        }
        gpu.queue.submit(Some(enc.finish()));
        self.window.pre_present_notify();
        gpu.queue.present(frame);
    }
}
