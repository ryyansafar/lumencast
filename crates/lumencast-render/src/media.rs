//! Pictures from outside the renderer: image files and camera frames.
//!
//! Images are decoded once with the `image` crate (PNG and JPEG), off the render thread unless
//! blocking loads were asked for (offline renders), and shrunk to at most [`MAX_IMAGE_SIDE`].
//! A missing or unreadable file is retried when it changes on disk; meanwhile the surface shows a
//! dim test card. Camera frames are handed over by the host each frame ([`LiveInputs`]); this
//! crate never talks to a camera itself.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use lumencast_core::source::resolve_media;
use lumencast_core::{Project, SourceKind, Surface};

use crate::gpu::COLOR_FORMAT;

/// Longest side of an image texture; larger images are scaled down when loaded.
pub const MAX_IMAGE_SIDE: u32 = 4096;
/// How often a missing or unreadable image file is checked again.
const RETRY: Duration = Duration::from_secs(2);

/// One camera picture handed to the renderer by the host.
#[derive(Clone, Debug)]
pub struct VideoFrame {
    /// Names the camera; surfaces that show the same camera share one texture.
    pub source: String,
    /// Changes whenever the picture is new (only new pictures are uploaded).
    pub counter: u64,
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8 (sRGB), top row first.
    pub rgba: Arc<Vec<u8>>,
}

/// Live values for one frame, from the host's cameras.
#[derive(Clone, Debug, Default)]
pub struct LiveInputs {
    /// Surface id -> movement level 0..1, already scaled by that surface's sensitivity.
    pub movement: HashMap<u32, f32>,
    /// Surface id -> the newest picture of the camera the surface shows.
    pub frames: HashMap<u32, VideoFrame>,
    /// The people every camera sees and the people in the room, for the people effects.
    pub people: lumencast_core::PeopleFrame,
}

impl LiveInputs {
    /// The inputs for `project`: `frame(device)` returns a camera's newest picture and
    /// `level(device, sensitivity)` its movement level (`device` `None` = the first camera).
    pub fn collect(
        project: &Project,
        frame: impl Fn(Option<&str>) -> Option<VideoFrame>,
        level: impl Fn(Option<&str>, f32) -> f32,
    ) -> Self {
        let mut out = Self::default();
        // Masks show nothing, so they need no camera picture (and never react).
        for s in project.surfaces().filter(|s| !s.is_mask()) {
            if let SourceKind::Camera { device, .. } = &s.source.kind {
                if let Some(f) = frame(device.as_deref()) {
                    out.frames.insert(s.id, f);
                }
            }
            if let (Some(react), Some(camera)) = (s.active_react(), s.camera()) {
                out.movement.insert(s.id, level(camera, react.sensitivity));
            }
        }
        out
    }
}

/// What the editor can say about an image source.
#[derive(Clone, Debug, PartialEq)]
pub enum ImageStatus {
    Loading,
    Ready {
        width: u32,
        height: u32,
    },
    /// The file does not exist (the message names it).
    Missing(String),
    /// The file exists but is not a PNG or JPEG the decoder understands.
    Unreadable(String),
}

/// A texture filled from the CPU. `id` is unique for every texture ever made, so bind groups
/// know when to be rebuilt.
pub(crate) struct MediaTexture {
    pub view: wgpu::TextureView,
    texture: wgpu::Texture,
    pub size: [u32; 2],
    pub id: u64,
}

impl MediaTexture {
    pub(crate) fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let size = [size[0].clamp(1, crate::gpu::MAX_TEXTURE_SIZE), size[1].clamp(1, crate::gpu::MAX_TEXTURE_SIZE)];
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("media"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { view, texture, size, id: NEXT.fetch_add(1, Ordering::Relaxed) }
    }

