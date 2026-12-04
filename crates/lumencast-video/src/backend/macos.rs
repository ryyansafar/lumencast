//! macOS: AVFoundation. `AVAssetReader` decodes through VideoToolbox (hardware for H.264, HEVC
//! and ProRes on Apple Silicon) straight into 32BGRA pixel buffers; we copy those out as RGBA.
//! Every call runs inside an autorelease pool (`with_pool`): our threads have none of their own.

use std::path::Path;
use std::slice;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAssetReader, AVAssetReaderStatus, AVAssetReaderTrackOutput, AVAssetTrack, AVMediaTypeVideo, AVURLAsset,
    AVURLAssetPreferPreciseDurationAndTimingKey,
};
use objc2_core_foundation::CFString;
use objc2_core_media::{kCMTimePositiveInfinity, CMFormatDescription, CMSampleBuffer, CMTime, CMTimeRange};
use objc2_core_video::{
    kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress,
    CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSString, NSURL};

use super::{Media, Reader};
use crate::convert::swizzle;
use crate::{VideoError, VideoInfo};

pub(crate) fn with_pool<T>(f: impl FnOnce() -> T) -> T {
    objc2::rc::autoreleasepool(|_| f())
}

/// A Core Foundation string constant as the `NSString` it is toll-free bridged to.
pub(crate) fn ns(key: &CFString) -> &NSString {
    // SAFETY: CFString and NSString are toll-free bridged: the same object.
    unsafe { &*(key as *const CFString).cast::<NSString>() }
}

/// An `NSDictionary` for AVFoundation settings.
pub(crate) fn settings(pairs: &[(&NSString, &AnyObject)]) -> Retained<NSDictionary<NSString, AnyObject>> {
    let keys: Vec<&NSString> = pairs.iter().map(|p| p.0).collect();
    let values: Vec<&AnyObject> = pairs.iter().map(|p| p.1).collect();
    NSDictionary::from_slices(&keys, &values)
}

pub(crate) fn describe(e: &NSError) -> String {
    e.localizedDescription().to_string()
}

pub(crate) fn fourcc(code: u32) -> String {
    let s: String =
        code.to_be_bytes().iter().map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '?' }).collect();
    s.trim_end().to_string()
}

fn seconds(t: CMTime) -> Option<f64> {
    let s = unsafe { t.seconds() };
    s.is_finite().then_some(s)
}

fn cm_time(s: f64, timescale: i32) -> CMTime {
    unsafe { CMTime::with_seconds(s, timescale) }
}

struct AvMedia {
    info: VideoInfo,
    asset: Retained<AVURLAsset>,
    track: Retained<AVAssetTrack>,
    timescale: i32,
}

pub(crate) fn open(path: &Path) -> Result<Box<dyn Media>, VideoError> {
    let url = NSURL::from_file_path(path)
        .ok_or_else(|| VideoError::Unreadable(format!("{} is not a usable file path", path.display())))?;
    let precise = NSNumber::new_bool(true);
    let options = settings(&[(unsafe { AVURLAssetPreferPreciseDurationAndTimingKey }, precise.as_ref())]);
    let asset = unsafe { AVURLAsset::URLAssetWithURL_options(&url, Some(&options)) };
    let video =
        unsafe { AVMediaTypeVideo }.ok_or_else(|| VideoError::Unsupported("AVFoundation has no video".into()))?;
    // The synchronous property getters are deprecated in favour of async loading, but they are
    // fine (and much simpler) on a background thread for local files.
    #[allow(deprecated)]
    let (tracks, any_tracks) = unsafe { (asset.tracksWithMediaType(video), asset.tracks().count()) };
    let Some(track) = tracks.firstObject() else {
        return Err(if any_tracks > 0 {
            VideoError::NoVideoTrack
        } else {
            VideoError::Unreadable(format!("AVFoundation cannot open {}", path.display()))
        });
    };
    let codec = unsafe { track.formatDescriptions() }
        .firstObject()
        .map(|d| {
            // SAFETY: an AVAssetTrack's formatDescriptions are CMFormatDescriptions.
            let desc = unsafe { &*(Retained::as_ptr(&d) as *const CMFormatDescription) };
            fourcc(unsafe { desc.media_sub_type() })
        })
        .unwrap_or_else(|| "????".into());
    if !unsafe { track.isDecodable() } {
        return Err(VideoError::UnsupportedCodec(codec));
    }
    let size = unsafe { track.naturalSize() };
    let t = unsafe { track.preferredTransform() };
    let rotation = ((t.b.atan2(t.a).to_degrees() / 90.0).round() as i32 * 90).rem_euclid(360) as u32;
    let range = unsafe { track.timeRange() };
    let duration = match (seconds(range.start), seconds(range.duration)) {
        (Some(s), Some(d)) if d > 0.0 => s.max(0.0) + d,
        _ => seconds(unsafe { asset.duration() }).unwrap_or(0.0),
    };
    let mut fps = unsafe { track.nominalFrameRate() };
    if !(fps.is_finite() && fps > 0.0) {
        fps = seconds(unsafe { track.minFrameDuration() }).filter(|d| *d > 0.0).map_or(30.0, |d| (1.0 / d) as f32);
    }
    let (w, h) = (size.width.abs().round() as u32, size.height.abs().round() as u32);
    let (width, height) = if rotation % 180 == 90 { (h, w) } else { (w, h) };
    if width == 0 || height == 0 {
        return Err(VideoError::Unreadable(format!("the video track of {} has no picture size", path.display())));
    }
    let info = VideoInfo {
        path: path.to_path_buf(),
        width,
        height,
        fps,
        duration: std::time::Duration::from_secs_f64(duration.max(0.0)),
        codec,
        rotation,
    };
    let timescale = unsafe { track.naturalTimeScale() }.max(600);
    Ok(Box::new(AvMedia { info, asset, track, timescale }))
}

