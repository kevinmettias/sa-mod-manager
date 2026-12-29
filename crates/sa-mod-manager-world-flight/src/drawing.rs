//! Drawing the world on the graphics card, into a picture of its own that is then put where
//! it is shown. It is drawn anew only when the camera moved or something new came.

mod look;
mod pipelines;
mod stage;
mod still_picture;
mod stock;
mod sunlight;
#[cfg(test)]
mod test_card;

use std::sync::Arc;

pub use self::still_picture::{StillPicture, Strip};
pub(crate) use self::sunlight::corners_of;
use self::look::Look;
use self::stage::Stage;
use crate::camera::Camera;
use crate::ground_paint::GroundPaint;
use crate::loading::Loading;
use crate::scene::Scene;

/// So many bytes are handed over with each picture, so that the window goes on smoothly.
const BYTES_AT_ONCE: usize = 48 * 1024 * 1024;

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

pub struct Drawing
{
    stage: Stage,
    look: Look,
    /// What the picture shows now.
    drawn: Option<Camera>,
}

impl Drawing
{
    /// `shown_as` is the form of the picture that [`Self::show`] draws into.
    #[must_use]
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene, shown_as: wgpu::TextureFormat) -> Self
    {
        let stage = Stage::of(device, queue, scene, shown_as);
        let look = Look::at(&stage);
        return Self { stage, look, drawn: None };
    }

    /// Lay this over the ground from now on, or nothing.
    pub fn paint(&mut self, wanted: Option<&Arc<GroundPaint>>)
    {
        if self.look.paint(&self.stage, wanted)
        {
            self.drawn = None;
        }
    }

    /// Take what was read meanwhile. Returns whether more may wait already.
    pub fn take(&mut self, loading: &Loading) -> bool
    {
        let is_new = self.stage.take(loading, BYTES_AT_ONCE);
        if is_new
        {
            self.drawn = None;
        }
        return is_new;
    }

    /// Whether something of the world is left out because the graphics card has no room for it.
    #[must_use]
    pub fn is_full(&self) -> bool
    {
        return self.stage.is_full();
    }

    /// Draw the world as this camera sees it, unless the picture shows that already.
    /// `loading` learns what is worth reading for it.
    pub fn draw(&mut self, encoder: &mut wgpu::CommandEncoder, (camera, size): (&Camera, [u32; 2]), loading: &Loading)
    {
        let longest = self.stage.device.limits().max_texture_dimension_2d;
        let size = size.map(|side| return side.clamp(1, longest));
        if self.look.take_size(&self.stage, size)
        {
            self.drawn = None;
        }
        if self.drawn == Some(*camera)
        {
            return;
        }
        self.drawn = Some(*camera);
        // cast: allow a picture has some thousand points a side
        let [width, height] = size.map(|side| return side as f32);
        let seen = camera.seen(width / height);
        loading.look_at([camera.target[0], camera.target[1]], self.stage.worth_reading(&seen, height));
        self.stage.draw(encoder, &self.look, (camera, &seen), true);
    }

    /// Put the finished picture into a pass, over all of its part of the screen.
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>)
    {
        self.stage.show(pass, &self.look);
    }

    /// The same world in a picture of any size, drawn beside the one that is shown and without
    /// any paint on its ground.
    #[must_use]
    pub fn still_picture(&self, camera: Camera, size: [u32; 2]) -> StillPicture
    {
        return StillPicture::of(&self.stage, camera, size);
    }
}
