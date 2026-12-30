//! The map tiles that are on the graphics card. Only the tiles in sight are
//! uploaded, a few in each frame so that the map keeps moving, and those that
//! left the canvas are dropped again. Tiles larger than the picture are painted
//! beside the window; the map shows the coarser ones until they are there.
//! Every tile lives in a layer of one texture, and a pass of the map draws all
//! of its tiles in one go; the colours the map is shown in are the shader's.

use eframe::egui::{self, ColorImage, Rect, pos2};
use eframe::wgpu::TextureFormat;
use super::BTreeMap;
use super::map_look::MapLook;
use super::map_picture::{MapPicture, TILE_SIDE};
use super::map_tiles::{EncodedTile, LAYER_SIDE, LAYERS, MapTiles, TileBatch, TilePlacement, TileStorageStrategy};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

/// How many tiles one frame colours and uploads. Until its turn comes, a tile is
/// drawn from a coarser one.
const TILES_A_FRAME: usize = 4;

/// How long the tiles are kept when the map is not drawn: looking up something on
/// another page and coming back should not paint them again.
const KEPT_UNUSED: Duration = Duration::from_secs(30);

/// How long another picture of the same map takes to come through the one before.
const FADE: Duration = Duration::from_millis(400);

/// How many tiles are painted at the same time. As many again may be read that are there
/// already.
const PAINTED_AT_ONCE: usize = 6;

/// How many threads paint tiles. They stay while the map is open, so a map dragged or zoomed
/// makes no thread for every tile it uncovers.
const PAINTERS: usize = 4;

/// One tile: the picture level, its column and its row.
pub(crate) type TileKey = (usize, usize, usize);

struct UploadedTile
{
    /// The layer of the graphics card's texture that holds it.
    layer: u32,
    /// The tile's own width and height, without the border.
    size: [usize; 2],
    last_drawn: u64,
    /// Which tile this is, for forgetting one the graphics card cannot take.
    token: u64,
}

/// A tile ready for the graphics card: its own size, the format and bytes its
/// strategy made, all with the border. None for a place that is not on the picture.
type PaintedTile = Option<([usize; 2], TextureFormat, EncodedTile)>;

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
    fn begin(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, key: TileKey, painters: &mut Painters, strategy: &Arc<dyn TileStorageStrategy>)
    {
        let is_ready = |level: usize| return picture.ready_level().is_some_and(|ready| return level >= ready);
        let alike = self.begun.iter().filter(|(level, ..)| return is_ready(*level) == is_ready(key.0)).count();
        if alike >= PAINTED_AT_ONCE || self.begun.contains(&key)
        {
            return;
        }
        self.begin_now(context, picture, key, painters, strategy);
    }

    /// Begin a tile at once, without counting the others: one that shows in this frame and
    /// cannot be made on the window's thread. Says whether a painter has it, now or already.
    fn begin_now(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, key: TileKey, painters: &mut Painters, strategy: &Arc<dyn TileStorageStrategy>) -> bool
    {
        if self.begun.contains(&key)
        {
            return true;
        }
        let job = PaintJob {
            key,
            picture: Arc::clone(picture),
            sender: self.painter.clone(),
            context: context.clone(),
            strategy: Arc::clone(strategy),
        };
        if painters.submit(job)
        {
            self.begun.insert(key);
            return true;
        }
        return false;
    }
}

/// One tile for a painter thread to paint.
struct PaintJob
{
    key: TileKey,
    picture: Arc<MapPicture>,
    /// The easel of the picture it is for. A tile of an earlier picture finds nobody who listens.
    sender: Sender<(TileKey, PaintedTile)>,
    context: egui::Context,
    /// How its pixels are kept: the tile is encoded beside the window, not while a picture is drawn.
    strategy: Arc<dyn TileStorageStrategy>,
}

