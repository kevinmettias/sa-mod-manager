//! The map tiles that are on the graphics card. Only the tiles in sight are
//! uploaded, a few in each frame so that the map keeps moving, and those that
//! left the canvas are dropped again. Tiles larger than the picture are painted
//! beside the window; the map shows the coarser ones until they are there.

use eframe::egui::{self, Rect, pos2};
use super::BTreeMap;
use super::map_look::MapLook;
use super::map_picture::{MapPicture, TILE_SIDE};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// How many tiles stay uploaded; a canvas of 4K size needs about forty.
const MOST_TILES: usize = 160;

/// How many tiles one frame colours and uploads. Until its turn comes, a tile is
/// drawn from a coarser one.
const TILES_A_FRAME: usize = 4;

/// How long the tiles are kept when the map is not drawn: looking up something on
/// another page and coming back should not paint them again.
const KEPT_UNUSED: Duration = Duration::from_secs(30);

/// How many tiles are painted at the same time, each on a thread of its own.
const PAINTED_AT_ONCE: usize = 6;

/// One tile: the picture level, its column and its row.
pub(crate) type TileKey = (usize, usize, usize);

struct UploadedTile
{
    texture: egui::TextureHandle,
    /// The tile's own width and height, without the border.
    size: [usize; 2],
    last_drawn: u64,
}

/// A tile ready for the graphics card: its own size, and its pixels with the
/// border. None for a place that is not on the picture.
type PaintedTile = Option<([usize; 2], egui::ColorImage)>;

/// The tiles that are being painted for one picture in one look. Those of an
/// earlier one find nobody who listens.
struct Easel
{
    begun: BTreeSet<TileKey>,
    painter: Sender<(TileKey, PaintedTile)>,
    painted: Receiver<(TileKey, PaintedTile)>,
}

impl Default for Easel
{
    fn default() -> Self
    {
        let (painter, painted) = channel();
        return Self { begun: BTreeSet::new(), painter, painted };
    }
}

impl Easel
{
    /// Begin a tile, unless it is begun already or enough others are.
    fn begin(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, look: MapLook, key: TileKey)
    {
        if self.begun.len() >= PAINTED_AT_ONCE || !self.begun.insert(key)
        {
            return;
        }
        let (painter, picture, context) = (self.painter.clone(), Arc::clone(picture), context.clone());
        std::thread::spawn(move || {
            // Nobody listens any more when another picture is shown by now.
            if painter.send((key, look_of_tile(&picture, look, key))).is_ok()
            {
                context.request_repaint();
            }
        });
    }
}

/// One tile of a picture in the colours the map is shown in.
fn look_of_tile(picture: &MapPicture, look: MapLook, (level, column, row): TileKey) -> PaintedTile
{
    let (size, mut image) = picture.tile(level, column, row)?;
    if look != MapLook::Original
    {
        for pixel in &mut image.pixels
        {
            *pixel = look.graded(*pixel);
        }
    }
    return Some((size, image));
}

