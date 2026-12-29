//! The 3D view as somebody sees it, for a picture of it that is larger than the window. As with
//! the map, only the world gets into it, without marks and colours.

use std::sync::Arc;

use eframe::egui::Vec2;
use sa_mod_manager_world_flight::{Camera, StillPicture};

use super::{Flown, locked};

/// Where the camera stood when the world was shown the last time.
#[derive(Clone)]
pub(crate) struct StillView
{
    pub(super) flown: Arc<Flown>,
    pub(super) camera: Camera,
    /// The sides of the part of the window that it filled.
    pub(super) sides: Vec2,
}

/// Its rows from top to bottom, as the graphics card draws them.
pub(crate) struct StillRows
{
    flown: Arc<Flown>,
    picture: StillPicture,
}

impl StillView
{
    /// Width and height of a picture of it whose longer side has so many points.
    pub(crate) fn size_with(&self, longest: usize) -> [usize; 2]
    {
        let share = |side: f32| return f64::from(side / self.sides.max_elem().max(1.0));
        // cast: allow a side of a picture has some thousand points
        return [self.sides.x, self.sides.y].map(|side| return (longest as f64 * share(side)).round().max(1.0) as usize);
    }

    /// The same view in a picture of this size. `None` as long as nothing was drawn.
    pub(crate) fn rows(&self, size: [u32; 2]) -> Option<StillRows>
    {
        let picture = locked(&self.flown.drawing).as_ref()?.still_picture(Camera { open_to: None, ..self.camera }, size);
        return Some(StillRows { flown: Arc::clone(&self.flown), picture });
    }
}

impl StillRows
{
    /// How much was drawn, 0 to 1.
    pub(crate) fn share(&self) -> f32
    {
        return self.picture.share();
    }
}

impl Iterator for StillRows
{
    type Item = Result<Vec<u8>, String>;

    fn next(&mut self) -> Option<Self::Item>
    {
        // The window draws the world as well, so it gets it back before the rows are waited for.
        let strip = {
            let drawing = locked(&self.flown.drawing);
            self.picture.strip(drawing.as_ref()?)?
        };
        return Some(strip.read());
    }
}
