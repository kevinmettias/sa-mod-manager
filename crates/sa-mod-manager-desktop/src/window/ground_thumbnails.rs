//! The map and the world seen from above as one small picture each, for the switch between
//! the two.

use std::sync::{Arc, Weak};

use eframe::egui::{Context, TextureHandle, TextureId, TextureOptions};

use super::map_picture::MapPicture;

#[derive(Default)]
pub(crate) struct GroundThumbnails(Vec<(Weak<MapPicture>, TextureHandle)>);

impl GroundThumbnails
{
    /// The whole picture as a texture, made the first time it is asked for. What is not on
    /// the map any more is let go.
    pub(crate) fn texture(&mut self, context: &Context, picture: &Arc<MapPicture>) -> Option<TextureId>
    {
        self.0.retain(|(of, _)| return of.strong_count() > 0);
        if let Some((_, texture)) = self.0.iter().find(|(of, _)| return std::ptr::eq(of.as_ptr(), Arc::as_ptr(picture)))
        {
            return Some(texture.id());
        }
        let texture = context.load_texture("ground-thumbnail", picture.smallest()?, TextureOptions::LINEAR);
        let id = texture.id();
        self.0.push((Arc::downgrade(picture), texture));
        return Some(id);
    }
}
