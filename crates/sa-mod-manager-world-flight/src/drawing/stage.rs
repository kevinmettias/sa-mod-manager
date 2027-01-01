//! The world as it lies on the graphics card, and how a look at it is drawn. All looks share
//! it: it does not know who looks.

use std::sync::Arc;
use std::time::Duration;

use sa_mod_manager_world_scene::Placed;

use super::look::{List, Look};
use super::orders::{Drawn, KindOfPart, ORDER_BYTES, Orders};
use super::pipelines::Pipelines;
use super::stock::{Card, Stock};
use super::kept_shadows::Wanted;
use super::sunlight::{SunView, corners_of};
use sa_mod_manager_world_scene::Sky;
use crate::camera::{Camera, Seen};
use crate::choice::{Chosen, ChosenBody, missed_within};
use crate::ground_paint::GroundPaint;
use crate::loading::Loading;
use crate::mesh::Cover;
use crate::packed::Version;
use crate::plan::Plan;
use crate::scene::Scene;
use crate::water::Water;

/// What a graphics card needs to read what it has to draw out of a list.
pub(super) const LISTS: wgpu::Features = wgpu::Features::MULTI_DRAW_INDIRECT.union(wgpu::Features::INDIRECT_FIRST_INSTANCE);

/// How far one sees in clear air when standing on the ground, and more from higher up.
const CLEAR_AIR: (f32, f32) = (5200.0, 5.0);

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
    /// The graphics card can read what it has to draw out of a list.
    pub(super) takes_lists: bool,
}

/// All that is drawn into one picture.
struct Calls
{
    orders: Orders,
    /// The same as a list on the graphics card, when that can read one. It takes thousands of
    /// them as one call then.
    list: Option<wgpu::Buffer>,
}

fn bytes_of(numbers: impl IntoIterator<Item = f32>) -> Vec<u8>
{
    return numbers.into_iter().flat_map(|number| return number.to_le_bytes()).collect();
}

