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

/// How long another picture of the same map, or another look, takes to come through the
/// one before.
const FADE: Duration = Duration::from_millis(400);

/// How many tiles are painted at the same time, each on a thread of its own. As many
/// again may be read that are there already.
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
        let is_ready = |level: usize| return picture.ready_level().is_some_and(|ready| return level >= ready);
        let alike = self.begun.iter().filter(|(level, ..)| return is_ready(*level) == is_ready(key.0)).count();
        if alike >= PAINTED_AT_ONCE || !self.begun.insert(key)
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
    /// How large that is.
    size: [usize; 2],
    look: MapLook,
    tiles: BTreeMap<TileKey, UploadedTile>,
    before: Option<Before>,
    easel: Easel,
    frame: u64,
    /// How many tiles this frame has uploaded.
    uploaded: usize,
    /// A tile in sight has to wait for the next frame.
    is_waiting: bool,
    /// What stands in for one is coarser than it has to be: the picture before still looks
    /// better there.
    is_rough: bool,
    /// When the map was drawn last.
    drawn_at: Option<Instant>,
}

/// What was on the screen before the picture or the look changed.
struct Before
{
    tiles: BTreeMap<TileKey, UploadedTile>,
    /// Since when the new tiles have been coming through: from when each place has its own, or
    /// the finest one that is quickly there.
    since: Option<Instant>,
}

/// Which part of a texture shows a tile.
pub(crate) type TexturePart = (egui::TextureId, Rect);

impl MapTextures
{
    /// Start a frame that draws `picture` in this look. Tiles of another picture of the
    /// same size, or of another look, are shown until the new ones have come through.
    pub(crate) fn begin(&mut self, picture: &Arc<MapPicture>, look: MapLook)
    {
        if self.picture.as_ptr() != Arc::as_ptr(picture) || self.look != look
        {
            let tiles = std::mem::take(&mut self.tiles);
            self.before = (self.size == picture.size() && !tiles.is_empty()).then_some(Before { tiles, since: None });
            self.easel = Easel::default();
            self.picture = Arc::downgrade(picture);
            self.size = picture.size();
            self.look = look;
        }
        else if let Some(before) = &mut self.before && !self.is_rough
        {
            let since = *before.since.get_or_insert_with(Instant::now);
            if since.elapsed() >= FADE
            {
                self.before = None;
            }
        }
        self.frame = self.frame.wrapping_add(1);
        self.uploaded = 0;
        self.is_waiting = false;
        self.is_rough = false;
        self.drawn_at = Some(Instant::now());
    }

    /// Show the new picture at once, for somebody who wants nothing to move.
    pub(crate) fn skip_fade(&mut self)
    {
        self.before = None;
    }