/// The threads that paint tiles: made when the first tile needs one, and ended with the
/// textures that hold their tiles.
#[derive(Default)]
struct Painters
{
    jobs: Option<Sender<PaintJob>>,
}

impl Painters
{
    fn submit(&mut self, job: PaintJob) -> bool
    {
        let jobs = self.jobs.get_or_insert_with(start_painters);
        return jobs.send(job).is_ok();
    }
}

/// Start the painter threads, each taking a tile until its jobs are dropped.
fn start_painters() -> Sender<PaintJob>
{
    let (jobs, asked) = channel::<PaintJob>();
    let asked = Arc::new(Mutex::new(asked));
    for _ in 0..PAINTERS
    {
        let asked = Arc::clone(&asked);
        // A thread that cannot start leaves the others; tiles still come, only slower.
        drop(std::thread::Builder::new().name("map-tile".to_string()).spawn(move || {
            loop
            {
                let job = {
                    let asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
                    asked.recv()
                };
                let Ok(job) = job else
                {
                    return;
                };
                let format = job.strategy.format();
                let tile = tile_of(&job.picture, job.key).map(|(size, image)| return (size, format, job.strategy.encode(&image)));
                if job.sender.send((job.key, tile)).is_ok()
                {
                    job.context.request_repaint();
                }
            }
        }));
    }
    return jobs;
}

/// One tile of a picture: its own size without the border, and its pixels with it.
fn tile_of(picture: &MapPicture, (level, column, row): TileKey) -> Option<([usize; 2], ColorImage)>
{
    return picture.tile(level, column, row);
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
    /// The texture of tile layers and the pass that draws them, on the graphics card.
    gpu: MapTiles,
    /// The threads that paint tiles beside the window.
    painters: Painters,
    /// Which tile the next one kept is, so a tile the graphics card cannot take is told apart.
    next_token: u64,
}

/// What was on the screen before the picture changed.
struct Before
{
    tiles: BTreeMap<TileKey, UploadedTile>,
    /// Since when the new tiles have been coming through: from when each place has its own, or
    /// the finest one that is quickly there.
    since: Option<Instant>,
}

impl MapTextures
{
    /// Tiles kept by the strategy of this name (`lossless`, `bc7` or `bc1`), instead of the
    /// one the environment asks for.
    pub(crate) fn with_storage(id: &str) -> Result<Self, String>
    {
        let gpu = MapTiles::with_strategy(id)?;
        return Ok(Self { gpu, ..Self::default() });
    }