#[derive(Default)]
pub(crate) struct MapTextures
{
    picture: Weak<MapPicture>,
    look: MapLook,
    tiles: BTreeMap<TileKey, UploadedTile>,
    easel: Easel,
    frame: u64,
    /// How many tiles this frame has uploaded.
    uploaded: usize,
    /// A tile in sight has to wait for the next frame.
    is_waiting: bool,
    /// When the map was drawn last.
    drawn_at: Option<Instant>,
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
            self.easel = Easel::default();
            self.picture = Arc::downgrade(picture);
            self.look = look;
        }
        self.frame = self.frame.wrapping_add(1);
        self.uploaded = 0;
        self.is_waiting = false;
        self.drawn_at = Some(Instant::now());
    }

    /// Give the memory of the tiles back when the map was not drawn for a while: the
    /// user is on another page. When they come back, it takes a few frames.
    pub(crate) fn let_go_unused(&mut self)
    {
        if self.drawn_at.is_some_and(|drawn| return drawn.elapsed() > KEPT_UNUSED)
        {
            *self = Self::default();
        }
    }

    /// Upload the tiles that have been painted by now.
    fn take_painted(&mut self, context: &egui::Context)
    {
        while let Ok((key, painted)) = self.easel.painted.try_recv()
        {
            self.easel.begun.remove(&key);
            if let Some((size, image)) = painted
            {
                self.upload(context, key, size, image);
            }
        }
    }

    /// The texture that shows one tile, and which part of it: the tile itself,
    /// or the same place on a coarser one while the tile waits for its turn.
    pub(crate) fn part(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, key: TileKey) -> Option<(egui::TextureId, Rect)>
    {
        self.take_painted(context);
        let (mut level, mut column, mut row) = key;
        let (mut left, mut top, mut share) = (0.0_f32, 0.0_f32, 1.0_f32);
        loop
        {
            let place = (level, column, row);
            // Only the tile that is wanted is painted, not those that stand in for it.
            let is_skipped = place != key && MapPicture::is_enlarged(level) && !self.tiles.contains_key(&place);
            if !is_skipped && let Some((texture, size)) = self.tile(context, picture, place)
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
    /// when the frame has uploaded enough, or when the tile is still painted.
    /// The coarsest level never waits.
    fn tile(
        &mut self,
        context: &egui::Context,
        picture: &Arc<MapPicture>,
        key: TileKey,
    ) -> Option<(egui::TextureId, [usize; 2])>
    {
        let frame = self.frame;
        if let Some(tile) = self.tiles.get_mut(&key)
        {
            tile.last_drawn = frame;
            return Some((tile.texture.id(), tile.size));
        }
        if MapPicture::is_enlarged(key.0)
        {
            self.is_waiting = true;
            self.easel.begin(context, picture, self.look, key);
            return None;
        }
        if self.uploaded >= TILES_A_FRAME && key.0 < picture.coarsest()
        {
            self.is_waiting = true;
            return None;
        }
        let (size, image) = look_of_tile(picture, self.look, key)?;
        self.uploaded = self.uploaded.saturating_add(1);
        return Some((self.upload(context, key, size, image), size));
    }

    fn upload(&mut self, context: &egui::Context, key: TileKey, size: [usize; 2], image: egui::ColorImage) -> egui::TextureId
    {
        let (level, column, row) = key;
        let texture = context.load_texture(format!("map-tile-{level}-{column}-{row}"), image, egui::TextureOptions::LINEAR);
        let id = texture.id();
        self.tiles.insert(key, UploadedTile { texture, size, last_drawn: self.frame });
        return id;
    }

    /// End the frame: with too many tiles uploaded, drop those not drawn in it nor in
    /// the one before, which may have gone on with a small picture after its end.
    /// Says whether another frame is needed for tiles that had to wait.
    pub(crate) fn finish(&mut self) -> bool
    {
        if self.tiles.len() > MOST_TILES
        {
            let frame = self.frame;
            self.tiles.retain(|_, tile| return frame.wrapping_sub(tile.last_drawn) <= 1);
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
    use super::super::map_picture::ENLARGED_LEVELS;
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
        let (id, size) = textures.tile(&context, &first, (ENLARGED_LEVELS, 1, 0)).expect("a tile");
        assert_eq!(size, [600 - 510, 40]);
        assert!(!textures.finish());
        textures.begin(&first, MapLook::Original);
        assert_eq!(textures.tile(&context, &first, (ENLARGED_LEVELS, 1, 0)).map(|(again, _)| return again), Some(id));
        assert!(textures.tile(&context, &first, (ENLARGED_LEVELS, 5, 0)).is_none());

        let second = picture();
        textures.begin(&second, MapLook::Original);
        assert!(textures.tiles.is_empty());
        textures.tile(&context, &second, (ENLARGED_LEVELS, 0, 0)).expect("a tile");
        textures.begin(&second, MapLook::CalmDark);
        assert!(textures.tiles.is_empty(), "every tile is coloured anew");
    }

    #[test]
    fn tiles_of_a_map_nobody_looks_at_are_let_go()
    {
        let context = egui::Context::default();
        let picture = picture();
        let mut textures = MapTextures::default();
        textures.begin(&picture, MapLook::Original);
        textures.tile(&context, &picture, (ENLARGED_LEVELS, 0, 0)).expect("a tile");
        textures.let_go_unused();
        assert_eq!(textures.tiles.len(), 1, "it was drawn just now");
        textures.drawn_at = Instant::now().checked_sub(KEPT_UNUSED.saturating_mul(2));
        textures.let_go_unused();
        assert!(textures.tiles.is_empty());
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
            let parts: Vec<Rect> = (0..8).filter_map(|column| return textures.part(&context, &picture, (ENLARGED_LEVELS, column, 1))).map(|(_, part)| return part).collect();
            return (parts, textures.finish());
        };
        let (parts, is_waiting) = draw(&mut textures);
        assert_eq!(parts.len(), 8, "nothing is left empty");
        assert!(is_waiting);
        // The last one: the eighth and second tile of the picture, on one of 256 by 64 that
        // shows a sixteenth of its size.
        let last = parts.last().expect("a part");
        let place = |pixel: f32, side: f32| return (1.0 + pixel / 16.0) / (side + 2.0);
        assert!((last.min.x - place(7.0 * 510.0, 256.0)).abs() < 0.001 && (last.max.x - place(8.0 * 510.0, 256.0)).abs() < 0.001);
        assert!((last.min.y - place(510.0, 64.0)).abs() < 0.001 && (last.max.y - place(2.0 * 510.0, 64.0)).abs() < 0.001);
        let (parts, is_waiting) = draw(&mut textures);
        assert!(!is_waiting);
        assert!(parts.iter().all(|part| return part.min.x < 0.01), "all eight are there");
    }

    #[test]
    fn a_tile_larger_than_the_picture_comes_when_it_is_painted()
    {
        let context = egui::Context::default();
        let picture = picture();
        let mut textures = MapTextures::default();
        textures.begin(&picture, MapLook::Original);
        let (coarse, _) = textures.part(&context, &picture, (0, 0, 0)).expect("a coarser tile stands in");
        assert_eq!(textures.tiles.keys().copied().collect::<Vec<_>>(), [(ENLARGED_LEVELS, 0, 0)], "nothing but the wanted one is painted");
        assert!(textures.finish());

        let given_up = std::time::Instant::now() + std::time::Duration::from_secs(180);
        while textures.is_waiting() && std::time::Instant::now() < given_up
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
            textures.begin(&picture, MapLook::Original);
            textures.part(&context, &picture, (0, 0, 0)).expect("a tile");
            textures.finish();
        }
        let (sharp, part) = textures.part(&context, &picture, (0, 0, 0)).expect("a tile");
        assert_ne!(sharp, coarse);
        assert!(part.max.x > 0.99, "the whole of it is shown");
        assert!(textures.easel.begun.is_empty());
    }
}
