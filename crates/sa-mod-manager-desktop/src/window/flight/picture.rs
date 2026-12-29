//! The part of the window that the graphics card fills with the world by itself.

use std::sync::Arc;

use eframe::egui::{self, Rect};
use eframe::egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;
use sa_mod_manager_world_flight::{Camera, Drawing, GroundPaint, can_draw};

use super::{Flown, locked};
use crate::graphics::ShownAs;

struct FlightPicture
{
    flown: Arc<Flown>,
    camera: Camera,
    paint: Option<Arc<GroundPaint>>,
    /// The sides of the part of the window in points.
    sides: egui::Vec2,
    context: egui::Context,
}

impl Flown
{
    /// What draws the world into this part of the window, with these colours on its ground.
    pub(crate) fn picture(self: &Arc<Self>, context: &egui::Context, area: Rect, camera: Camera, paint: Option<Arc<GroundPaint>>) -> egui::PaintCallback
    {
        return Callback::new_paint_callback(area, FlightPicture { flown: Arc::clone(self), camera, paint, sides: area.size(), context: context.clone() });
    }
}

impl CallbackTrait for FlightPicture
{
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer>
    {
        let Some(ShownAs(form)) = resources.get::<ShownAs>().copied().filter(|_| return can_draw(device)) else
        {
            self.flown.refusal.get_or_init(|| return "this graphics card cannot draw it");
            return Vec::new();
        };
        let mut drawing = locked(&self.flown.drawing);
        let drawing = drawing.get_or_insert_with(|| return Drawing::new(device, queue, &self.flown.scene, form));
        drawing.paint(device, queue, self.paint.as_ref());
        let loading = locked(&self.flown.loading);
        if drawing.take(device, queue, &loading)
        {
            // More may wait already.
            self.context.request_repaint();
        }
        // cast: allow a window has some thousand points a side
        let size = [self.sides.x, self.sides.y].map(|side| return (side * screen.pixels_per_point).round().max(1.0) as u32);
        drawing.draw(device, queue, encoder, (&self.camera, size), &loading);
        return Vec::new();
    }

    fn paint(&self, _: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, _: &CallbackResources)
    {
        if let Some(drawing) = locked(&self.flown.drawing).as_ref()
        {
            drawing.show(pass);
        }
    }
}
