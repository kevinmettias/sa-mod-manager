//! Drawing the world on the graphics card, into a picture of its own that is then put where
//! it is shown. It is drawn anew only when the camera moved or something new came.

mod halls;
mod kept_shadows;
mod look;
mod orders;
mod pipelines;
mod stage;
mod still_picture;
mod stock;
mod sunlight;
#[cfg(test)]
mod test_card;

use std::sync::Arc;
use std::time::Duration;

pub use self::still_picture::{StillPicture, Strip};
pub(crate) use self::sunlight::corners_of;
use self::kept_shadows::KeptShadows;
use self::look::Look;
use self::stage::{LISTS, Stage};
use crate::camera::Camera;
use crate::ground_paint::GroundPaint;
use crate::levels::Sight;
use crate::loading::Loading;
use crate::scene::Scene;
use sa_mod_manager_world_scene::Sky;

/// So many bytes are handed over with each picture, so that the window goes on smoothly, and
/// for so long: while the world is shown somebody may move it, and before that nobody waits
/// for anything else.
const BYTES_AT_ONCE: usize = 48 * 1024 * 1024;
const WHILE_IT_IS_SHOWN: Duration = Duration::from_millis(3);
const BEFORE: Duration = Duration::from_millis(12);

/// What the graphics card has to be asked for, where it has it.
#[must_use]
pub fn wanted_features() -> wgpu::Features
{
    return NEEDED.union(LISTS);
}

/// Without this it cannot draw the world. Without the rest that takes longer.
const NEEDED: wgpu::Features = wgpu::Features::TEXTURE_COMPRESSION_BC;

/// Whether this one can draw the world.
#[must_use]
pub fn can_draw(device: &wgpu::Device) -> bool
{
    let limits = device.limits();
    return device.features().contains(NEEDED) && limits.max_storage_buffers_per_shader_stage > 0 && limits.max_texture_array_layers >= 256;
}

pub struct Drawing
{
    stage: Stage,
    look: Look,
    /// The light of the sky over the world.
    sky: Sky,
    /// What the picture shows now.
    drawn: Option<Camera>,
    /// Nothing new came for this picture.
    is_calm: bool,
}

impl Drawing
{
    /// `shown_as` is the form of the picture that [`Self::show`] draws into.
    #[must_use]
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene, shown_as: wgpu::TextureFormat) -> Self
    {
        let stage = Stage::of(device, queue, scene, shown_as);
        let look = Look::at(&stage, KeptShadows::for_moving());
        return Self { stage, look, sky: Sky::day(), drawn: None, is_calm: false };
    }

    /// Give the world another light of the sky, such as another time of day. The picture and its
    /// shadows are drawn again with it.
    pub fn set_sky(&mut self, sky: Sky)
    {
        if self.sky != sky
        {
            self.sky = sky;
            self.drawn = None;
        }
    }

    /// The light the world has now.
    #[must_use]
    pub fn sky(&self) -> Sky
    {
        return self.sky;
    }

    /// Lay this over the ground from now on, or nothing.
    pub fn paint(&mut self, wanted: Option<&Arc<GroundPaint>>)
    {
        if self.look.paint(&self.stage, wanted)
        {
            self.drawn = None;
        }
    }

    /// Take what was read meanwhile. Returns whether another picture has to follow soon: more
    /// may wait already, or something new throws no shadow yet.
    pub fn take(&mut self, loading: &Loading) -> bool
    {
        let long = if self.drawn.is_some() { WHILE_IT_IS_SHOWN } else { BEFORE };
        let is_new = self.stage.take(loading, (BYTES_AT_ONCE, long));
        self.is_calm = !is_new;
        if is_new
        {
            self.drawn = None;
            self.look.suns.outdate();
        }
        return is_new || self.look.suns.is_outdated();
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
        if self.drawn == Some(*camera) && !self.look.suns.is_outdated()
        {
            return;
        }
        self.drawn = Some(*camera);
        // cast: allow a picture has some thousand points a side
        let [width, height] = size.map(|side| return side as f32);
        let seen = camera.seen(width / height);
        loading.look_at([camera.target[0], camera.target[1]], self.stage.worth_reading(&seen, height), Sight::of(&seen, height));
        self.stage.draw(encoder, &mut self.look, (camera, &seen), self.is_calm, &self.sky);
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
        return StillPicture::of(&self.stage, camera, size, self.sky);
    }
}
