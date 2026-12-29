//! The world as it lies on the graphics card, and how a look at it is drawn. All looks share
//! it: it does not know who looks.

use std::sync::Arc;

use sa_mod_manager_world_scene::Placed;

use super::look::Look;
use super::pipelines::Pipelines;
use super::stock::{Card, Stock};
use super::sunlight::{SunView, TOWARD_SUN, corners_of};
use crate::camera::{Camera, Seen};
use crate::choice::{Chosen, missed_within};
use crate::ground_paint::GroundPaint;
use crate::loading::Loading;
use crate::mesh::Cover;
use crate::plan::Plan;
use crate::scene::Scene;
use crate::water::Water;

/// The air at the horizon.
const AIR: [f32; 3] = [0.62, 0.74, 0.86];
/// How far one sees in it when standing on the ground, and more from higher up.
const CLEAR_AIR: (f32, f32) = (5200.0, 5.0);
/// Around a place that has to be seen so many metres are cut open.
const OPENED: f32 = 34.0;

pub(super) struct Stage
{
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) pipelines: Pipelines,
    stock: Stock,
    pub(super) plan: Arc<Plan>,
    /// Where each thing stands.
    pub(super) places: wgpu::Buffer,
    pub(super) shadow_sampler: wgpu::Sampler,
    pub(super) picture_sampler: wgpu::Sampler,
    water: (wgpu::Buffer, u32),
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

