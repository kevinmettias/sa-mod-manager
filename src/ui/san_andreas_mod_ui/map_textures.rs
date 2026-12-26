//! The map tiles that are on the graphics card. Only the tiles in sight are
//! uploaded, and those that left the canvas are dropped again.

use eframe::egui;
use super::BTreeMap;
use super::map_picture::MapPicture;
use std::sync::{Arc, Weak};

/// How many tiles stay uploaded; a canvas of 4K size needs about forty.
const MOST_TILES: usize = 160;

/// One tile: the picture level, its column and its row.
pub(in crate::ui) type TileKey = (usize, usize, usize);

struct UploadedTile
{
    texture: egui::TextureHandle,
    /// The tile's own width and height, without the border.
    size: [usize; 2],
    last_drawn: u64,
}

#[derive(Default)]
pub(in crate::ui) struct MapTextures
{
    picture: Weak<MapPicture>,
    tiles: BTreeMap<TileKey, UploadedTile>,
    frame: u64,
}

impl MapTextures
{
    /// Start a frame that draws `picture`; tiles of another one are dropped.
    pub(in crate::ui) fn begin(&mut self, picture: &Arc<MapPicture>)
    {
        if self.picture.as_ptr() != Arc::as_ptr(picture)
        {
            self.tiles.clear();
            self.picture = Arc::downgrade(picture);
        }
        self.frame = self.frame.wrapping_add(1);
    }

    /// The texture of one tile and the tile's size without its border.
    pub(in crate::ui) fn tile(
        &mut self,
        context: &egui::Context,
        picture: &MapPicture,
        key: TileKey,
    ) -> Option<(egui::TextureId, [usize; 2])>
    {
        let frame = self.frame;
        if let Some(tile) = self.tiles.get_mut(&key)
        {
            tile.last_drawn = frame;
            return Some((tile.texture.id(), tile.size));
        }
        let (level, column, row) = key;
        let (size, image) = picture.tile(level, column, row)?;
        let texture = context.load_texture(
            format!("map-tile-{level}-{column}-{row}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        self.tiles.insert(key, UploadedTile { texture, size, last_drawn: frame });
        return Some((id, size));
    }

    /// End the frame: with too many tiles uploaded, drop those not drawn in it.
    pub(in crate::ui) fn finish(&mut self)
    {
        if self.tiles.len() > MOST_TILES
        {
            let frame = self.frame;
            self.tiles.retain(|_, tile| return tile.last_drawn == frame);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::MapImage;

    fn picture() -> Arc<MapPicture>
    {
        let image = MapImage { width: 600, height: 40, rgba: vec![9; 600 * 40 * 4] };
        return Arc::new(MapPicture::build(&image).expect("a picture"));
    }

    #[test]
    fn a_tile_is_uploaded_once_and_dropped_with_its_picture()
    {
        let context = egui::Context::default();
        let first = picture();
        let mut textures = MapTextures::default();
        textures.begin(&first);
        let (id, size) = textures.tile(&context, &first, (0, 1, 0)).expect("a tile");
        assert_eq!(size, [600 - 512, 40]);
        textures.finish();
        textures.begin(&first);
        assert_eq!(textures.tile(&context, &first, (0, 1, 0)).map(|(again, _)| return again), Some(id));
        assert!(textures.tile(&context, &first, (0, 5, 0)).is_none());

        let second = picture();
        textures.begin(&second);
        assert!(textures.tiles.is_empty());
    }
}
