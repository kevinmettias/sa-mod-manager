//! The tiles of the maps on the graphics card: one texture with a layer for each tile,
//! drawn together in one pass. The camera and the colours of the map go to the shader in a
//! uniform, so a frame hands over only its visible tiles and nothing is worked out on the
//! processor that the graphics card can do itself.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use eframe::egui::{self, Rect};
use eframe::egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;

use super::map_look::Grading;
use super::map_picture::TILE_SIDE;
pub(crate) use self::storage::{EncodedTile, TileStorageStrategy};
use self::uniform::{DRAW_BYTES, uniform_bytes};
use crate::graphics::ShownAs;

mod storage;
mod uniform;

/// The side of one tile's layer, in texels: the tile's own side and its border of one texel
/// on each side, which linear filtering reads instead of its neighbours.
pub(crate) const LAYER_SIDE: usize = TILE_SIDE + 2;

/// How many tiles the textures hold at once. A large canvas needs about forty; the rest
/// are the coarser tiles that stand in while a finer one is painted, and the picture before.
pub(crate) const LAYERS: u32 = 64;

/// How many layers one texture holds. The second texture is made only when the first is
/// full, so a window that shows a handful of tiles keeps half of the memory for its layers.
pub(crate) const LAYERS_PER_TEXTURE: u32 = 32;

/// How many textures hold all the layers.
pub(crate) const TEXTURES: u32 = LAYERS / LAYERS_PER_TEXTURE;

/// One tile as the shader draws it: where it lies on its level, the part of its layer it
/// shows, which layer it is, and how much of it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TileInstance
{
    /// Left, top, right and bottom in pixels of the level.
    pub(crate) rect: [f32; 4],
    pub(crate) tile: TilePlacement,
    /// How much of the tile shows: less while another picture comes through it.
    pub(crate) alpha: f32,
}

/// Where a tile's picture lies in the graphics card's texture: its layer, and the part of
/// that layer it fills, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TilePlacement
{
    pub(crate) layer: u32,
    pub(crate) uv: Rect,
}

/// What one pass of tiles is drawn with: where the picture lies on the screen, which level
/// its tiles are of, the colours it is shown in, and the tiles in sight.
pub(crate) struct TileBatch
{
    /// The part of the screen the pass draws into, in points.
    pub(crate) area: Rect,
    /// Where the picture lies on the screen, in points.
    pub(crate) placed: Rect,
    /// The size of the level the tiles are of, in pixels.
    pub(crate) level_size: [usize; 2],
    pub(crate) look: Grading,
    /// The opacity of the painter that asked for them.
    pub(crate) opacity: f32,
    /// The pass of the window the tiles belong to: the buffers start over with each.
    pub(crate) run: u64,
    pub(crate) instances: Vec<TileInstance>,
}

impl TileInstance
{
    pub(crate) fn of(rect: [f32; 4], tile: TilePlacement, alpha: f32) -> Self
    {
        return Self { rect, tile, alpha };
    }

    fn floats(self) -> [f32; INSTANCE_FLOATS]
    {
        let [left, top, right, bottom] = self.rect;
        let uv = self.tile.uv;
        // cast: allow a layer is far below what an f32 holds exactly
        return [left, top, right, bottom, uv.min.x, uv.min.y, uv.max.x, uv.max.y, self.tile.layer as f32, self.alpha];
    }
}

/// The handle the window and its shaders share the graphics card's state through.
#[derive(Clone, Default)]
pub(crate) struct MapTiles
{
    shared: Arc<Mutex<Shared>>,
}

impl MapTiles
{
    /// The tiles kept by the strategy of this name, instead of the one the environment asks for.
    pub(crate) fn with_strategy(id: &str) -> Result<Self, String>
    {
        let strategy = storage::by_name(id).ok_or_else(|| return format!("there is no tile storage called `{id}`"))?;
        return Ok(Self { shared: Arc::new(Mutex::new(Shared { strategy: Some(strategy), ..Shared::default() })) });
    }

    /// The strategy the tiles are kept by: the one asked for, or the environment's. The
    /// painter threads encode tiles with it, before handing them over.
    pub(crate) fn strategy(&self) -> Arc<dyn TileStorageStrategy>
    {
        return Arc::clone(locked(&self.shared).strategy.get_or_insert_with(storage::from_environment));
    }