    /// Give the memory of the tiles back when the map was not drawn for a while: the
    /// user is on another page. When they come back, it takes a few frames.
    pub(crate) fn let_go_unused(&mut self)
    {
        if self.drawn_at.is_some_and(|drawn| return drawn.elapsed() > KEPT_UNUSED)
        {
            if let Some(picture) = self.picture.upgrade()
            {
                picture.rest();
            }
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
    pub(crate) fn part(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, key: TileKey) -> Option<TexturePart>
    {
        self.take_painted(context);
        // What is there already comes long before what has to be painted.
        let ready = picture.ready_level().unwrap_or(0).max(key.0);
        for (place, square) in stand_ins(key, picture.coarsest())
        {
            let is_quick = self.tiles.contains_key(&place) || !picture.is_made_beside(place.0);
            if is_worth_asking(place.0, [key.0, ready], is_quick) && let Some((texture, size)) = self.tile(context, picture, place)
            {
                self.is_rough |= place.0 > ready;
                return Some((texture, without_border(size, square)));
            }
        }
        self.is_rough = true;
        return None;
    }

    /// What showed a tile before the picture changed, while the new one comes through,
    /// and how much of the new one is there by now.
    pub(crate) fn part_before(&self, coarsest: usize, key: TileKey) -> Option<(TexturePart, f32)>
    {
        let before = self.before.as_ref()?;
        let part = stand_ins(key, coarsest).find_map(|(place, square)| {
            let tile = before.tiles.get(&place)?;
            return Some((tile.texture.id(), without_border(tile.size, square)));
        })?;
        let along = before.since.map_or(0.0, |since| return since.elapsed().as_secs_f32() / FADE.as_secs_f32()).min(1.0);
        return Some((part, along * along * (3.0 - 2.0 * along)));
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
        if picture.is_made_beside(key.0)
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
        return self.is_waiting();
    }

    /// Whether the last frame did not show the map as it is to look: a place came from a
    /// coarser tile, or from the picture before.
    pub(crate) fn is_waiting(&self) -> bool
    {
        return self.is_waiting || self.before.is_some();
    }
}

/// Whether to ask for a tile of this level where `wanted` is to be shown and `ready` is the
/// finest level that only has to be read. Of what takes long, nothing else is made: it would
/// only stand in for the wanted one.
fn is_worth_asking(level: usize, [wanted, ready]: [usize; 2], is_quick: bool) -> bool
{
    return is_quick || level == wanted || level == ready;
}

/// The tiles that show the place of a tile, from itself to the coarsest, each with the
/// square it shows it in: the left and the top edge and the side.
fn stand_ins(key: TileKey, coarsest: usize) -> impl Iterator<Item = (TileKey, [f32; 3])>
{
    return std::iter::successors(Some((key, [0.0, 0.0, 1.0])), move |((level, column, row), [left, top, share])| {
        let half = |from: f32, index: usize| return if index.is_multiple_of(2) { from / 2.0 } else { from / 2.0 + 0.5 };
        let coarser = (level.saturating_add(1), column / 2, row / 2);
        return (*level < coarsest).then(|| return (coarser, [half(*left, *column), half(*top, *row), share / 2.0]));
    });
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
        let (new, _) = textures.tile(&context, &second, (ENLARGED_LEVELS, 0, 0)).expect("a tile");
        assert_ne!(new, id);
        textures.begin(&second, MapLook::CalmDark);
        assert!(textures.tiles.is_empty(), "every tile is coloured anew");
    }

    #[test]
    fn a_sharper_picture_comes_through_the_one_before()
    {
        let context = egui::Context::default();
        let (first, second) = (picture(), picture());
        let key = (ENLARGED_LEVELS, 1, 0);
        let mut textures = MapTextures::default();
        textures.begin(&first, MapLook::Original);
        assert!(textures.part_before(first.coarsest(), key).is_none(), "there was none before the first one");
        let (id, _) = textures.part(&context, &first, key).expect("a tile");
        textures.finish();
        let before = |textures: &MapTextures| return textures.part_before(second.coarsest(), key).map(|((id, _), share)| return (id, share));

        textures.begin(&second, MapLook::Original);
        assert_eq!(before(&textures), Some((id, 0.0)));
        textures.part(&context, &second, key).expect("a tile");
        assert!(textures.finish(), "the next frame shows more of it");
        textures.begin(&second, MapLook::Original);
        assert!(before(&textures).is_some_and(|(_, share)| return share < 1.0));
        textures.before.as_mut().expect("the one before").since = Instant::now().checked_sub(FADE);
        textures.begin(&second, MapLook::Original);
        assert_eq!(before(&textures), None);
        assert!(!textures.finish());

        // A map of another size is another map.
        let image = MapImage { width: 300, height: 300, rgba: vec![9; 300 * 300 * 4] };
        textures.begin(&Arc::new(MapPicture::build(&image).expect("a picture")), MapLook::Original);
        assert_eq!(before(&textures), None);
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
    fn while_a_fine_tile_is_painted_the_finest_one_that_is_ready_stands_in()
    {
        // Seen from close by, where the levels from 5 on are there and the coarsest is 9.
        let asked = |wanted: usize| return (wanted..=9).filter(|level| return is_worth_asking(*level, [wanted, 5.max(wanted)], *level == 9)).collect::<Vec<_>>();
        assert_eq!(asked(2), [2, 5, 9], "3 and 4 would have to be painted too");
        assert_eq!(asked(6), [6, 9], "it is as quickly there as any other");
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