    /// Start a frame that draws `picture` in this look. Tiles of another picture of the
    /// same size are shown until the new ones have come through. A look that changes keeps
    /// every tile: the colours are the shader's.
    pub(crate) fn begin(&mut self, picture: &Arc<MapPicture>, look: MapLook)
    {
        if self.picture.as_ptr() != Arc::as_ptr(picture)
        {
            let tiles = std::mem::take(&mut self.tiles);
            self.before = (self.size == picture.size() && !tiles.is_empty()).then_some(Before { tiles, since: None });
            self.easel = Easel::default();
            self.picture = Arc::downgrade(picture);
            self.size = picture.size();
        }
        else if let Some(before) = &mut self.before && !self.is_rough
        {
            let since = *before.since.get_or_insert_with(Instant::now);
            if since.elapsed() >= FADE
            {
                self.before = None;
            }
        }
        self.look = look;
        self.frame = self.frame.wrapping_add(1);
        self.uploaded = 0;
        self.is_waiting = false;
        self.is_rough = false;
        self.drawn_at = Some(Instant::now());
        // Take what the painters finished once for the frame, not once for each tile in sight.
        self.take_painted();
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

    /// Upload the tiles that have been painted by now, and let go of any the graphics card
    /// could not take so they are painted again in the format it keeps.
    fn take_painted(&mut self)
    {
        let rejected = self.gpu.take_rejected();
        if !rejected.is_empty()
        {
            let is_rejected = |tile: &UploadedTile| return rejected.contains(&tile.token);
            self.tiles.retain(|_, tile| return !is_rejected(tile));
            if let Some(before) = &mut self.before
            {
                before.tiles.retain(|_, tile| return !is_rejected(tile));
            }
        }
        while let Ok((key, painted)) = self.easel.painted.try_recv()
        {
            self.easel.begun.remove(&key);
            if let Some((size, format, encoded)) = painted
            {
                if self.store_encoded(key, size, format, encoded).is_none()
                {
                    self.is_waiting = true;
                }
            }
        }
    }

    /// The tile of one place that shows it: itself, or the same place on a coarser one
    /// while the tile waits for its turn.
    pub(crate) fn part(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, key: TileKey) -> Option<TilePlacement>
    {
        // What is there already comes long before what has to be painted.
        let ready = picture.ready_level().unwrap_or(0).max(key.0);
        for (place, square) in stand_ins(key, picture.coarsest())
        {
            let is_quick = self.tiles.contains_key(&place) || !picture.is_made_beside(place.0);
            if is_worth_asking(place.0, [key.0, ready], is_quick) && let Some(placement) = self.tile(context, picture, place, square)
            {
                self.is_rough |= place.0 > ready;
                return Some(placement);
            }
        }
        self.is_rough = true;
        return None;
    }

    /// What showed a tile before the picture changed, while the new one comes through,
    /// and how much of the new one is there by now.
    pub(crate) fn part_before(&mut self, coarsest: usize, key: TileKey) -> Option<(TilePlacement, f32)>
    {
        let frame = self.frame;
        let before = self.before.as_mut()?;
        let along = before.since.map_or(0.0, |since| return since.elapsed().as_secs_f32() / FADE.as_secs_f32()).min(1.0);
        let (place, square) = stand_ins(key, coarsest).find(|(place, _)| return before.tiles.contains_key(place))?;
        let tile = before.tiles.get_mut(&place)?;
        tile.last_drawn = frame;
        let placement = TilePlacement { layer: tile.layer, uv: without_border(tile.size, square) };
        return Some((placement, along * along * (3.0 - 2.0 * along)));
    }

    /// The place in a layer of one tile and the tile's size without its border; none
    /// when the frame has uploaded enough, or when the tile is still painted.
    /// The coarsest level never waits.
    fn tile(&mut self, context: &egui::Context, picture: &Arc<MapPicture>, key: TileKey, square: [f32; 3]) -> Option<TilePlacement>
    {
        let frame = self.frame;
        if let Some(tile) = self.tiles.get_mut(&key)
        {
            tile.last_drawn = frame;
            return Some(TilePlacement { layer: tile.layer, uv: without_border(tile.size, square) });
        }
        let strategy = self.gpu.strategy();
        if picture.is_made_beside(key.0)
        {
            self.is_waiting = true;
            self.easel.begin(context, picture, key, &mut self.painters, &strategy);
            return None;
        }
        // Reading a stored tile of the world from its file and decoding it takes a few
        // milliseconds too, and a compressed one takes a few more to encode: done beside the
        // window, like one that has to be painted, so a frame that uncovers several does not
        // hold them all.
        if !strategy.is_lossless() || picture.reads_tile_beside(key.0)
        {
            if self.easel.begin_now(context, picture, key, &mut self.painters, &strategy)
            {
                self.is_waiting = true;
                return None;
            }
        }
        if self.uploaded >= TILES_A_FRAME && key.0 < picture.coarsest()
        {
            self.is_waiting = true;
            return None;
        }
        let (size, image) = tile_of(picture, key)?;
        let layer = self.store(key, size, image)?;
        self.uploaded = self.uploaded.saturating_add(1);
        return Some(TilePlacement { layer, uv: without_border(size, square) });
    }

    /// Encode a tile's image and hand it to its layer, and remember where it is. None when
    /// every layer is still drawn in this frame.
    fn store(&mut self, key: TileKey, size: [usize; 2], image: ColorImage) -> Option<u32>
    {
        let strategy = self.gpu.strategy();
        let format = strategy.format();
        let encoded = strategy.encode(&image);
        return self.store_encoded(key, size, format, encoded);
    }

    /// Hand an encoded tile to its layer, and remember where it is. None when every layer is
    /// still drawn in this frame.
    fn store_encoded(&mut self, key: TileKey, size: [usize; 2], format: TextureFormat, encoded: EncodedTile) -> Option<u32>
    {
        let layer = self.free_layer()?;
        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1);
        self.gpu.queue(layer, format, token, encoded);
        self.tiles.insert(key, UploadedTile { layer, size, last_drawn: self.frame, token });
        return Some(layer);
    }

