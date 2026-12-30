//! What one look at the world needs on the graphics card beside the world itself: its numbers,
//! its shadows, the paint on its ground and the picture it is drawn into. The window has one,
//! and a picture for a file has another, so that neither waits for the other.

use std::sync::Arc;

use super::kept_shadows::KeptShadows;
use super::pipelines::{DEPTH, PICTURE, SAMPLES, SHADOW_DEPTH};
use super::stage::{Stage, buffer, group};
use super::sunlight::POINTS;
use crate::ground_paint::GroundPaint;

/// How many numbers the shader gets about the view.
const VIEW_NUMBERS: usize = 16 * 3 + 4 * 11;

/// The picture and what it is drawn with, for one size.
pub(super) struct Canvas
{
    pub(super) size: [u32; 2],
    pub(super) samples: wgpu::TextureView,
    pub(super) finished: wgpu::Texture,
    pub(super) picture: wgpu::TextureView,
    pub(super) depth: wgpu::TextureView,
    /// The light on water, with what lies under it in this picture.
    pub(super) on_water: wgpu::BindGroup,
    pub(super) show: wgpu::BindGroup,
}

/// What is drawn into one picture.
pub(super) struct List
{
    /// The numbers of the things.
    pub(super) things: wgpu::Buffer,
    /// What the graphics card reads out of a list by itself, when it can.
    pub(super) orders: Option<wgpu::Buffer>,
}

pub(super) struct Look
{
    pub(super) view: wgpu::Buffer,
    pub(super) view_group: wgpu::BindGroup,
    /// What is drawn, for the picture and for both shadows.
    pub(super) lists: [List; 3],
    pub(super) shadows: [wgpu::TextureView; 2],
    /// What these show now.
    pub(super) suns: KeptShadows,
    shadow_array: wgpu::TextureView,
    pub(super) light: wgpu::BindGroup,
    /// What is painted on the ground, and what it was made from.
    paint: wgpu::TextureView,
    pub(super) painted: Option<Arc<GroundPaint>>,
    pub(super) canvas: Option<Canvas>,
}

/// A picture with so many points a side.
fn paint_of(stage: &Stage, side: u32, points: &[[u8; 4]]) -> wgpu::TextureView
{
    let size = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
    let texture = stage.device.create_texture(&wgpu::TextureDescriptor {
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
    stage.queue.write_texture(texture.as_image_copy(), points.as_flattened(), layout, size);
    return texture.create_view(&wgpu::TextureViewDescriptor::default());
}

/// What all surfaces need to be lit: the shadows, and the paint on the ground.
fn in_light<'a>(stage: &'a Stage, shadows: &'a wgpu::TextureView, paint: &'a wgpu::TextureView) -> [wgpu::BindingResource<'a>; 4]
{
    return [
        wgpu::BindingResource::TextureView(shadows),
        wgpu::BindingResource::Sampler(&stage.shadow_sampler),
        wgpu::BindingResource::TextureView(paint),
        wgpu::BindingResource::Sampler(&stage.picture_sampler),
    ];
}

impl Look
{
    pub(super) fn at(stage: &Stage, suns: KeptShadows) -> Self
    {
        let view = buffer(stage.card(), "view", wgpu::BufferUsages::UNIFORM, &[0; VIEW_NUMBERS * 4]);
        let view_group = group(&stage.device, "view", &stage.pipelines.view_layout, &[view.as_entire_binding(), stage.places.as_entire_binding()]);
        let room = vec![0; stage.plan.things.len().saturating_mul(4)];
        let shadow = stage.device.create_texture(&wgpu::TextureDescriptor {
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
        let shadow_array = shadow.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..wgpu::TextureViewDescriptor::default() });
        let paint = paint_of(stage, 1, &[[0; 4]]);
        let light = group(&stage.device, "light", &stage.pipelines.light_layout, &in_light(stage, &shadow_array, &paint));
        return Self {
            view,
            view_group,
            lists: ["seen", "in close shadow", "in wide shadow"].map(|name| return List { things: buffer(stage.card(), name, wgpu::BufferUsages::VERTEX, &room), orders: None }),
            shadows: [layer(0), layer(1)],
            suns,
            shadow_array,
            light,
            paint,
            painted: None,
            canvas: None,
        };
    }

    /// Lay this over the ground, or nothing. Returns whether that is something else than before.
    pub(super) fn paint(&mut self, stage: &Stage, wanted: Option<&Arc<GroundPaint>>) -> bool
    {
        let is_same = match (&self.painted, wanted)
        {
            (Some(own), Some(wanted)) => Arc::ptr_eq(own, wanted),
            (own, wanted) => own.is_none() && wanted.is_none(),
        };
        if is_same
        {
            return false;
        }
        self.paint = wanted.map_or_else(|| return paint_of(stage, 1, &[[0; 4]]), |wanted| return paint_of(stage, GroundPaint::side(), &wanted.points));
        self.painted = wanted.cloned();
        self.light = group(&stage.device, "light", &stage.pipelines.light_layout, &in_light(stage, &self.shadow_array, &self.paint));
        // The light on the water is a part of it.
        self.canvas = None;
        return true;
    }

    /// Have a picture of this size. Returns whether it is a new one.
    pub(super) fn take_size(&mut self, stage: &Stage, size: [u32; 2]) -> bool
    {
        let is_new = self.canvas.as_ref().is_none_or(|canvas| return canvas.size != size);
        if is_new
        {
            self.canvas = Some(self.canvas_of(stage, size));
        }
        return is_new;
    }

    fn canvas_of(&self, stage: &Stage, size: [u32; 2]) -> Canvas
    {
        let picture = |name: &str, format: wgpu::TextureFormat, sample_count: u32, usage: wgpu::TextureUsages| {
            return stage.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(name),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
        };
        let view = |texture: &wgpu::Texture| return texture.create_view(&wgpu::TextureViewDescriptor::default());
        let samples = view(&picture("samples", PICTURE, SAMPLES, wgpu::TextureUsages::empty()));
        let depth = view(&picture("depth", DEPTH, SAMPLES, wgpu::TextureUsages::TEXTURE_BINDING));
        let finished = picture("finished", PICTURE, 1, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
        let shown = view(&finished);
        let mut resources = in_light(stage, &self.shadow_array, &self.paint).to_vec();
        resources.push(wgpu::BindingResource::TextureView(&depth));
        let on_water = group(&stage.device, "light on water", &stage.pipelines.water_layout, &resources);
        let show = group(&stage.device, "show", &stage.pipelines.show_layout, &[wgpu::BindingResource::TextureView(&shown), wgpu::BindingResource::Sampler(&stage.picture_sampler)]);
        return Canvas { size, samples, finished, picture: shown, depth, on_water, show };
    }
}