    /// Hand a painted tile, already encoded in the format of the strategy that made it, over
    /// to the graphics card: it goes into `layer` before the next picture is drawn.
    pub(crate) fn queue(&self, layer: u32, format: wgpu::TextureFormat, token: u64, encoded: EncodedTile)
    {
        locked(&self.shared).pending.push(Upload { layer, format, token, encoded });
    }

    /// The tokens of the tiles handed over in a format the card cannot take, so they are
    /// painted again in the format it can.
    pub(crate) fn take_rejected(&self) -> Vec<u64>
    {
        return std::mem::take(&mut locked(&self.shared).rejected);
    }

    /// Draw these tiles into the painter's part of the screen, in one pass.
    pub(crate) fn paint(&self, painter: &egui::Painter, batch: TileBatch)
    {
        if batch.instances.is_empty() || batch.area.width() <= 0.0 || batch.area.height() <= 0.0
        {
            return;
        }
        let area = batch.area;
        let picture = TilePicture { shared: Arc::clone(&self.shared), batch, prepared: Mutex::new(None) };
        painter.add(Callback::new_paint_callback(area, picture));
    }
}

struct Upload
{
    layer: u32,
    format: wgpu::TextureFormat,
    /// Which tile this is, so the window can forget one the card cannot take.
    token: u64,
    encoded: EncodedTile,
}

struct TilePicture
{
    shared: Arc<Mutex<Shared>>,
    batch: TileBatch,
    prepared: Mutex<Option<Prepared>>,
}

#[derive(Clone, Copy)]
struct Prepared
{
    uniform_offset: u32,
    instance_offset: u32,
    count: u32,
}

impl CallbackTrait for TilePicture
{
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer>
    {
        let Some(ShownAs(format)) = resources.get::<ShownAs>().copied() else
        {
            return Vec::new();
        };
        let mut shared = locked(&self.shared);
        shared.ready(device, queue, format);
        shared.start_run(device, queue, self.batch.run);
        let written = shared
            .write_uniform(device, queue, &uniform_bytes(&self.batch, screen))
            .and_then(|uniform_offset| {
                let (instance_offset, count) = shared.write_instances(device, queue, &self.batch.instances)?;
                return Some(Prepared {
                    uniform_offset: u32::try_from(uniform_offset).ok()?,
                    instance_offset: u32::try_from(instance_offset).ok()?,
                    count,
                });
            });
        *locked(&self.prepared) = written;
        return Vec::new();
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, _resources: &CallbackResources)
    {
        let Some(prepared) = *locked(&self.prepared) else
        {
            return;
        };
        let shared = locked(&self.shared);
        let (Some(pipeline), Some(bind_group), Some(quad), Some(indices), Some(instances)) =
            (&shared.pipeline, &shared.bind_group, &shared.quad_buffer, &shared.index_buffer, &shared.instance_buffer)
        else
        {
            return;
        };
        let begin = u64::from(prepared.instance_offset);
        let end = begin.saturating_add(u64::from(prepared.count).saturating_mul(INSTANCE_BYTES));
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[prepared.uniform_offset]);
        pass.set_vertex_buffer(0, quad.slice(..));
        pass.set_vertex_buffer(1, instances.slice(begin..end));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..6, 0, 0..prepared.count);
    }
}

/// The size of one instance in the vertex buffer: its ten numbers of four bytes each.
const INSTANCE_FLOATS: usize = 10;
const INSTANCE_BYTES: u64 = (INSTANCE_FLOATS * 4) as u64;
const INSTANCE_ALIGN: u64 = 64;
const UNIFORM_START: u64 = 4096;
const INSTANCE_START: u64 = 4096 * 4;

/// The corners of a tile's quad, from its top left to its bottom right.
const QUAD: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];

/// Two triangles over those corners.
const INDICES: [u16; 6] = [0, 1, 2, 2, 1, 3];

#[derive(Default)]
struct Shared
{
    pending: Vec<Upload>,
    rejected: Vec<u64>,
    /// How the pixels of a tile are kept: the pixels as they are, or compressed.
    strategy: Option<Arc<dyn TileStorageStrategy>>,
    is_ready: bool,
    textures: Vec<wgpu::Texture>,
    views: Vec<wgpu::TextureView>,
    sampler: Option<wgpu::Sampler>,
    layout: Option<wgpu::BindGroupLayout>,
    pipeline: Option<wgpu::RenderPipeline>,
    pipeline_format: Option<wgpu::TextureFormat>,
    uniform_buffer: Option<wgpu::Buffer>,
    uniform_capacity: u64,
    uniform_align: u64,
    bind_group: Option<wgpu::BindGroup>,
    instance_buffer: Option<wgpu::Buffer>,
    instance_capacity: u64,
    /// The bytes of the last frame's instances, kept to be written over again.
    instance_bytes: Vec<u8>,
    quad_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,
    run: Option<u64>,
    next_uniform: u64,
    next_instance: u64,
}

