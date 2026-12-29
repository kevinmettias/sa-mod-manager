//! Drawing the world on the graphics card, into a picture of its own that is then put where
//! it is shown. It is drawn anew only when the camera moved or something new came.

mod pipelines;
mod stock;
mod sunlight;

use std::sync::Arc;

use sa_mod_manager_world_scene::Placed;

pub(crate) use self::sunlight::corners_of;
use self::pipelines::{DEPTH, PICTURE, Pipelines, SAMPLES, SHADOW_DEPTH};
use self::stock::{Card, Stock};
use self::sunlight::{POINTS, SunView, TOWARD_SUN};
use crate::camera::{Camera, Seen};
use crate::choice::{Chosen, missed_within};
use crate::ground_paint::GroundPaint;
use crate::loading::Loading;
use crate::mesh::Cover;
use crate::plan::Plan;
use crate::scene::Scene;
use crate::water::Water;

/// So many bytes are handed over with each picture, so that the window goes on smoothly.
const BYTES_AT_ONCE: usize = 48 * 1024 * 1024;
/// The air at the horizon.
const AIR: [f32; 3] = [0.62, 0.74, 0.86];
/// How far one sees in it when standing on the ground, and more from higher up.
const CLEAR_AIR: (f32, f32) = (5200.0, 5.0);
/// How many numbers the shader gets about the view.
const VIEW_NUMBERS: usize = 16 * 3 + 4 * 8;

/// What the graphics card has to be asked for.
#[must_use]
pub fn wanted_features() -> wgpu::Features
{
    return wgpu::Features::TEXTURE_COMPRESSION_BC;
}

/// Whether this one can draw the world.
#[must_use]
pub fn can_draw(device: &wgpu::Device) -> bool
{
    let limits = device.limits();
    return device.features().contains(wanted_features()) && limits.max_storage_buffers_per_shader_stage > 0 && limits.max_texture_array_layers >= 256;
}

/// The picture and what it is drawn with, for one size.
struct Canvas
{
    size: [u32; 2],
    samples: wgpu::TextureView,
    picture: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// The light on water, with what lies under it in this picture.
    on_water: wgpu::BindGroup,
    show: wgpu::BindGroup,
}

pub struct Drawing
{
    pipelines: Pipelines,
    stock: Stock,
    plan: Arc<Plan>,
    view: wgpu::Buffer,
    view_group: wgpu::BindGroup,
    /// The numbers of the things that are drawn, for the picture and for both shadows.
    chosen: [wgpu::Buffer; 3],
    shadows: [wgpu::TextureView; 2],
    shadow_array: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    light: wgpu::BindGroup,
    /// What is painted on the ground, and what it was made from.
    paint: wgpu::TextureView,
    painted: Option<Arc<GroundPaint>>,
    picture_sampler: wgpu::Sampler,
    water: (wgpu::Buffer, u32),
    canvas: Option<Canvas>,
    /// What the picture shows now.
    drawn: Option<Camera>,
}

/// One call to the graphics card: triangles of a part for all things of its body.
struct Call
{
    cover: Cover,
    page: u32,
    block: u64,
    corner: i32,
    numbers: std::ops::Range<u32>,
    things: std::ops::Range<u32>,
}

fn bytes_of(numbers: impl IntoIterator<Item = f32>) -> Vec<u8>
{
    return numbers.into_iter().flat_map(|number| return number.to_le_bytes()).collect();
}

/// The rows of the matrix that brings a model to its place.
fn rows_of(placed: &Placed) -> [f32; 12]
{
    let ([a, b, c], [d, e, f], [g, h, i]) = (placed.turned([1.0, 0.0, 0.0]), placed.turned([0.0, 1.0, 0.0]), placed.turned([0.0, 0.0, 1.0]));
    let [x, y, z] = placed.place;
    return [a, d, g, x, b, e, h, y, c, f, i, z];
}

