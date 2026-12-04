//! Writes generated pictures to a movie file (macOS: AVAssetWriter, hardware encoding). Used to
//! make the bundled sample clips, test fixtures and benchmark clips; other platforms return
//! [`VideoError::Unsupported`].

use std::path::Path;

use crate::VideoError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
    /// ProRes 422 Proxy (needs a `.mov` file).
    ProRes422Proxy,
}

/// What to write. The container follows the file extension: `.mov` is QuickTime, anything else
/// MPEG-4.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipSpec {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: u32,
    pub codec: Codec,
    /// Average bits per second (H.264 and HEVC); `None` lets the encoder choose.
    pub bitrate: Option<u32>,
    /// Frames between key frames (H.264 and HEVC); shorter makes seeking and reverse play cheaper.
    pub keyframe_interval: u32,
    /// Clockwise rotation players should apply (0, 90, 180 or 270), stored as the track's display
    /// transform the way phones mark upright videos. The pictures are written as rendered.
    pub rotation: u32,
}

/// Writes `spec.frames` pictures to `path` (replacing it). `render(i, rgba)` fills frame `i`
/// as tightly packed RGBA8.
pub fn write_clip(path: &Path, spec: &ClipSpec, render: impl FnMut(u32, &mut [u8])) -> Result<(), VideoError> {
    if spec.width == 0 || spec.height == 0 || spec.fps == 0 || spec.frames == 0 {
        return Err(VideoError::Decode("a clip needs a size, a frame rate and at least one frame".into()));
    }
    imp::write_clip(path, spec, render)
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub(super) fn write_clip(_: &Path, _: &ClipSpec, _: impl FnMut(u32, &mut [u8])) -> Result<(), VideoError> {
        Err(VideoError::Unsupported("encoding is only implemented for macOS".into()))
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::{self, NonNull};
    use std::slice;
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{
        AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus, AVFileTypeMPEG4,
        AVFileTypeQuickTimeMovie, AVMediaTypeVideo, AVVideoAllowFrameReorderingKey, AVVideoAverageBitRateKey,
        AVVideoCodecKey, AVVideoCodecTypeAppleProRes422Proxy, AVVideoCodecTypeH264, AVVideoCodecTypeHEVC,
        AVVideoCompressionPropertiesKey, AVVideoExpectedSourceFrameRateKey, AVVideoHeightKey,
        AVVideoMaxKeyFrameIntervalKey, AVVideoProfileLevelH264HighAutoLevel, AVVideoProfileLevelKey, AVVideoWidthKey,
    };
    use objc2_core_foundation::{CFRetained, CGAffineTransform};
    use objc2_core_media::{kCMTimeZero, CMTime};
    use objc2_core_video::{
        kCVPixelBufferHeightKey, kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey, kCVPixelFormatType_32BGRA,
        CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferLockBaseAddress,
        CVPixelBufferLockFlags, CVPixelBufferPool, CVPixelBufferUnlockBaseAddress,
    };
    use objc2_foundation::{NSCopying, NSDictionary, NSNumber, NSString, NSURL};

    use super::*;
    use crate::backend::macos::{describe, ns, settings};
    use crate::convert::swizzle;

    fn fail(why: impl Into<String>) -> VideoError {
        VideoError::Decode(why.into())
    }

    fn key(k: Option<&'static NSString>, name: &str) -> Result<&'static NSString, VideoError> {
        k.ok_or_else(|| fail(format!("AVFoundation does not define {name}")))
    }

    pub(super) fn write_clip(
        path: &Path,
        spec: &ClipSpec,
        render: impl FnMut(u32, &mut [u8]),
    ) -> Result<(), VideoError> {
        crate::backend::with_pool(|| write(path, spec, render))
    }

    fn write(path: &Path, spec: &ClipSpec, mut render: impl FnMut(u32, &mut [u8])) -> Result<(), VideoError> {
        let mov = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov"));
        if spec.codec == Codec::ProRes422Proxy && !mov {
            return Err(fail("ProRes needs a .mov file"));
        }
        if path.exists() {
            std::fs::remove_file(path).map_err(|e| fail(format!("could not replace {}: {e}", path.display())))?;
        }
        let url = NSURL::from_file_path(path).ok_or_else(|| fail(format!("bad path {}", path.display())))?;
        let file_type = unsafe {
            if mov {
                AVFileTypeQuickTimeMovie
            } else {
                AVFileTypeMPEG4
            }
        };
        let file_type = key(file_type, "the file type")?;
        let writer = unsafe { AVAssetWriter::assetWriterWithURL_fileType_error(&url, file_type) }
            .map_err(|e| fail(describe(&e)))?;

        let input = video_input(spec)?;
        unsafe { input.setExpectsMediaDataInRealTime(false) };
        unsafe { input.setTransform(transform(spec)) };
        let num = |v: u32| NSNumber::new_u32(v);
        let (format, w, h) = (num(kCVPixelFormatType_32BGRA), num(spec.width), num(spec.height));
        let attributes = settings(&[
            (ns(unsafe { kCVPixelBufferPixelFormatTypeKey }), format.as_ref()),
            (ns(unsafe { kCVPixelBufferWidthKey }), w.as_ref()),
            (ns(unsafe { kCVPixelBufferHeightKey }), h.as_ref()),
        ]);
        let adaptor = unsafe {
            AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(
                &input,
                Some(&attributes),
            )
        };
        if !unsafe { writer.canAddInput(&input) } {
            return Err(fail("the writer refused the video settings"));
        }
        unsafe { writer.addInput(&input) };
        if !unsafe { writer.startWriting() } {
            return Err(writer_error(&writer, "could not start writing"));
        }
        unsafe { writer.startSessionAtSourceTime(kCMTimeZero) };
        let pool = unsafe { adaptor.pixelBufferPool() }.ok_or_else(|| writer_error(&writer, "no pixel buffer pool"))?;

        let (width, height) = (spec.width as usize, spec.height as usize);
        let mut rgba = vec![0u8; width * height * 4];
        for i in 0..spec.frames {
            render(i, &mut rgba);
            let buffer = new_buffer(&pool)?;
            fill(&buffer, &rgba, width, height)?;
            let waited = Instant::now();
            while !unsafe { input.isReadyForMoreMediaData() } {
                if unsafe { writer.status() } != AVAssetWriterStatus::Writing
                    || waited.elapsed() > Duration::from_secs(30)
                {
                    return Err(writer_error(&writer, "the encoder stopped accepting frames"));
                }
                thread::sleep(Duration::from_millis(1));
            }
            let pts = unsafe { CMTime::new(i64::from(i), spec.fps as i32) };
            if !unsafe { adaptor.appendPixelBuffer_withPresentationTime(&buffer, pts) } {
                return Err(writer_error(&writer, "could not append a frame"));
            }
        }
        unsafe { input.markAsFinished() };
        let (tx, rx) = mpsc::channel();
        let done = RcBlock::new(move || {
            let _ = tx.send(());
        });
        unsafe { writer.finishWritingWithCompletionHandler(&done) };
        rx.recv_timeout(Duration::from_secs(120)).map_err(|_| fail("finishing the file timed out"))?;
        if unsafe { writer.status() } != AVAssetWriterStatus::Completed {
            return Err(writer_error(&writer, "could not finish the file"));
        }
        Ok(())
    }

    fn video_input(spec: &ClipSpec) -> Result<Retained<AVAssetWriterInput>, VideoError> {
        let codec = match spec.codec {
            Codec::H264 => unsafe { AVVideoCodecTypeH264 },
            Codec::Hevc => unsafe { AVVideoCodecTypeHEVC },
            Codec::ProRes422Proxy => unsafe { AVVideoCodecTypeAppleProRes422Proxy },
        };
        let codec = key(codec, "the codec")?;
        let (w, h) = (NSNumber::new_u32(spec.width), NSNumber::new_u32(spec.height));
        let mut props: Vec<(&NSString, Retained<AnyObject>)> = Vec::new();
        if spec.codec != Codec::ProRes422Proxy {
            let n = |v: u32| Retained::into_super(Retained::into_super(Retained::into_super(NSNumber::new_u32(v))));
            if let Some(rate) = spec.bitrate {
                props.push((key(unsafe { AVVideoAverageBitRateKey }, "the bit rate")?, n(rate)));
            }
            props.push((
                key(unsafe { AVVideoMaxKeyFrameIntervalKey }, "the key frame interval")?,
                n(spec.keyframe_interval.max(1)),
            ));
            props.push((key(unsafe { AVVideoExpectedSourceFrameRateKey }, "the frame rate")?, n(spec.fps)));
            let no = Retained::into_super(Retained::into_super(Retained::into_super(NSNumber::new_bool(false))));
            props.push((key(unsafe { AVVideoAllowFrameReorderingKey }, "frame reordering")?, no));
            if spec.codec == Codec::H264 {
                let high = key(unsafe { AVVideoProfileLevelH264HighAutoLevel }, "the H.264 profile")?;
                props.push((
                    key(unsafe { AVVideoProfileLevelKey }, "the profile")?,
                    Retained::into_super(Retained::into_super(high.copy())),
                ));
            }
        }
        let pairs: Vec<(&NSString, &AnyObject)> = props.iter().map(|(k, v)| (*k, &**v)).collect();
        let compression = settings(&pairs);
        let mut top: Vec<(&NSString, &AnyObject)> = vec![
            (key(unsafe { AVVideoCodecKey }, "the codec key")?, codec.as_ref()),
            (key(unsafe { AVVideoWidthKey }, "the width key")?, w.as_ref()),
            (key(unsafe { AVVideoHeightKey }, "the height key")?, h.as_ref()),
        ];
        if !pairs.is_empty() {
            top.push((key(unsafe { AVVideoCompressionPropertiesKey }, "the compression key")?, compression.as_ref()));
        }
        let output_settings: Retained<NSDictionary<NSString, AnyObject>> = settings(&top);
        let video = key(unsafe { AVMediaTypeVideo }, "the video media type")?;
        Ok(unsafe { AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(video, Some(&output_settings)) })
    }

    fn transform(spec: &ClipSpec) -> CGAffineTransform {
        let (w, h) = (f64::from(spec.width), f64::from(spec.height));
        let (a, b, c, d, tx, ty) = match spec.rotation {
            90 => (0.0, 1.0, -1.0, 0.0, h, 0.0),
            180 => (-1.0, 0.0, 0.0, -1.0, w, h),
            270 => (0.0, -1.0, 1.0, 0.0, 0.0, w),
            _ => (1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
        };
        CGAffineTransform { a, b, c, d, tx, ty }
    }

    fn writer_error(writer: &AVAssetWriter, what: &str) -> VideoError {
        match unsafe { writer.error() } {
            Some(e) => fail(format!("{what}: {}", describe(&e))),
            None => fail(what),
        }
    }

    fn new_buffer(pool: &CVPixelBufferPool) -> Result<CFRetained<CVPixelBuffer>, VideoError> {
        let mut out: *mut CVPixelBuffer = ptr::null_mut();
        let status = unsafe { CVPixelBufferPool::create_pixel_buffer(None, pool, NonNull::from(&mut out)) };
        match NonNull::new(out) {
            // SAFETY: a created pixel buffer is returned retained (+1).
            Some(p) if status == 0 => Ok(unsafe { CFRetained::from_raw(p) }),
            _ => Err(fail(format!("could not get a pixel buffer (error {status})"))),
        }
    }

    /// Copies RGBA into a BGRA pixel buffer.
    fn fill(buffer: &CVPixelBuffer, rgba: &[u8], width: usize, height: usize) -> Result<(), VideoError> {
        if unsafe { CVPixelBufferLockBaseAddress(buffer, CVPixelBufferLockFlags(0)) } != 0 {
            return Err(fail("could not lock a pixel buffer"));
        }
        let stride = CVPixelBufferGetBytesPerRow(buffer);
        let base = CVPixelBufferGetBaseAddress(buffer).cast::<u8>();
        let result = if base.is_null() || stride < width * 4 {
            Err(fail("the pixel buffer has no memory"))
        } else {
            // SAFETY: the buffer is locked and holds `height` rows of `stride` bytes.
            let dst = unsafe { slice::from_raw_parts_mut(base, stride * height) };
            let mut packed = Vec::new();
            swizzle(rgba, width, height, width * 4, 0, &mut packed);
            for (y, row) in packed.chunks_exact(width * 4).enumerate() {
                dst[y * stride..y * stride + width * 4].copy_from_slice(row);
            }
            Ok(())
        };
        unsafe { CVPixelBufferUnlockBaseAddress(buffer, CVPixelBufferLockFlags(0)) };
        result
    }
}
