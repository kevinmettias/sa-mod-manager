#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_precision_loss, clippy::indexing_slicing)]

use super::*;
use std::time::Instant;

/// A tile like an aerial view: slow colour drifts, edges and fine detail, with noise on top.
fn sample_tile(width: usize, height: usize) -> ColorImage
{
    let mut state = 0x1234_5678_u32;
    let mut noise = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        return f32::from(u16::try_from(state >> 16).unwrap_or(0)) / 65_535.0 - 0.5;
    };
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height
    {
        for x in 0..width
        {
            let fx = x as f32 / width as f32;
            let fy = y as f32 / height as f32;
            let wave = (fx * 13.0).sin() * (fy * 9.0).cos();
            let grid = if (x / 8 + y / 8) % 2 == 0 { 26.0 } else { 0.0 };
            let edge = if (x as i32 - width as i32 / 3).abs() < 2 || (y as i32 - height as i32 / 2).abs() < 1 { 40.0 } else { 0.0 };
            let r = (110.0 + 70.0 * fx + 30.0 * wave + grid + edge + 4.0 * noise()).clamp(0.0, 255.0) as u8;
            let g = (120.0 + 50.0 * fy + 25.0 * wave + grid + edge + 4.0 * noise()).clamp(0.0, 255.0) as u8;
            let b = (90.0 + 80.0 * wave + grid + edge + 4.0 * noise()).clamp(0.0, 255.0) as u8;
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, 255));
        }
    }
    return ColorImage { size: [width, height], pixels };
}

/// The same pixels, padded to whole blocks the way the encoders do.
fn padded(image: &ColorImage, width: usize, height: usize) -> Vec<Rgba>
{
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height
    {
        for x in 0..width
        {
            let sx = x.min(image.width() - 1);
            let sy = y.min(image.height() - 1);
            pixels.push(image.pixels[sy * image.width() + sx].to_array());
        }
    }
    return pixels;
}

fn decode(strategy: &dyn TileStorageStrategy, tile: &EncodedTile) -> Vec<Rgba>
{
    let (width, height) = (tile.width as usize, tile.height as usize);
    match strategy.id()
    {
        LOSSLESS => return tile.bytes.chunks_exact(4).map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3]]).collect(),
        NEAR_LOSSLESS | QUICK_BC7 => {
            let mut pixels = vec![[0_u8; 4]; width * height];
            for (index_of_block, bytes) in tile.bytes.chunks_exact(16).enumerate() {
                let block = <[u8; 16]>::try_from(bytes).expect("sixteen bytes");
                let decoded = bc7::decode_block(&block);
                let (bx, by) = (index_of_block % (width / 4), index_of_block / (width / 4));
                for (index, pixel) in decoded.into_iter().enumerate() {
                    pixels[(by * 4 + index / 4) * width + bx * 4 + index % 4] = pixel;
                }
            }
            return pixels;
        }
        FAST => {
            let mut pixels = vec![[0_u8; 4]; width * height];
            for (index_of_block, bytes) in tile.bytes.chunks_exact(8).enumerate() {
                let block = <[u8; 8]>::try_from(bytes).expect("eight bytes");
                let decoded = bc1::decode_block(&block);
                let (bx, by) = (index_of_block % (width / 4), index_of_block / (width / 4));
                for (index, pixel) in decoded.into_iter().enumerate() {
                    pixels[(by * 4 + index / 4) * width + bx * 4 + index % 4] = pixel;
                }
            }
            return pixels;
        }
        _ => panic!("no decoder for {}", strategy.id()),
    }
}

/// How close two pictures are, in decibels of peak signal to noise over the channels named.
fn psnr(wanted: &[Rgba], got: &[Rgba], channels: usize) -> f64
{
    let mut squares = 0.0_f64;
    for (one, other) in wanted.iter().zip(got.iter())
    {
        for (a, b) in one.iter().zip(other.iter()).take(channels)
        {
            let error = f64::from(*a) - f64::from(*b);
            squares += error * error;
        }
    }
    let count = (wanted.len().min(got.len()) * channels).max(1) as f64;
    let mse = squares / count;
    return if mse == 0.0 { f64::INFINITY } else { 10.0 * (255.0 * 255.0 / mse).log10() };
}

fn biggest_change(wanted: &[Rgba], got: &[Rgba], channels: usize) -> u8
{
    let mut worst = 0_u8;
    for (one, other) in wanted.iter().zip(got.iter())
    {
        for (a, b) in one.iter().zip(other.iter()).take(channels)
        {
            worst = worst.max(a.abs_diff(*b));
        }
    }
    return worst;
}