    /// Copies a tightly packed RGBA picture of exactly this texture's size.
    pub(crate) fn upload(&self, queue: &wgpu::Queue, rgba: &[u8]) {
        let [w, h] = self.size;
        if rgba.len() < (w * h * 4) as usize {
            log::warn!("media picture is smaller than its texture; skipped");
            return;
        }
        queue.write_texture(
            self.texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
}

type Decoded = Result<image::RgbaImage, ImageStatus>;

enum ImageState {
    Loading(Receiver<Decoded>),
    Ready(MediaTexture),
    /// Missing or unreadable; tried again when the file's modification time changes.
    Failed {
        status: ImageStatus,
        modified: Option<SystemTime>,
        checked: Instant,
    },
}

/// Images and camera textures in use, keyed by file and by camera.
#[derive(Default)]
pub struct Media {
    /// Folder that relative image paths are relative to (the project file's folder).
    pub root: Option<PathBuf>,
    /// Decode images on the render thread, so the very first frame shows them.
    pub blocking: bool,
    images: HashMap<PathBuf, ImageState>,
    cameras: HashMap<String, (MediaTexture, u64)>,
    videos: crate::video::Videos,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Decodes a PNG or JPEG file and scales it down to [`MAX_IMAGE_SIDE`].
pub fn decode_image(path: &Path) -> Decoded {
    let name = path.display().to_string();
    if !path.is_file() {
        return Err(ImageStatus::Missing(format!("{name} can't be found")));
    }
    let unreadable = |e: image::ImageError| ImageStatus::Unreadable(format!("{name} can't be read: {e}"));
    let img = image::ImageReader::open(path)
        .map_err(|e| ImageStatus::Missing(format!("{name} can't be opened: {e}")))?
        .with_guessed_format()
        .map_err(|e| ImageStatus::Unreadable(format!("{name} can't be read: {e}")))?
        .decode()
        .map_err(unreadable)?;
    let img = if img.width().max(img.height()) > MAX_IMAGE_SIDE {
        img.resize(MAX_IMAGE_SIDE, MAX_IMAGE_SIDE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    Ok(img.into_rgba8())
}

impl Media {
    pub fn resolve(&self, path: &str) -> PathBuf {
        resolve_media(self.root.as_deref(), path)
    }

    fn start_load(&self, path: &Path) -> ImageState {
        let (tx, rx) = mpsc::channel();
        if self.blocking {
            let _ = tx.send(decode_image(path));
        } else {
            let owned = path.to_path_buf();
            let spawned = std::thread::Builder::new().name("image-load".into()).spawn(move || {
                let _ = tx.send(decode_image(&owned));
            });
            if let Err(e) = spawned {
                let status = ImageStatus::Unreadable(format!("could not start loading {}: {e}", path.display()));
                return ImageState::Failed { status, modified: modified(path), checked: Instant::now() };
            }
        }
        ImageState::Loading(rx)
    }

    /// The texture of image `path` if it is loaded. Starts loading it, picks up a finished
    /// load, and retries a missing file every [`RETRY`] when it has changed.
    pub(crate) fn image(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, path: &str) -> Option<&MediaTexture> {
        let file = self.resolve(path);
        if !self.images.contains_key(&file) {
            let state = self.start_load(&file);
            self.images.insert(file.clone(), state);
        }
        let retry = match self.images.get_mut(&file)? {
            ImageState::Failed { modified: was, checked, .. } if checked.elapsed() >= RETRY => {
                *checked = Instant::now();
                modified(&file) != *was
            }
            _ => false,
        };
        if retry {
            let state = self.start_load(&file);
            self.images.insert(file.clone(), state);
        }
        let state = self.images.get_mut(&file)?;
        if let ImageState::Loading(rx) = state {
            let finished = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err(ImageStatus::Unreadable(format!("{} could not be loaded", file.display()))))
                }
            };
            match finished {
                Some(Ok(img)) => {
                    let tex = MediaTexture::new(device, [img.width(), img.height()]);
                    tex.upload(queue, img.as_raw());
                    *state = ImageState::Ready(tex);
                }
                Some(Err(status)) => {
                    log::warn!("image source: {status:?}");
                    *state = ImageState::Failed { status, modified: modified(&file), checked: Instant::now() };
                }
                None => {}
            }
        }
        match state {
            ImageState::Ready(tex) => Some(tex),
            _ => None,
        }
    }

    /// True while image `path` is still being decoded.
    pub(crate) fn is_loading(&self, path: &str) -> bool {
        matches!(self.images.get(&self.resolve(path)), Some(ImageState::Loading(_)))
    }

    /// The camera texture for `frame`, with the frame uploaded if it is new.
    pub(crate) fn camera(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &VideoFrame) -> &MediaTexture {
        let size = [frame.width, frame.height];
        let entry = self.cameras.entry(frame.source.clone()).or_insert_with(|| (MediaTexture::new(device, size), 0));
        if entry.0.size != size {
            *entry = (MediaTexture::new(device, size), 0);
        }
        if entry.1 != frame.counter {
            entry.0.upload(queue, &frame.rgba);
            entry.1 = frame.counter;
        }
        &entry.0
    }

    /// The texture of movie `path` now (a new frame is uploaded when there is one). `time` is
    /// the render clock in seconds (offline renders show exactly the frame due then).
    pub(crate) fn video(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        path: &str,
        mode: lumencast_core::effects::VideoLoop,
        speed: f32,
        time: f32,
    ) -> Option<&MediaTexture> {
        let file = self.resolve(path);
        self.videos.texture(device, queue, &file, mode, speed, time, self.blocking)
    }

    /// The live player of movie `path`, for play, pause and seeking.
    pub fn video_player(&self, path: &str) -> Option<&lumencast_video::VideoPlayer> {
        self.videos.player(&self.resolve(path))
    }

    /// Status of movie `path` for the editor (`None` before a surface first showed it).
    pub fn video_status(&self, path: &str) -> Option<crate::video::VideoStatus> {
        self.videos.status(&self.resolve(path))
    }

    /// Status of image `path` for the editor (`None` before it was first shown).
    pub fn image_status(&self, path: &str) -> Option<ImageStatus> {
        Some(match self.images.get(&self.resolve(path))? {
            ImageState::Loading(_) => ImageStatus::Loading,
            ImageState::Ready(tex) => ImageStatus::Ready { width: tex.size[0], height: tex.size[1] },
            ImageState::Failed { status, .. } => status.clone(),
        })
    }

    /// Frees images none of `surfaces` uses any more and cameras not seen in `live`.
    pub(crate) fn retain<'a>(&mut self, surfaces: impl Iterator<Item = &'a Surface>, live: &LiveInputs) {
        let mut images = HashSet::new();
        let mut videos = HashSet::new();
        for s in surfaces.filter(|s| !s.is_mask()) {
            match &s.source.kind {
                SourceKind::Image { path } => {
                    images.insert(self.resolve(path));
                }
                SourceKind::Video { path, .. } => {
                    videos.insert(self.resolve(path));
                }
                SourceKind::Silhouette(fx) => match &fx.backdrop {
                    lumencast_core::effects::Backdrop::Image { path } => {
                        images.insert(self.resolve(path));
                    }
                    lumencast_core::effects::Backdrop::Video { path } => {
                        videos.insert(self.resolve(path));
                    }
                    lumencast_core::effects::Backdrop::Pattern => {}
                },
                _ => {}
            }
        }
        self.images.retain(|path, _| images.contains(path));
        self.videos.retain(&videos);
        let cameras: HashSet<&str> = live.frames.values().map(|f| f.source.as_str()).collect();
        self.cameras.retain(|source, _| cameras.contains(source.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_hands_frames_to_camera_surfaces_and_movement_to_reacting_ones() {
        let mut p = Project::default();
        let pid = p.projectors[0].id;
        let a = p.projectors[0].surfaces[0].id;
        let b = p.add_quad(pid, "b", lumencast_core::Shape::default_quad_corners()).unwrap();
        let c = p.add_quad(pid, "c", lumencast_core::Shape::default_quad_corners()).unwrap();
        for line in [
            format!("source {a} camera Desk"),
            format!("react {b} on"),
            format!("sensitivity {b} 0.25"),
            format!("source {c} image x.png"),
            format!("react {c} on"),
        ] {
            lumencast_core::Command::parse(&line).unwrap().apply(&mut p).unwrap();
        }
        let frame = |d: Option<&str>| {
            Some(VideoFrame {
                source: d.unwrap_or("first").into(),
                counter: 1,
                width: 1,
                height: 1,
                rgba: Arc::new(vec![0; 4]),
            })
        };
        let live = LiveInputs::collect(&p, frame, |d, s| if d.is_none() { s } else { 0.9 });
        assert_eq!(live.frames.keys().copied().collect::<Vec<_>>(), vec![a]);
        assert_eq!(live.frames[&a].source, "Desk");
        assert_eq!(live.movement.get(&b), Some(&0.25), "React on a pattern uses the first camera");
        assert!(!live.movement.contains_key(&c), "React does nothing on images");
        assert!(!live.movement.contains_key(&a));
    }

    #[test]
    fn decode_reports_missing_and_unreadable_files() {
        let dir = std::env::temp_dir().join(format!("lumencast-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(
            matches!(decode_image(&dir.join("nope.png")), Err(ImageStatus::Missing(m)) if m.contains("can't be found"))
        );
        let bad = dir.join("bad.png");
        std::fs::write(&bad, b"definitely not a png").unwrap();
        assert!(matches!(decode_image(&bad), Err(ImageStatus::Unreadable(_))));
        let good = dir.join("good.png");
        image::RgbaImage::from_pixel(5, 3, image::Rgba([1, 2, 3, 255])).save(&good).unwrap();
        let img = decode_image(&good).unwrap();
        assert_eq!(img.dimensions(), (5, 3));
        std::fs::remove_dir_all(dir).ok();
    }
}
