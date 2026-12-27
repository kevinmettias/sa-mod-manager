//! The map tiles that are on the graphics card. Only the tiles in sight are
//! uploaded, a few in each frame so that the map keeps moving, and those that
//! left the canvas are dropped again.

use eframe::egui::{self, Rect, pos2};
use super::BTreeMap;
use super::map_look::MapLook;
use super::map_picture::{MapPicture, TILE_SIDE};
use std::sync::{Arc, Weak};

/// How many tiles stay uploaded; a canvas of 4K size needs about forty.
const MOST_TILES: usize = 160;

/// How many tiles one frame colours and uploads. Until its turn comes, a tile is
/// drawn from a coarser one.
const TILES_A_FRAME: usize = 4;

/// One tile: the picture level, its column and its row.
pub(crate) type TileKey = (usize, usize, usize);

struct UploadedTile
{
    texture: egui::TextureHandle,
    /// The tile's own width and height, without the border.
    size: [usize; 2],
    last_drawn: u64,
}

#[derive(Default)]
pub(crate) struct MapTextures
{
    picture: Weak<MapPicture>,
    look: MapLook,
    tiles: BTreeMap<TileKey, UploadedTile>,
    frame: u64,
    /// How many tiles this frame has uploaded.
    uploaded: usize,
    /// A tile in sight has to wait for the next frame.
    is_waiting: bool,
}

impl MapTextures
{
    /// Start a frame that draws `picture` in this look; tiles of another picture
    /// or look are dropped.
    pub(crate) fn begin(&mut self, picture: &Arc<MapPicture>, look: MapLook)
    {
        if self.picture.as_ptr() != Arc::as_ptr(picture) || self.look != look
        {
            self.tiles.clear();
            self.picture = Arc::downgrade(picture);
            self.look = look;
        }
        self.frame = self.frame.wrapping_add(1);
        self.uploaded = 0;
        self.is_waiting = false;
    }

    /// The texture that shows one tile, and which part of it: the tile itself,
    /// or the same place on a coarser one while the tile waits for its turn.
    pub(crate) fn part(&mut self, context: &egui::Context, picture: &MapPicture, key: TileKey) -> Option<(egui::TextureId, Rect)>
    {
        let (mut level, mut column, mut row) = key;
        let (mut left, mut top, mut share) = (0.0_f32, 0.0_f32, 1.0_f32);
        loop
        {
            if let Some((texture, size)) = self.tile(context, picture, (level, column, row))
            {
                return Some((texture, without_border(size, [left, top, share])));
            }
            if level >= picture.coarsest()
            {
                return None;
            }
            let half = |from: f32, index: usize| return if index % 2 == 0 { from / 2.0 } else { from / 2.0 + 0.5 };
            (left, top, share) = (half(left, column), half(top, row), share / 2.0);
            (level, column, row) = (level.saturating_add(1), column / 2, row / 2);
        }
    }

    /// The texture of one tile and the tile's size without its border; none
    /// when the frame has uploaded enough. The coarsest level never waits.
    fn tile(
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
        if self.uploaded >= TILES_A_FRAME && level < picture.coarsest()
        {
            self.is_waiting = true;
            return None;
        }
        let (size, mut image) = picture.tile(level, column, row)?;
        if self.look != MapLook::Original
        {
            for pixel in &mut image.pixels
            {
                *pixel = self.look.graded(*pixel);
            }
        }
        self.uploaded = self.uploaded.saturating_add(1);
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
    /// Says whether another frame is needed for tiles that had to wait.
    pub(crate) fn finish(&mut self) -> bool
    {
        if self.tiles.len() > MOST_TILES
        {
            let frame = self.frame;
            self.tiles.retain(|_, tile| return tile.last_drawn == frame);
        }
        return self.is_waiting;
    }

    /// Whether the last frame drew a place from a coarser tile than it wanted.
    pub(crate) fn is_waiting(&self) -> bool
    {
        return self.is_waiting;
    }
}

/// The part of a texture that shows a square of its tile. `size` is the tile
/// without the border of one pixel; the square's left and top edge and its side
/// are shares of a full tile.
fn without_border(size: [usize; 2], [left, top, share]: [f32; 3]) -> Rect
{
    // cast: allow a tile side is far below what an f32 holds exactly
    let ([width, height], full) = (size.map(|side| return side as f32), TILE_SIDE as f32);
    let place = |at: f32, side: f32| return (1.0 + (at * full).min(side)) / (side + 2.0);
    return Rect::from_min_max(
        pos2(place(left, width), place(top, height)),
        pos2(place(left + share, width), place(top + share, height)),
    );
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
        textures.begin(&first, MapLook::Original);
        let (id, size) = textures.tile(&context, &first, (0, 1, 0)).expect("a tile");
        assert_eq!(size, [600 - 512, 40]);
        assert!(!textures.finish());
        textures.begin(&first, MapLook::Original);
        assert_eq!(textures.tile(&context, &first, (0, 1, 0)).map(|(again, _)| return again), Some(id));
        assert!(textures.tile(&context, &first, (0, 5, 0)).is_none());

        let second = picture();
        textures.begin(&second, MapLook::Original);
        assert!(textures.tiles.is_empty());
        textures.tile(&context, &second, (0, 0, 0)).expect("a tile");
        textures.begin(&second, MapLook::CalmDark);
        assert!(textures.tiles.is_empty(), "every tile is coloured anew");
    }

    #[test]
    fn a_tile_that_has_to_wait_is_drawn_from_a_coarser_one()
    {
        let context = egui::Context::default();
        let image = MapImage { width: 4096, height: 1024, rgba: vec![9; 4096 * 1024 * 4] };
        let picture = Arc::new(MapPicture::build(&image).expect("a picture"));
        let mut textures = MapTextures::default();
        let draw = |textures: &mut MapTextures| {
            textures.begin(&picture, MapLook::CalmDark);
            let parts: Vec<Rect> = (0..8).filter_map(|column| return textures.part(&context, &picture, (0, column, 1))).map(|(_, part)| return part).collect();
            return (parts, textures.finish());
        };
        let (parts, is_waiting) = draw(&mut textures);
        assert_eq!(parts.len(), 8, "nothing is left empty");
        assert!(is_waiting);
        // The last one: the right eighth and the lower half of the picture, on a tile of 512 by 128.
        let last = parts.last().expect("a part");
        assert!((last.min.x - (1.0 + 448.0) / 514.0).abs() < 0.001 && (last.max.x - 513.0 / 514.0).abs() < 0.001);
        assert!((last.min.y - (1.0 + 64.0) / 130.0).abs() < 0.001 && (last.max.y - 129.0 / 130.0).abs() < 0.001);
        let (parts, is_waiting) = draw(&mut textures);
        assert!(!is_waiting);
        assert!(parts.iter().all(|part| return part.min.x < 0.01), "all eight are there");
    }
}