#[test]
fn the_strategies_trade_bytes_for_colour_and_time()
{
    let image = sample_tile(128, 96);
    let full = image.pixels.iter().map(|pixel| return pixel.to_array()).collect::<Vec<_>>();
    for strategy in all()
    {
        let begun = Instant::now();
        let encoded = strategy.encode(&image);
        let elapsed = begun.elapsed();
        let decoded = decode(strategy.as_ref(), &encoded);
        let wanted = padded(&image, encoded.width as usize, encoded.height as usize);
        let channels = if strategy.id() == FAST { 3 } else { 4 };
        let quality = psnr(&wanted, &decoded, channels);
        let worst = biggest_change(&wanted, &decoded, channels);
        eprintln!(
            "{}: {} bytes ({} of lossless), {:.3} ms to encode, PSNR {} dB, largest change {}",
            strategy.id(),
            encoded.bytes.len(),
            match strategy.id() { LOSSLESS => "all".to_string(), _ => format!("{:.0}%", 100.0 * encoded.bytes.len() as f64 / (full.len() as f64 * 4.0)) },
            elapsed.as_secs_f64() * 1000.0,
            if quality.is_infinite() { "infinite".to_string() } else { format!("{quality:.2}") },
            worst
        );
        match strategy.id()
        {
            LOSSLESS =>
            {
                assert!(strategy.is_lossless());
                assert_eq!(encoded.bytes.len(), full.len() * 4);
                assert_eq!(decoded, full, "lossless gives back every pixel");
            }
            NEAR_LOSSLESS | QUICK_BC7 =>
            {
                assert!(!strategy.is_lossless());
                assert!(encoded.bytes.len() <= full.len() + 64, "a byte a pixel, four times less than lossless");
                assert!(quality > 30.0, "BC7 keeps close to the picture: {quality}");
                assert!(worst <= 48, "no pixel changes by much: {worst}");
            }
            FAST =>
            {
                assert!(!strategy.is_lossless());
                assert!(encoded.bytes.len() * 2 <= full.len() + 64, "half a byte a pixel, eight times less than lossless");
                assert!(quality > 18.0, "BC1 is rougher but recognizable: {quality}");
            }
            other => panic!("unexpected strategy {other}"),
        }
    }
}

/// Renders one BC7 block on the graphics card, so the format itself is checked and not only
/// this program's own reading of it.
fn gpu_block_pixels(block: &[u8; 16]) -> Option<Vec<[u8; 4]>>
{
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let features = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
    if !features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        return None;
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: features, ..wgpu::DeviceDescriptor::default() }, None)).ok()?;
    let compressed = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("probe"),
        size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &compressed, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        block,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16), rows_per_image: Some(1) },
        wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
    );
    let view = compressed.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Nearest, min_filter: wgpu::FilterMode::Nearest, ..wgpu::SamplerDescriptor::default() });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) }],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(
            "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { let at = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)); return vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0); }\n@group(0) @binding(0) var t: texture_2d<f32>;\n@group(0) @binding(1) var s: sampler;\n@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return textureSample(t, s, p.xy / 4.0); }"
                .into(),
        ),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] })),
        vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: wgpu::PipelineCompilationOptions::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs"), compilation_options: wgpu::PipelineCompilationOptions::default(), targets: &[Some(wgpu::TextureFormat::Rgba8UnormSrgb.into())] }),
        multiview: None,
        cache: None,
    });
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &target_view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 1024, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(4) } },
        wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| { let _ = sender.send(result); });
    let _ = device.poll(wgpu::Maintain::Wait);
    receiver.recv().ok()?.ok()?;
    let data = slice.get_mapped_range();
    let mut pixels = Vec::with_capacity(16);
    for y in 0..4
    {
        for x in 0..4
        {
            let at = y * 256 + x * 4;
            pixels.push([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        }
    }
    drop(data);
    buffer.unmap();
    return Some(pixels);
}

#[test]
fn the_graphics_card_reads_our_bc7_blocks_as_we_do()
{
    let solid: [Rgba; 16] = [[200, 100, 50, 255]; 16];
    let block = bc7::encode_block(&solid);
    let ours = bc7::decode_block(&block);
    let Some(card) = gpu_block_pixels(&block) else { return; };
    for (one, other) in ours.iter().zip(card.iter())
    {
        assert!(one[0].abs_diff(other[0]) <= 2 && one[1].abs_diff(other[1]) <= 2 && one[2].abs_diff(other[2]) <= 2, "ours {one:?} card {other:?}");
    }
    // A block of different colours, so the places along the line are told apart too.
    let mut pattern = [[0_u8; 4]; 16];
    for (index, pixel) in pattern.iter_mut().enumerate()
    {
        let shade = u8::try_from(index.saturating_mul(16)).unwrap_or(255);
        *pixel = [shade, 255_u8.saturating_sub(shade), shade / 2, 255];
    }
    let block = bc7::encode_block(&pattern);
    let ours = bc7::decode_block(&block);
    let card = gpu_block_pixels(&block).expect("the card is still there");
    for (index, (one, other)) in ours.iter().zip(card.iter()).enumerate()
    {
        assert!(one[0].abs_diff(other[0]) <= 2 && one[1].abs_diff(other[1]) <= 2 && one[2].abs_diff(other[2]) <= 2, "at {index}: ours {one:?} card {other:?}");
    }
}

#[test]
fn every_strategy_can_be_named_and_unknown_names_are_refused()
{
    for strategy in all()
    {
        let by_name = by_name(strategy.id()).expect("a named strategy");
        assert_eq!(by_name.format(), strategy.format());
        assert!(by_name.is_lossless() == strategy.is_lossless());
    }
    assert!(by_name("none-such").is_none());
}
