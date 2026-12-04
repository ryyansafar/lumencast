//! Headless rendering: create a GPU device without any window and save frames as PNG.
//! Used by the CLI (`lumencast-cli render`) and by tests.

use std::path::Path;

use crate::gpu::RenderTarget;

#[derive(Debug)]
pub struct GpuError(pub String);

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GpuError {}

/// A GPU device with no window attached.
pub fn headless_device() -> Result<(wgpu::Instance, wgpu::Adapter, wgpu::Device, wgpu::Queue), GpuError> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(|e| GpuError(format!("no usable graphics adapter: {e}")))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .map_err(|e| GpuError(format!("could not open the graphics device: {e}")))?;
    Ok((instance, adapter, device, queue))
}

/// Copies a render target back to the CPU as tightly packed RGBA8 (sRGB) rows.
pub fn read_rgba(device: &wgpu::Device, queue: &wgpu::Queue, target: &RenderTarget) -> Result<Vec<u8>, GpuError> {
    let [w, h] = target.size;
    let unpadded = w * 4;
    let padded = unpadded.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("snapshot readback"),
        size: (padded * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("snapshot") });
    enc.copy_texture_to_buffer(
        target.texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit(Some(enc.finish()));

    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| GpuError(format!("GPU did not finish: {e}")))?;
    rx.recv().map_err(|e| GpuError(e.to_string()))?.map_err(|e| GpuError(format!("could not read the frame: {e}")))?;
    let data = slice.get_mapped_range().map_err(|e| GpuError(format!("could not map the frame: {e:?}")))?;
    let mut out = Vec::with_capacity((unpadded * h) as usize);
    for row in data.chunks(padded as usize) {
        out.extend_from_slice(&row[..unpadded as usize]);
    }
    drop(data);
    buffer.unmap();
    Ok(out)
}

pub fn write_png(path: &Path, size: [u32; 2], rgba: &[u8]) -> Result<(), GpuError> {
    let io = |e: std::io::Error| GpuError(format!("{}: {e}", path.display()));
    let file = std::fs::File::create(path).map_err(io)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| GpuError(e.to_string()))?;
    writer.write_image_data(rgba).map_err(|e| GpuError(e.to_string()))
}

/// Renders a target to a PNG file.
pub fn save_png(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &RenderTarget,
    path: &Path,
) -> Result<(), GpuError> {
    let rgba = read_rgba(device, queue, target)?;
    write_png(path, target.size, &rgba)
}