    /// A layer no tile holds, or the one whose tile was drawn longest ago without being
    /// drawn in this frame; the picture before first, whose tiles only stand in.
    fn free_layer(&mut self) -> Option<u32>
    {
        let layer_count = usize::try_from(LAYERS).unwrap_or(0).min(64);
        // One bit for each layer: no list to build for every tile that is stored.
        let mut used = 0_u64;
        let tiles = self.tiles.values().chain(self.before.iter().flat_map(|before| return before.tiles.values()));
        for layer in tiles.map(|tile| return tile.layer).filter(|layer| return usize::try_from(*layer).is_ok_and(|slot| return slot < 64))
        {
            if let Ok(slot) = usize::try_from(layer)
            {
                used |= 1_u64 << slot;
            }
        }
        if let Some(free) = (0..layer_count).find(|slot| return used & (1_u64 << slot) == 0)
        {
            return u32::try_from(free).ok();
        }
        let frame = self.frame;
        let stalest = |tiles: &BTreeMap<TileKey, UploadedTile>| -> Option<TileKey> {
            return tiles.iter().filter(|(_, tile)| return tile.last_drawn < frame).min_by_key(|(_, tile)| return tile.last_drawn).map(|(key, _)| return *key);
        };
        if let Some(before) = self.before.as_mut() && let Some(key) = stalest(&before.tiles)
        {
            return before.tiles.remove(&key).map(|tile| return tile.layer);
        }
        let key = stalest(&self.tiles)?;
        return self.tiles.remove(&key).map(|tile| return tile.layer);
    }

    /// End the frame: says whether another frame is needed for tiles that had to wait.
    pub(crate) fn finish(&mut self) -> bool
    {
        return self.is_waiting();
    }

    /// Whether the last frame did not show the map as it is to look: a place came from a
    /// coarser tile, or from the picture before.
    pub(crate) fn is_waiting(&self) -> bool
    {
        return self.is_waiting || self.before.is_some();
    }

    /// The colours the map is shown in this frame.
    pub(crate) fn look(&self) -> MapLook
    {
        return self.look;
    }

    /// Draw the tiles of one pass of the map into the painter's part of the screen.
    pub(crate) fn paint(&self, painter: &egui::Painter, batch: TileBatch)
    {
        self.gpu.paint(painter, batch);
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

/// The part of a layer that shows a square of its tile. `size` is the tile without the
/// border of one pixel; the square's left and top edge and its side are shares of a full tile.
/// A tile fills its layer from its top left corner, so the layer's side is what the texels
/// are counted against.
fn without_border(size: [usize; 2], [left, top, share]: [f32; 3]) -> Rect
{
    // cast: allow a tile side is far below what an f32 holds exactly
    let ([width, height], full, layer) = (size.map(|side| return side as f32), TILE_SIDE as f32, LAYER_SIDE as f32);
    let place = |at: f32, length: f32| return (1.0 + (at * full).min(length)) / layer;
    return Rect::from_min_max(
        pos2(place(left, width), place(top, height)),
        pos2(place(left + share, width), place(top + share, height)),
    );
}

#[cfg(test)]
mod tests;