impl Shared
{
    /// The texture, the layout and the two still buffers: made once for the card.
    fn ready(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat)
    {
        if !self.is_ready
        {
            let strategy = self.strategy.get_or_insert_with(storage::from_environment);
            // A card without compressed textures keeps the tiles as they are.
            if strategy.format() != wgpu::TextureFormat::Rgba8Unorm && !device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
            {
                *strategy = Arc::new(storage::LosslessRgba8);
            }
            let format_of_tiles = strategy.format();
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("map_tiles"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: wgpu::BufferSize::new(DRAW_BYTES) },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let (texture, view) = array_texture(device, format_of_tiles);
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("map_tiles"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::FilterMode::Nearest,
                ..wgpu::SamplerDescriptor::default()
            });
            let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("map_tiles_quad"),
                size: 32,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let quad_bytes: Vec<u8> = QUAD.iter().flat_map(|corner| return corner.iter()).flat_map(|number| return number.to_le_bytes()).collect();
            queue.write_buffer(&quad_buffer, 0, &quad_bytes);
            let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("map_tiles_indices"),
                size: 16,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let index_bytes: Vec<u8> = INDICES.iter().flat_map(|index| return index.to_le_bytes()).collect();
            queue.write_buffer(&index_buffer, 0, &index_bytes);
            self.uniform_align = device.limits().min_uniform_buffer_offset_alignment.max(1).into();
            self.layout = Some(layout);
            self.textures = vec![texture];
            self.views = vec![view];
            self.sampler = Some(sampler);
            self.quad_buffer = Some(quad_buffer);
            self.index_buffer = Some(index_buffer);
            self.is_ready = true;
        }
        if self.pipeline_format != Some(format) || self.pipeline.is_none()
        {
            let Some(layout) = self.layout.as_ref() else
            {
                return;
            };
            self.pipeline = Some(pipeline(device, format, layout));
            self.pipeline_format = Some(format);
        }
    }

    /// Start the buffers over for a new pass of the window, and put the tiles painted since
    /// the last one into their layers.
    fn start_run(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, run: u64)
    {
        if self.run == Some(run)
        {
            return;
        }
        self.run = Some(run);
        self.next_uniform = 0;
        self.next_instance = 0;
        let format = self.strategy.as_ref().map(|strategy| return strategy.format());
        let mut uploads = Vec::with_capacity(self.pending.len());
        for upload in std::mem::take(&mut self.pending)
        {
            if Some(upload.format) == format
            {
                uploads.push(upload);
            }
            else
            {
                // The card keeps tiles in another format than the one this was made for.
                self.rejected.push(upload.token);
            }
        }
        if uploads.iter().any(|upload| return upload.layer >= LAYERS_PER_TEXTURE)
            && self.textures.len() < usize::try_from(TEXTURES).unwrap_or(0)
            && let Some(format) = format
        {
            let (texture, view) = array_texture(device, format);
            self.textures.push(texture);
            self.views.push(view);
            if self.uniform_buffer.is_some()
            {
                let _ = self.rebuild_bind_group(device);
            }
        }
        for upload in uploads
        {
            let Some(index) = usize::try_from(upload.layer / LAYERS_PER_TEXTURE).ok() else
            {
                continue;
            };
            let Some(texture) = self.textures.get(index) else
            {
                continue;
            };
            // cast: allow a tile is 512 texels a side
            let longest = u32::try_from(LAYER_SIDE).unwrap_or(512);
            if upload.encoded.width == 0 || upload.encoded.height == 0 || upload.encoded.width > longest || upload.encoded.height > longest
            {
                self.rejected.push(upload.token);
                continue;
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: 0, z: upload.layer % LAYERS_PER_TEXTURE }, aspect: wgpu::TextureAspect::All },
                &upload.encoded.bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(upload.encoded.bytes_per_row), rows_per_image: Some(upload.encoded.rows_per_image) },
                wgpu::Extent3d { width: upload.encoded.width, height: upload.encoded.height, depth_or_array_layers: 1 },
            );
        }
    }

    /// The uniform buffer, the bind group over it, and the room in it for this pass's draws.
    fn ready_uniform(&mut self, device: &wgpu::Device, wanted: u64) -> bool
    {
        if self.uniform_buffer.as_ref().is_some_and(|buffer| return buffer.size() >= wanted)
        {
            return self.bind_group.is_some();
        }
        let capacity = self.uniform_capacity.saturating_mul(2).max(UNIFORM_START).max(wanted);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("map_tiles_uniforms"),
            size: capacity,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.uniform_buffer = Some(buffer);
        self.uniform_capacity = capacity;
        return self.rebuild_bind_group(device);
    }

    /// The bind group over the uniforms and the tile textures. Until the second texture is
    /// needed, the first stands in for it.
    fn rebuild_bind_group(&mut self, device: &wgpu::Device) -> bool
    {
        let (Some(layout), Some(first), Some(sampler), Some(buffer)) = (self.layout.clone(), self.views.first().cloned(), self.sampler.clone(), self.uniform_buffer.as_ref()) else
        {
            return false;
        };
        let second = self.views.get(1).cloned().unwrap_or_else(|| return first.clone());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map_tiles"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer, offset: 0, size: wgpu::BufferSize::new(DRAW_BYTES) }) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&first) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&second) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        self.bind_group = Some(bind_group);
        return true;
    }

    fn write_uniform(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) -> Option<u64>
    {
        let offset = self.next_uniform;
        let end = offset.checked_add(DRAW_BYTES)?;
        if !self.ready_uniform(device, end)
        {
            return None;
        }
        queue.write_buffer(self.uniform_buffer.as_ref()?, offset, bytes);
        self.next_uniform = end.checked_next_multiple_of(self.uniform_align.max(1))?;
        return Some(offset);
    }

    fn write_instances(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, instances: &[TileInstance]) -> Option<(u64, u32)>
    {
        let count = u32::try_from(instances.len()).ok()?;
        let length = INSTANCE_BYTES.checked_mul(u64::from(count))?;
        let offset = self.next_instance;
        let end = offset.checked_add(length)?;
        if self.instance_buffer.as_ref().is_none_or(|buffer| return buffer.size() < end)
        {
            let capacity = self.instance_capacity.saturating_mul(2).max(INSTANCE_START).max(end);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("map_tiles_instances"),
                size: capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_buffer = Some(buffer);
            self.instance_capacity = capacity;
        }
        let mut bytes = std::mem::take(&mut self.instance_bytes);
        bytes.clear();
        bytes.reserve(usize::try_from(count).unwrap_or(0).saturating_mul(INSTANCE_BYTES as usize));
        for instance in instances
        {
            for number in instance.floats()
            {
                bytes.extend_from_slice(&number.to_le_bytes());
            }
        }
        queue.write_buffer(self.instance_buffer.as_ref()?, offset, &bytes);
        bytes.clear();
        self.instance_bytes = bytes;
        self.next_instance = end.checked_next_multiple_of(INSTANCE_ALIGN)?;
        return Some((offset, count));
    }
}