fn buffer(card: Card<'_>, name: &str, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer
{
    // A buffer without anything cannot be bound.
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX).next_multiple_of(4).max(64);
    let buffer = card.device.create_buffer(&wgpu::BufferDescriptor { label: Some(name), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    card.queue.write_buffer(&buffer, 0, bytes);
    return buffer;
}

fn group(device: &wgpu::Device, name: &str, layout: &wgpu::BindGroupLayout, resources: &[wgpu::BindingResource<'_>]) -> wgpu::BindGroup
{
    let entries: Vec<_> = (0..).zip(resources).map(|(binding, resource)| return wgpu::BindGroupEntry { binding, resource: resource.clone() }).collect();
    return device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(name), layout, entries: &entries });
}

/// What all surfaces need to be lit: the shadows, and the paint on the ground.
fn in_light<'a>(shadows: &'a wgpu::TextureView, compared: &'a wgpu::Sampler, paint: &'a wgpu::TextureView, smooth: &'a wgpu::Sampler) -> [wgpu::BindingResource<'a>; 4]
{
    return [wgpu::BindingResource::TextureView(shadows), wgpu::BindingResource::Sampler(compared), wgpu::BindingResource::TextureView(paint), wgpu::BindingResource::Sampler(smooth)];
}

/// A picture with so many points a side.
fn paint_of(card: Card<'_>, side: u32, points: &[[u8; 4]]) -> wgpu::TextureView
{
    let size = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
    let texture = card.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("paint"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: PICTURE,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side.saturating_mul(4)), rows_per_image: None };
    card.queue.write_texture(texture.as_image_copy(), points.as_flattened(), layout, size);
    return texture.create_view(&wgpu::TextureViewDescriptor::default());
}

/// A depth that is written, and begins with this everywhere.
fn kept_depth(view: &wgpu::TextureView, cleared: f32) -> wgpu::RenderPassDepthStencilAttachment<'_>
{
    let depth_ops = Some(wgpu::Operations { load: wgpu::LoadOp::Clear(cleared), store: wgpu::StoreOp::Store });
    return wgpu::RenderPassDepthStencilAttachment { view, depth_ops, stencil_ops: None };
}

/// What the shader is told about the view, in the order it has it.
fn view_bytes(seen: &Seen, suns: &[SunView; 2], paint: Option<&GroundPaint>) -> Vec<u8>
{
    let with = |[x, y, z]: [f32; 3], last: f32| return [x, y, z, last];
    let [close, wide] = suns;
    let clear = CLEAR_AIR.0 + seen.eye[2].max(0.0) * CLEAR_AIR.1;
    let vectors = [
        with(seen.eye, 1.0),
        with(seen.right, seen.reach[0]),
        with(seen.up, seen.reach[1]),
        with(seen.forward, seen.nearest),
        with(TOWARD_SUN, 0.0),
        with(AIR, clear),
        [close.point(), wide.point(), 0.0, 0.0],
        // Without paint the place is far beyond the world.
        paint.map_or([1e9, 1e9, 1.0, 1.0], |paint| return [paint.corner[0], paint.corner[1], paint.sides[0], paint.sides[1]]),
    ];
    let matrices = [seen.matrix(), close.matrix(), wide.matrix()];
    return bytes_of(matrices.into_iter().flatten().chain(vectors).flatten());
}

impl Drawing
{
    /// `shown_as` is the form of the picture that [`Self::show`] draws into.
    #[must_use]
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene, shown_as: wgpu::TextureFormat) -> Self
    {
        let (world, plan) = (&scene.world, &scene.plan);
        let card = Card { device, queue };
        let stock = Stock::new(device);
        let pipelines = Pipelines::new(device, &stock.layout, shown_as);
        let view = buffer(card, "view", wgpu::BufferUsages::UNIFORM, &[0; VIEW_NUMBERS * 4]);
        let places = bytes_of(plan.things.iter().flat_map(|thing| return rows_of(&thing.placed)));
        let places = buffer(card, "things", wgpu::BufferUsages::STORAGE, &places);
        let view_group = group(device, "view", &pipelines.view_layout, &[view.as_entire_binding(), places.as_entire_binding()]);
        let room = vec![0; plan.things.len().saturating_mul(4)];
        let shadow = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadows"),
            size: wgpu::Extent3d { width: POINTS, height: POINTS, depth_or_array_layers: 2 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layer = |number: u32| {
            return shadow.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: number, array_layer_count: Some(1), ..wgpu::TextureViewDescriptor::default() });
        };
        let (least, most) = corners_of(world);
        let water = Water::of(world, least, most).corners;
        let corners = u32::try_from(water.len()).unwrap_or(0);
        let shadow_array = shadow.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..wgpu::TextureViewDescriptor::default() });
        let smooth = wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..wgpu::SamplerDescriptor::default() };
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), ..smooth.clone() });
        let picture_sampler = device.create_sampler(&smooth);
        let paint = paint_of(card, 1, &[[0; 4]]);
        let light = group(device, "light", &pipelines.light_layout, &in_light(&shadow_array, &shadow_sampler, &paint, &picture_sampler));
        return Self {
            pipelines,
            stock,
            plan: Arc::clone(plan),
            view,
            view_group,
            chosen: ["seen", "in close shadow", "in wide shadow"].map(|name| return buffer(card, name, wgpu::BufferUsages::VERTEX, &room)),
            shadows: [layer(0), layer(1)],
            shadow_array,
            shadow_sampler,
            light,
            paint,
            painted: None,
            picture_sampler,
            water: (buffer(card, "water", wgpu::BufferUsages::VERTEX, &bytes_of(water.into_iter().flatten())), corners),
            canvas: None,
            drawn: None,
        };
    }

    /// Lay this over the ground from now on, or nothing.
    pub fn paint(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, wanted: Option<&Arc<GroundPaint>>)
    {
        let is_same = match (&self.painted, wanted)
        {
            (Some(own), Some(wanted)) => Arc::ptr_eq(own, wanted),
            (own, wanted) => own.is_none() && wanted.is_none(),
        };
        if is_same
        {
            return;
        }
        let card = Card { device, queue };
        self.paint = wanted.map_or_else(|| return paint_of(card, 1, &[[0; 4]]), |wanted| return paint_of(card, GroundPaint::side(), &wanted.points));
        self.painted = wanted.cloned();
        self.light = group(device, "light", &self.pipelines.light_layout, &in_light(&self.shadow_array, &self.shadow_sampler, &self.paint, &self.picture_sampler));
        // The light on the water is a part of it.
        (self.canvas, self.drawn) = (None, None);
    }

    /// Take what was read meanwhile. Returns whether more may wait already.
    pub fn take(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, loading: &Loading) -> bool
    {
        let is_new = self.stock.take(Card { device, queue }, loading, BYTES_AT_ONCE);
        if is_new
        {
            self.drawn = None;
        }
        return is_new;
    }

    /// Draw the world as this camera sees it, unless the picture shows that already.
    /// `loading` learns what is worth reading for it.
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, (camera, size): (&Camera, [u32; 2]), loading: &Loading)
    {
        let longest = device.limits().max_texture_dimension_2d;
        let size = size.map(|side| return side.clamp(1, longest));
        if self.canvas.as_ref().is_none_or(|canvas| return canvas.size != size)
        {
            (self.canvas, self.drawn) = (Some(self.canvas_of(device, size)), None);
        }
        if self.drawn == Some(*camera)
        {
            return;
        }
        self.drawn = Some(*camera);
        // cast: allow a picture has some thousand points a side
        let [width, height] = size.map(|side| return side as f32);
        let seen = camera.seen(width / height);
        let suns = SunView::both(camera);
        queue.write_buffer(&self.view, 0, &view_bytes(&seen, &suns, self.painted.as_deref()));
        loading.look_at([camera.target[0], camera.target[1]], self.worth_reading(&seen, height));
        let bodies = &self.stock.bodies;
        let is_there = |body: u32| return bodies.contains_key(&body);
        let [close, wide] = suns.map(|sun| return self.plan.throwing(|middle, reach| return sun.is_touched(middle, reach), is_there));
        let chosen = [self.plan.seen(&seen, height, is_there), close, wide];
        let calls = [&chosen[0], &chosen[1], &chosen[2]].map(|chosen| return self.calls(chosen));
        for (buffer, chosen) in self.chosen.iter().zip(&chosen)
        {
            queue.write_buffer(buffer, 0, &chosen.things.iter().flat_map(|thing| return thing.to_le_bytes()).collect::<Vec<u8>>());
        }
        for ((layer, ways), (things, calls)) in self.shadows.iter().zip(&self.pipelines.shadows).zip(self.chosen.iter().zip(&calls).skip(1))
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(kept_depth(layer, 1.0)),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.view_group, &[]);
            self.draw_calls(&mut pass, things, calls, |cover| {
                return match cover
                {
                    Cover::Solid => Some(&ways[0]),
                    Cover::Holed => Some(&ways[1]),
                    Cover::Thin => None,
                };
            });
        }
        self.draw_picture(encoder, &calls[0]);
    }

    /// How far from the place that is looked at something is still worth reading itself.
    fn worth_reading(&self, seen: &Seen, points: f32) -> f32
    {
        if !self.plan.is_in_blocks
        {
            return f32::MAX;
        }
        // On the ground, as far as the simple versions leave something to be missed.
        let within = missed_within(seen, points);
        return (within * within - seen.eye[2] * seen.eye[2]).max(0.0).sqrt();
    }

    fn draw_picture(&self, encoder: &mut wgpu::CommandEncoder, calls: &[Call])
    {
        let Some(canvas) = &self.canvas else
        {
            return;
        };
        let color = |target, load| return [Some(wgpu::RenderPassColorAttachment { view: &canvas.samples, resolve_target: target, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world"),
            color_attachments: &color(None, wgpu::LoadOp::Clear(wgpu::Color::BLACK)),
            depth_stencil_attachment: Some(kept_depth(&canvas.depth, 0.0)),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_bind_group(0, &self.view_group, &[]);
        pass.set_pipeline(&self.pipelines.sky);
        pass.draw(0..3, 0..1);
        pass.set_bind_group(2, &self.light, &[]);
        self.draw_calls(&mut pass, &self.chosen[0], calls, |cover| {
            return Some(match cover
            {
                Cover::Solid => &self.pipelines.solid,
                Cover::Holed => &self.pipelines.holed,
                Cover::Thin => &self.pipelines.thin,
            });
        });
        drop(pass);
        // The water reads how deep the ground lies, so that is not written any more.
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water"),
            color_attachments: &color(Some(&canvas.picture), wgpu::LoadOp::Load),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &canvas.depth, depth_ops: None, stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        // The water has no skin, but the way it is drawn has a place for one.
        if let Some(any) = calls.iter().find_map(|call| return self.stock.skins(call.page))
        {
            pass.set_pipeline(&self.pipelines.water);
            pass.set_bind_group(0, &self.view_group, &[]);
            pass.set_bind_group(1, any, &[]);
            pass.set_bind_group(2, &canvas.on_water, &[]);
            pass.set_vertex_buffer(0, self.water.0.slice(..));
            pass.draw(0..self.water.1, 0..1);
        }
    }

    /// What has to be drawn for the chosen things, sorted so that little has to be changed
    /// from one call to the next.
    fn calls(&self, chosen: &Chosen) -> Vec<Call>
    {
        let mut calls: Vec<Call> = chosen
            .bodies
            .iter()
            .filter_map(|(body, first, count)| return Some((self.stock.bodies.get(body)?, *first..first.saturating_add(*count))))
            .flat_map(|(stored, things)| {
                return stored.parts.iter().map(move |part| return Call {
                    cover: part.cover,
                    page: part.page,
                    block: stored.block,
                    corner: stored.corner,
                    numbers: part.first..part.first.saturating_add(part.count),
                    things: things.clone(),
                });
            })
            .collect();
        calls.sort_unstable_by_key(|call| return (call.cover, call.page, call.block));
        return calls;
    }

    fn draw_calls<'p>(&self, pass: &mut wgpu::RenderPass<'_>, things: &wgpu::Buffer, calls: &[Call], way: impl Fn(Cover) -> Option<&'p wgpu::RenderPipeline>)
    {
        let (mut cover, mut page, mut block) = (None, None, None);
        pass.set_vertex_buffer(1, things.slice(..));
        for call in calls
        {
            if cover != Some(call.cover)
            {
                let Some(way) = way(call.cover) else
                {
                    continue;
                };
                pass.set_pipeline(way);
                cover = Some(call.cover);
            }
            if page != Some(call.page)
            {
                let Some(skins) = self.stock.skins(call.page) else
                {
                    continue;
                };
                pass.set_bind_group(1, skins, &[]);
                page = Some(call.page);
            }
            if block != Some(call.block)
            {
                let Some(stored) = self.stock.block(call.block) else
                {
                    continue;
                };
                pass.set_vertex_buffer(0, stored.corners.slice(..));
                pass.set_index_buffer(stored.numbers.slice(..), wgpu::IndexFormat::Uint32);
                block = Some(call.block);
            }
            pass.draw_indexed(call.numbers.clone(), call.corner, call.things.clone());
        }
    }

    fn canvas_of(&self, device: &wgpu::Device, size: [u32; 2]) -> Canvas
    {
        let picture = |name: &str, format: wgpu::TextureFormat, sample_count: u32, usage: wgpu::TextureUsages| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(name),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            return texture.create_view(&wgpu::TextureViewDescriptor::default());
        };
        let samples = picture("samples", PICTURE, SAMPLES, wgpu::TextureUsages::empty());
        let depth = picture("depth", DEPTH, SAMPLES, wgpu::TextureUsages::TEXTURE_BINDING);
        let finished = picture("finished", PICTURE, 1, wgpu::TextureUsages::TEXTURE_BINDING);
        let mut resources = in_light(&self.shadow_array, &self.shadow_sampler, &self.paint, &self.picture_sampler).to_vec();
        resources.push(wgpu::BindingResource::TextureView(&depth));
        let on_water = group(device, "light on water", &self.pipelines.water_layout, &resources);
        let show = group(device, "show", &self.pipelines.show_layout, &[wgpu::BindingResource::TextureView(&finished), wgpu::BindingResource::Sampler(&self.picture_sampler)]);
        return Canvas { size, samples, picture: finished, depth, on_water, show };
    }

    /// Put the finished picture into a pass, over all of its part of the screen.
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>)
    {
        if let Some(canvas) = &self.canvas
        {
            pass.set_pipeline(&self.pipelines.show);
            pass.set_bind_group(0, &canvas.show, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
