//! What the shader is told of one pass: the part of the screen drawn into, where the level
//! maps onto it, and how the map is coloured. Twenty numbers, each group of four in a row,
//! so the layout needs no padding.

use eframe::egui_wgpu::ScreenDescriptor;

use super::TileBatch;

/// The numbers of the uniform, as the shader reads them.
pub(crate) const DRAW_FLOATS: usize = 20;
pub(crate) const DRAW_BYTES: u64 = (DRAW_FLOATS * 4) as u64;

pub(super) fn uniform_bytes(batch: &TileBatch, screen: &ScreenDescriptor) -> [u8; DRAW_FLOATS * 4]
{
    let ppp = screen.pixels_per_point;
    // The viewport as egui sets it for the callback: the same rounding and closing to the screen.
    // cast: allow a window is some thousand pixels a side
    let screen_width = screen.size_in_pixels[0] as i32;
    // cast: allow as above
    let screen_height = screen.size_in_pixels[1] as i32;
    // cast: allow as above
    let left = ((ppp * batch.area.min.x).round() as i32).clamp(0, screen_width);
    // cast: allow as above
    let right = ((ppp * batch.area.max.x).round() as i32).clamp(left, screen_width);
    // cast: allow as above
    let top = ((ppp * batch.area.min.y).round() as i32).clamp(0, screen_height);
    // cast: allow as above
    let bottom = ((ppp * batch.area.max.y).round() as i32).clamp(top, screen_height);
    // cast: allow a viewport of zero is never drawn
    let viewport_width = right.saturating_sub(left).max(1) as f32;
    // cast: allow as above
    let viewport_height = bottom.saturating_sub(top).max(1) as f32;
    // cast: allow a level is some ten thousand pixels a side
    let level_width = batch.level_size[0].max(1) as f32;
    // cast: allow as above
    let level_height = batch.level_size[1].max(1) as f32;
    let scale_x = batch.placed.width() * ppp / level_width;
    let scale_y = batch.placed.height() * ppp / level_height;
    // cast: allow a viewport offset is some thousand pixels
    let offset_x = batch.placed.min.x * ppp - left as f32;
    // cast: allow as above
    let offset_y = batch.placed.min.y * ppp - top as f32;
    let grading = batch.look;
    let floats: [f32; DRAW_FLOATS] = [
        viewport_width, viewport_height, 0.0, 0.0,
        scale_x, scale_y, 0.0, 0.0,
        offset_x, offset_y, 0.0, 0.0,
        grading.tone[0], grading.tone[1], grading.tone[2], 0.0,
        grading.color, grading.contrast, batch.opacity, if grading.is_graded { 1.0 } else { 0.0 },
    ];
    let mut bytes = [0_u8; DRAW_FLOATS * 4];
    for (chunk, number) in bytes.chunks_exact_mut(4).zip(floats)
    {
        chunk.copy_from_slice(&number.to_le_bytes());
    }
    return bytes;
}