pub(super) fn buffer(card: Card<'_>, name: &str, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer
{
    // A buffer without anything cannot be bound.
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX).next_multiple_of(4).max(64);
    let buffer = card.device.create_buffer(&wgpu::BufferDescriptor { label: Some(name), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    card.queue.write_buffer(&buffer, 0, bytes);
    return buffer;
}

pub(super) fn group(device: &wgpu::Device, name: &str, layout: &wgpu::BindGroupLayout, resources: &[wgpu::BindingResource<'_>]) -> wgpu::BindGroup
{
    let entries: Vec<_> = (0..).zip(resources).map(|(binding, resource)| return wgpu::BindGroupEntry { binding, resource: resource.clone() }).collect();
    return device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(name), layout, entries: &entries });
}

/// A depth that is written, and begins with this everywhere.
fn kept_depth(view: &wgpu::TextureView, cleared: f32) -> wgpu::RenderPassDepthStencilAttachment<'_>
{
    let depth_ops = Some(wgpu::Operations { load: wgpu::LoadOp::Clear(cleared), store: wgpu::StoreOp::Store });
    return wgpu::RenderPassDepthStencilAttachment { view, depth_ops, stencil_ops: None };
}

/// What the shader is told about the view, in the order it has it.
fn view_bytes((camera, seen): (&Camera, &Seen), suns: &[SunView; 2], paint: Option<&GroundPaint>) -> Vec<u8>
{
    let with = |[x, y, z]: [f32; 3], last: f32| return [x, y, z, last];
    let [close, wide] = suns;
    let clear = CLEAR_AIR.0 + seen.eye[2].max(0.0) * CLEAR_AIR.1;
    let vectors = [
        with(seen.eye, 1.0),
        with(seen.right, seen.reach[0]),
        with(seen.up, seen.reach[1]),
        with(seen.to_middle(), seen.nearest),
        with(TOWARD_SUN, 0.0),
        with(AIR, clear),
        [close.point(), wide.point(), 0.0, 0.0],
        // Without paint the place is far beyond the world.
        paint.map_or([1e9, 1e9, 1.0, 1.0], |paint| return [paint.corner[0], paint.corner[1], paint.sides[0], paint.sides[1]]),
        camera.open_to.map_or([0.0; 4], |place| return with(place, OPENED)),
    ];
    let matrices = [seen.matrix(), close.matrix(), wide.matrix()];
    return bytes_of(matrices.into_iter().flatten().chain(vectors).flatten());
}

impl Stage
{
    pub(super) fn of(device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene, shown_as: wgpu::TextureFormat) -> Self
    {
        let card = Card { device, queue };
        let stock = Stock::new(device);
        let places = bytes_of(scene.plan.things.iter().flat_map(|thing| return rows_of(&thing.placed)));
        let (least, most) = corners_of(&scene.world);
        let water = Water::of(&scene.world, least, most).corners;
        let corners = u32::try_from(water.len()).unwrap_or(0);
        let smooth = wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..wgpu::SamplerDescriptor::default() };
        return Self {
            pipelines: Pipelines::new(device, &stock.layout, shown_as),
            stock,
            plan: Arc::clone(&scene.plan),
            places: buffer(card, "things", wgpu::BufferUsages::STORAGE, &places),
            shadow_sampler: device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), ..smooth.clone() }),
            picture_sampler: device.create_sampler(&smooth),
            water: (buffer(card, "water", wgpu::BufferUsages::VERTEX, &bytes_of(water.into_iter().flatten())), corners),
            device: device.clone(),
            queue: queue.clone(),
        };
    }

    pub(super) fn card(&self) -> Card<'_>
    {
        return Card { device: &self.device, queue: &self.queue };
    }

    /// Whether the graphics card had no room for something of the world.
    pub(super) fn is_full(&self) -> bool
    {
        return self.stock.is_full;
    }

    /// Take what was read, up to about so many bytes. Returns whether anything came.
    pub(super) fn take(&mut self, loading: &Loading, most: usize) -> bool
    {
        return self.stock.take(Card { device: &self.device, queue: &self.queue }, loading, most);
    }

    /// Draw what a camera sees into the picture of a look. The shadows are the same for all
    /// parts of a picture, so they can be left as they are.
    pub(super) fn draw(&self, encoder: &mut wgpu::CommandEncoder, look: &Look, (camera, seen): (&Camera, &Seen), are_shadows_new: bool)
    {
        let Some(canvas) = &look.canvas else
        {
            return;
        };
        // cast: allow a picture has some thousand points a side
        let height = canvas.size[1] as f32;
        let suns = SunView::both(camera);
        self.queue.write_buffer(&look.view, 0, &view_bytes((camera, seen), &suns, look.painted.as_deref()));
        let is_there = |body: u32| return self.stock.bodies.contains_key(&body);
        let taken = self.taken(&look.chosen[0], &self.plan.seen(seen, height, is_there));
        if are_shadows_new
        {
            for (((sun, layer), ways), things) in suns.iter().zip(&look.shadows).zip(&self.pipelines.shadows).zip(look.chosen.iter().skip(1))
            {
                let calls = self.taken(things, &self.plan.throwing(|middle, reach| return sun.is_touched(middle, reach), is_there));
                self.draw_shadow(encoder, look, (layer, ways), (things, &calls));
            }
        }
        self.draw_picture(encoder, look, &taken, camera.open_to.is_some());
    }

    /// Hand the numbers of the chosen things over, and say what has to be drawn for them.
    fn taken(&self, numbers: &wgpu::Buffer, chosen: &Chosen) -> Vec<Call>
    {
        self.queue.write_buffer(numbers, 0, &chosen.things.iter().flat_map(|thing| return thing.to_le_bytes()).collect::<Vec<u8>>());
        return self.calls(chosen);
    }

    fn draw_shadow(&self, encoder: &mut wgpu::CommandEncoder, look: &Look, (layer, ways): (&wgpu::TextureView, &[wgpu::RenderPipeline; 2]), (things, calls): (&wgpu::Buffer, &[Call]))
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(kept_depth(layer, 1.0)),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_bind_group(0, &look.view_group, &[]);
        self.draw_calls(&mut pass, things, calls, |cover| {
            return match cover
            {
                Cover::Solid => Some(&ways[0]),
                Cover::Holed => Some(&ways[1]),
                Cover::Thin => None,
            };
        });
    }

    /// How far from the place that is looked at something is still worth reading itself.
    pub(super) fn worth_reading(&self, seen: &Seen, points: f32) -> f32
    {
        if !self.plan.is_in_blocks
        {
            return f32::MAX;
        }
        // On the ground, as far as the simple versions leave something to be missed.
        let within = missed_within(seen, points);
        return (within * within - seen.eye[2] * seen.eye[2]).max(0.0).sqrt();
    }

    fn draw_picture(&self, encoder: &mut wgpu::CommandEncoder, look: &Look, calls: &[Call], is_open: bool)
    {
        let Some(canvas) = &look.canvas else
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
        pass.set_bind_group(0, &look.view_group, &[]);
        pass.set_pipeline(&self.pipelines.sky);
        pass.draw(0..3, 0..1);
        pass.set_bind_group(2, &look.light, &[]);
        self.draw_calls(&mut pass, &look.chosen[0], calls, |cover| {
            return Some(match cover
            {
                Cover::Solid if is_open => &self.pipelines.opened,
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
            pass.set_bind_group(0, &look.view_group, &[]);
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

    /// Put the finished picture of a look into a pass, over all of its part of the screen.
    pub(super) fn show(&self, pass: &mut wgpu::RenderPass<'_>, look: &Look)
    {
        if let Some(canvas) = &look.canvas
        {
            pass.set_pipeline(&self.pipelines.show);
            pass.set_bind_group(0, &canvas.show, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