/// One texture holding a part of the tile layers, and its view.
fn array_texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> (wgpu::Texture, wgpu::TextureView)
{
    // cast: allow a tile layer is 512 texels a side
    let side = u32::try_from(LAYER_SIDE).unwrap_or(512);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("map_tiles"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: LAYERS_PER_TEXTURE },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("map_tiles"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..wgpu::TextureViewDescriptor::default()
    });
    return (texture, view);
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat, layout: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline
{
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("map_tiles"),
        source: wgpu::ShaderSource::Wgsl(include_str!("map_tiles/tiles.wgsl").into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("map_tiles"),
        bind_group_layouts: &[layout],
        push_constant_ranges: &[],
    });
    let options = wgpu::PipelineCompilationOptions::default;
    let entry = if format.is_srgb() { "fs_linear_framebuffer" } else { "fs_gamma_framebuffer" };
    return device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("map_tiles"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: options(),
            buffers: &[
                wgpu::VertexBufferLayout {
                    array_stride: 8,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                },
                wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32, 4 => Float32],
                },
            ],
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..wgpu::PrimitiveState::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: options(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
                    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::OneMinusDstAlpha, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    });
}

fn locked<Held>(mutex: &Mutex<Held>) -> MutexGuard<'_, Held>
{
    return mutex.lock().unwrap_or_else(PoisonError::into_inner);
}

#[cfg(test)]
mod tests;