impl Media for AvMedia {
    fn info(&self) -> &VideoInfo {
        &self.info
    }

    fn read(&self, from: f64, to: Option<f64>) -> Result<Box<dyn Reader>, VideoError> {
        let reader = unsafe { AVAssetReader::assetReaderWithAsset_error(&self.asset) }
            .map_err(|e| VideoError::Decode(describe(&e)))?;
        let bgra = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let output_settings = settings(&[(ns(unsafe { kCVPixelBufferPixelFormatTypeKey }), bgra.as_ref())]);
        let output = unsafe {
            AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                &self.track,
                Some(&output_settings),
            )
        };
        unsafe { output.setAlwaysCopiesSampleData(false) };
        let start = cm_time(from.max(0.0), self.timescale);
        let duration = match to {
            Some(to) => cm_time((to - from.max(0.0)).max(1e-3), self.timescale),
            None => unsafe { kCMTimePositiveInfinity },
        };
        unsafe { reader.setTimeRange(CMTimeRange { start, duration }) };
        if !unsafe { reader.canAddOutput(&output) } {
            return Err(VideoError::Decode("AVAssetReader refused the video output".into()));
        }
        unsafe { reader.addOutput(&output) };
        if !unsafe { reader.startReading() } {
            let why = unsafe { reader.error() }.map_or_else(|| "could not start reading".into(), |e| describe(&e));
            return Err(VideoError::Decode(why));
        }
        Ok(Box::new(AvReader { reader, output, sample: None, rotation: self.info.rotation }))
    }
}

struct AvReader {
    reader: Retained<AVAssetReader>,
    output: Retained<AVAssetReaderTrackOutput>,
    sample: Option<Retained<CMSampleBuffer>>,
    rotation: u32,
}

impl Reader for AvReader {
    fn advance(&mut self) -> Result<Option<(f64, f64)>, VideoError> {
        self.sample = None;
        loop {
            let Some(sample) = (unsafe { self.output.copyNextSampleBuffer() }) else {
                if unsafe { self.reader.status() } == AVAssetReaderStatus::Failed {
                    let why = unsafe { self.reader.error() }.map_or_else(|| "decoding failed".into(), |e| describe(&e));
                    return Err(VideoError::Decode(why));
                }
                return Ok(None);
            };
            // Some samples carry no picture (e.g. markers); skip them.
            if unsafe { sample.image_buffer() }.is_none() {
                continue;
            }
            let Some(pts) = seconds(unsafe { sample.presentation_time_stamp() }) else { continue };
            let duration = seconds(unsafe { sample.duration() }).unwrap_or(0.0);
            self.sample = Some(sample);
            return Ok(Some((pts, duration)));
        }
    }

    fn pixels(&mut self, out: &mut Vec<u8>) -> Result<(u32, u32), VideoError> {
        let buffer = self
            .sample
            .as_ref()
            .and_then(|s| unsafe { s.image_buffer() })
            .ok_or_else(|| VideoError::Decode("no decoded picture".into()))?;
        let format = CVPixelBufferGetPixelFormatType(&buffer);
        if format != kCVPixelFormatType_32BGRA {
            return Err(VideoError::Decode(format!("unexpected pixel format '{}'", fourcc(format))));
        }
        if unsafe { CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly) } != 0 {
            return Err(VideoError::Decode("could not read the decoded picture".into()));
        }
        let (width, height) = (CVPixelBufferGetWidth(&buffer), CVPixelBufferGetHeight(&buffer));
        let stride = CVPixelBufferGetBytesPerRow(&buffer);
        let base = CVPixelBufferGetBaseAddress(&buffer) as *const u8;
        let size = if base.is_null() || stride < width * 4 {
            Err(VideoError::Decode("the decoded picture has no pixels".into()))
        } else {
            // SAFETY: the buffer is locked and holds `height` rows of `stride` bytes.
            let src = unsafe { slice::from_raw_parts(base, stride * height) };
            Ok(swizzle(src, width, height, stride, self.rotation, out))
        };
        unsafe { CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly) };
        size
    }
}

impl Drop for AvReader {
    fn drop(&mut self) {
        if unsafe { self.reader.status() } == AVAssetReaderStatus::Reading {
            with_pool(|| unsafe { self.reader.cancelReading() });
        }
    }
}