/// The rows of the matrix that brings a model to its place.
fn rows_of(placed: &Placed) -> [f32; 12]
{
    let [along, upward] = placed.scale;
    let ([a, b, c], [d, e, f], [g, h, i]) = (placed.turned([along, 0.0, 0.0]), placed.turned([0.0, along, 0.0]), placed.turned([0.0, 0.0, upward]));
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
fn view_bytes((camera, seen): (&Camera, &Seen), suns: &[SunView; 2], paint: Option<&GroundPaint>, sky: &Sky) -> Vec<u8>
{
    let with = |[x, y, z]: [f32; 3], last: f32| return [x, y, z, last];
    let [close, wide] = suns;
    let clear = CLEAR_AIR.0 * sky.air_reach + seen.eye[2].max(0.0) * CLEAR_AIR.1;
    let vectors = [
        with(seen.eye, 1.0),
        with(seen.right, seen.reach[0]),
        with(seen.up, seen.reach[1]),
        with(seen.to_middle(), seen.nearest),
        with(sky.toward_sun, 0.0),
        with(sky.air, clear),
        [close.point(), wide.point(), 0.0, 0.0],
        // Without paint the place is far beyond the world.
        paint.map_or([1e9, 1e9, 1.0, 1.0], |paint| return [paint.corner[0], paint.corner[1], paint.sides[0], paint.sides[1]]),
        camera.open_to.map_or([0.0; 4], |(place, around)| return with(place, around)),
        with(sky.sunlight, 0.0),
        with(sky.skylight, 0.0),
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
            takes_lists: device.features().contains(LISTS),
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

    /// Take what was read, up to about so many bytes and for about so long. Returns whether
    /// anything came.
    pub(super) fn take(&mut self, loading: &Loading, most: (usize, Duration)) -> bool
    {
        return self.stock.take(Card { device: &self.device, queue: &self.queue }, loading, most);
    }

    /// Draw what a camera sees into the picture of a look. `is_calm` says that nothing new came
    /// into the world lately.
    pub(super) fn draw(&self, encoder: &mut wgpu::CommandEncoder, look: &mut Look, (camera, seen): (&Camera, &Seen), is_calm: bool, sky: &Sky)
    {
        let suns = look.suns.of(camera, sky.toward_sun, is_calm);
        let Some(canvas) = &look.canvas else
        {
            return;
        };
        // cast: allow a picture has some thousand points a side
        let height = canvas.size[1] as f32;
        self.queue.write_buffer(&look.view, 0, &view_bytes((camera, seen), &suns.map(|sun| return sun.view), look.painted.as_deref(), sky));
        let is_there = |body: u32| return self.stock.body(body).is_some();
        let [of_picture, of_close, of_wide] = &mut look.lists;
        let taken = self.taken(of_picture, &self.plan.seen(seen, height, is_there), |version| return &version.parts);
        for (((Wanted { view, is_new }, layer), ways), list) in suns.iter().zip(&look.shadows).zip(&self.pipelines.shadows).zip([of_close, of_wide])
        {
            if *is_new
            {
                let calls = self.taken(list, &self.plan.throwing((seen, height), |middle, reach| return view.size_of(middle, reach), is_there), |version| return &version.in_shadow);
                self.draw_shadow(encoder, &look.view_group, (layer, ways), (&list.things, &calls));
            }
        }
        self.draw_picture(encoder, look, &taken, camera.open_to.is_some());
    }

    /// Hand the numbers of the chosen things over, and say what has to be drawn for them.
    fn taken(&self, list: &mut List, chosen: &Chosen, parts: impl Fn(&Version<KindOfPart>) -> &[KindOfPart]) -> Calls
    {
        self.queue.write_buffer(&list.things, 0, &chosen.things.iter().flat_map(|thing| return thing.to_le_bytes()).collect::<Vec<u8>>());
        let drawn: Vec<Drawn<'_>> = chosen
            .bodies
            .iter()
            .filter_map(|ChosenBody { body, level, first, count }| {
                let stored = self.stock.body(*body)?;
                return Some(Drawn { corner: stored.corner, parts: parts(stored.versions.get(*level)?), things: *first..first.saturating_add(*count) });
            })
            .collect();
        let orders = Orders::of(&self.stock.kinds, &drawn);
        let on_card = self.takes_lists.then(|| {
            let bytes = orders.bytes();
            let room = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            if list.orders.as_ref().is_none_or(|orders| return orders.size() < room)
            {
                // With room for more, or it would be a new one for every step.
                let size = room.saturating_mul(3).checked_div(2).unwrap_or(room).next_multiple_of(4).max(64);
                list.orders = Some(self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("orders"), size, usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
            }
            let on_card = list.orders.clone()?;
            self.queue.write_buffer(&on_card, 0, &bytes);
            return Some(on_card);
        });
        return Calls { orders, list: on_card.flatten() };
    }

    fn draw_shadow(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::BindGroup, (layer, ways): (&wgpu::TextureView, &[wgpu::RenderPipeline; 2]), (things, calls): (&wgpu::Buffer, &Calls))
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(kept_depth(layer, 1.0)),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_bind_group(0, view, &[]);
        self.draw_calls(&mut pass, things, calls, |cover| {
            return match cover
            {
                Cover::Solid => Some(&ways[0]),
                Cover::Holed => Some(&ways[1]),
                Cover::Thin | Cover::Layer(_) => None,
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

    fn draw_picture(&self, encoder: &mut wgpu::CommandEncoder, look: &Look, calls: &Calls, is_open: bool)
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
        self.draw_calls(&mut pass, &look.lists[0].things, calls, |cover| {
            return Some(match cover
            {
                Cover::Solid if is_open => &self.pipelines.opened,
                Cover::Solid => &self.pipelines.solid,
                Cover::Holed => &self.pipelines.holed,
                Cover::Layer(_) => &self.pipelines.layer,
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
        if let Some(any) = calls.orders.kinds.iter().find_map(|(kind, _)| return self.stock.skins(kind.page))
        {
            pass.set_pipeline(&self.pipelines.water);
            pass.set_bind_group(0, &look.view_group, &[]);
            pass.set_bind_group(1, any, &[]);
            pass.set_bind_group(2, &canvas.on_water, &[]);
            pass.set_vertex_buffer(0, self.water.0.slice(..));
            pass.draw(0..self.water.1, 0..1);
        }
    }

    fn draw_calls<'p>(&self, pass: &mut wgpu::RenderPass<'_>, things: &wgpu::Buffer, calls: &Calls, way: impl Fn(Cover) -> Option<&'p wgpu::RenderPipeline>)
    {
        let (mut cover, mut page, mut hall) = (None, None, None);
        pass.set_vertex_buffer(1, things.slice(..));
        for (kind, those) in &calls.orders.kinds
        {
            if cover != Some(kind.cover)
            {
                let Some(way) = way(kind.cover) else
                {
                    continue;
                };
                pass.set_pipeline(way);
                cover = Some(kind.cover);
            }
            if page != Some(kind.page)
            {
                let Some(skins) = self.stock.skins(kind.page) else
                {
                    continue;
                };
                pass.set_bind_group(1, skins, &[]);
                page = Some(kind.page);
            }
            if hall != Some(kind.hall)
            {
                let Some(stored) = self.stock.hall(kind.hall) else
                {
                    continue;
                };
                pass.set_vertex_buffer(0, stored.slice(..));
                pass.set_index_buffer(stored.slice(..), wgpu::IndexFormat::Uint32);
                hall = Some(kind.hall);
            }
            if let Some(list) = &calls.list
            {
                let first = u64::try_from(those.start.saturating_mul(ORDER_BYTES)).unwrap_or(u64::MAX);
                pass.multi_draw_indexed_indirect(list, first, u32::try_from(those.len()).unwrap_or(u32::MAX));
                continue;
            }
            for [count, copies, number, corner, thing] in calls.orders.orders.get(those.clone()).unwrap_or_default()
            {
                pass.draw_indexed(*number..number.saturating_add(*count), corner.cast_signed(), *thing..thing.saturating_add(*copies));
            }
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
