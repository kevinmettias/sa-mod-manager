//! The world in a picture of any size, for a file. It is drawn in parts of a size that every
//! graphics card has room for, and handed over from top to bottom, so that a large picture
//! fills neither its memory nor that of the PC.

use std::sync::mpsc::channel;

use super::Drawing;
use super::kept_shadows::KeptShadows;
use super::look::Look;
use super::stage::Stage;
use crate::camera::Camera;
use sa_mod_manager_world_scene::Sky;

/// A part of the picture is so many points wide and high.
const PART: [u32; 2] = [2048, 1024];
const POINT_BYTES: u32 = 4;

pub struct StillPicture
{
    look: Look,
    camera: Camera,
    sky: Sky,
    size: [u32; 2],
    /// The first row that was not drawn yet.
    next: u32,
}

/// Some rows of it that the graphics card still draws.
pub struct Strip
{
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    drawn: wgpu::SubmissionIndex,
    /// The bytes of a row, without and with what fills it up to a round number.
    row: [u32; 2],
}

impl StillPicture
{
    pub(super) fn of(stage: &Stage, camera: Camera, size: [u32; 2], sky: Sky) -> Self
    {
        let mut look = Look::at(stage, KeptShadows::for_one_picture());
        look.take_size(stage, PART);
        return Self { look, camera, sky, size: size.map(|side| return side.max(1)), next: 0 };
    }

    /// How much of it was drawn, 0 to 1.
    #[must_use]
    pub fn share(&self) -> f32
    {
        // cast: allow a picture has some thousand points a side
        return self.next as f32 / self.size[1] as f32;
    }

    /// Draw the next rows. They are there once somebody reads them, and nobody has to hold the
    /// drawing until then. `None` when all were drawn.
    pub fn strip(&mut self, drawing: &Drawing) -> Option<Strip>
    {
        let ([width, height], top) = (self.size, self.next);
        let rows = height.saturating_sub(top).min(PART[1]);
        let texture = self.look.canvas.as_ref().filter(|_| return rows > 0)?.finished.clone();
        let stage = &drawing.stage;
        let used = width.saturating_mul(POINT_BYTES);
        let row = [used, used.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)];
        let buffer = stage.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("strip"),
            size: u64::from(row[1]).saturating_mul(u64::from(rows)),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        // cast: allow a picture has some thousand points a side
        let [wide, high] = self.size.map(|side| return side as f32);
        let whole = self.camera.seen(wide / high);
        let mut drawn = None;
        for left in (0..width).step_by(usize::try_from(PART[0]).unwrap_or(usize::MAX))
        {
            // All parts are equally large; the last ones go beyond the edges.
            // cast: allow a picture has some thousand points a side
            let corner = |x: u32, y: u32| return [x as f32 / wide, y as f32 / high];
            let seen = whole.part(corner(left, top), corner(left.saturating_add(PART[0]), top.saturating_add(PART[1])));
            let mut encoder = stage.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("part of a picture") });
            stage.draw(&mut encoder, &mut self.look, (&self.camera, &seen), true, &self.sky);
            let layout = wgpu::TexelCopyBufferLayout { offset: u64::from(left.saturating_mul(POINT_BYTES)), bytes_per_row: Some(row[1]), rows_per_image: None };
            let part = wgpu::Extent3d { width: width.saturating_sub(left).min(PART[0]), height: rows, depth_or_array_layers: 1 };
            encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, part);
            // The numbers of the next part take the place of these, so this one goes off first.
            drawn = Some(stage.queue.submit([encoder.finish()]));
        }
        self.next = top.saturating_add(rows);
        return Some(Strip { device: stage.device.clone(), buffer, drawn: drawn?, row });
    }
}

impl Strip
{
    /// Wait for the rows: red, green, blue and alpha of their points, one after the other.
    ///
    /// # Errors
    /// When the graphics card does not hand them over.
    pub fn read(self) -> Result<Vec<u8>, String>
    {
        let (tell, wait) = channel();
        self.buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            // error: allow nobody waits for it any more
            let _ = tell.send(result);
        });
        // What it returns only says whether there is more to wait for.
        let _ = self.device.poll(wgpu::Maintain::wait_for(self.drawn));
        let read = wait.recv().map_err(|err| return format!("the picture was not drawn: {err}"))?;
        read.map_err(|err| return format!("the picture could not be read back: {err}"))?;
        let [used, stored] = self.row.map(|bytes| return usize::try_from(bytes).unwrap_or(usize::MAX));
        let mut rows: Vec<u8> = self.buffer.slice(..).get_mapped_range().chunks(stored).flat_map(|row| return row.iter().take(used).copied()).collect();
        for alpha in rows.iter_mut().skip(3).step_by(4)
        {
            *alpha = u8::MAX;
        }
        return Ok(rows);
    }
}

#[cfg(test)]
mod tests;
