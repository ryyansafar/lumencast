//! End-to-end check of the host-app contract with real wgpu 30: the
//! generated WGSL is loaded with entry point "main", paired with a
//! separate fullscreen-triangle vertex shader, bound to a 32-byte uniform
//! buffer at group 0 binding 0, rendered offscreen and read back.
//!
//! Skips (passes) when no GPU adapter is available, e.g. on headless CI.

use lumencast_ai::shader::{compile_main_image, ShaderUniforms, ENTRY_POINT, UNIFORM_SIZE};

const VERTEX_WGSL: &str = "
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}";

/// Every uniform field feeds the output, so a wrong offset changes a pixel.
const PROBE: &str = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution;
    float b = iTime * 0.1 + iFrame * 0.01 + iMouse.w * 0.01 + iMouse.x * 0.0;
    fragColor = vec4(uv, b, 0.25);
}";

const SIZE: u32 = 64;

#[tokio::test]
async fn generated_wgsl_renders_with_documented_contract() {
    let wgsl = compile_main_image(PROBE).expect("probe compiles").wgsl;
    let instance = wgpu::Instance::default();
    let Ok(adapter) = instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await else {
        eprintln!("skipping: no GPU adapter available");
        return;
    };
    let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor::default()).await.expect("device");
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

    let fs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("generated"),
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    });
    let vs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fullscreen"),
        source: wgpu::ShaderSource::Wgsl(VERTEX_WGSL.into()),
    });
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE as u64),
            },
            count: None,
        }],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&bgl)],
        immediate_size: 0,
    });
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &vs,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &fs,
            entry_point: Some(ENTRY_POINT),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    });

    let uniforms = ShaderUniforms {
        i_time: 2.0,
        i_frame: 10.0,
        i_resolution: [SIZE as f32, SIZE as f32],
        i_mouse: [7.0, 0.0, 0.0, 20.0],
    };
    let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: UNIFORM_SIZE as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&ubuf, 0, &uniforms.to_bytes());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }],
    });

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = SIZE * 4;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * SIZE) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::RED), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        target.size(),
    );
    queue.submit([enc.finish()]);
    if let Some(err) = scope.pop().await {
        panic!("wgpu validation error: {err}");
    }

    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data = slice.get_mapped_range().expect("mapped").to_vec();
    let px = |x: u32, y: u32| {
        let i = (y * row + x * 4) as usize;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    };
    let close = |a: u8, b: f32| (a as f32 - b * 255.0).abs() <= 2.0;

    // Texture row 0 is the top. The wrapper flips y, so the top-left texel
    // has fragCoord = (0.5, 63.5): red ~0, green ~1.
    let top_left = px(0, 0);
    let bottom_right = px(SIZE - 1, SIZE - 1);
    for (p, r, g) in [(top_left, 0.5 / 64.0, 63.5 / 64.0), (bottom_right, 63.5 / 64.0, 0.5 / 64.0)] {
        assert!(close(p[0], r) && close(p[1], g), "{p:?}");
        // b = 2*0.1 + 10*0.01 + 20*0.01 = 0.5 proves offsets 0, 4 and 28.
        assert!(close(p[2], 0.5), "{p:?}");
        assert_eq!(p[3], 255, "alpha is forced to 1.0");
    }
}
