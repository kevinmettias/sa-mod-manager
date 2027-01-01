//! The world of a game seen from above, for a game whose world can be read: painted from
//! its own shapes and textures, in tiles that lie exactly over the map's picture.
//!
//! The whole world is painted once, about a metre to a point, and kept in the manager's
//! folder of the game. What is seen from closer by is painted when somebody looks there.

mod kept_tiles;
mod pyramid;
mod readers;
mod shelf;
#[cfg(test)]
mod tests;
mod world_files;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use sa_mod_manager_world_scene::{PackedTexture, Placed, Shape, World};
use sa_mod_manager_world_scene::Sky;
use sa_mod_manager_world_view::{Area, paint_in};

pub use self::pyramid::{Pyramid, TilePlace};

use self::kept_tiles::KeptTiles;
use self::readers::Readers;
use self::shelf::{Shelf, SortedWorld, Wanted};
use self::world_files::{PackageWorld, WorldFiles};
use super::schema::TransformSpec;
use super::transform::MapTransform;
use crate::prelude::AppError;

/// Where the world comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct SatelliteSource
{
    pub codec: String,
    /// How the game's coordinates lie on the package's own picture.
    pub transform: TransformSpec,
}

/// The whole world is painted so that a point covers this much of it, or a little more.
const WHOLE_STEP: f32 = 0.9;
/// Where a point covers at least this much, the world is painted as it is seen from afar:
/// nobody can tell, and it takes a tenth of the time.
const AFAR_STEP: f32 = 0.4;
/// It is not painted larger than this along a side, however large the world is. The largest
/// one of a game is a state of thirteen kilometres, in which a street is still one.
const WHOLE_SIDE: usize = 12_500;
/// The whole world is painted in squares of this many points.
const SQUARE: usize = 512;
/// Each square that is painted at the same time takes some memory.
const MOST_THREADS: usize = 10;
/// Whoever reads shapes and textures takes less, and somebody waits for them.
const MOST_READERS: usize = 12;
/// How many samples a point is made of, along each side.
const FINER: usize = 2;
/// Smallest ground distance per texel for on-demand tiles. At the closest zoom
/// a tenth of a metre can span three points, or six pixels on a 2x display.
/// Leave room for the next power of two when choosing a level.
const CLOSEST_STEP: f32 = 0.10 / 8.0;

/// A piece of the picture: red, green and blue of each point, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece
{
    pub width: usize,
    pub height: usize,
    pub points: Vec<[u8; 3]>,
}

/// The world as it is seen from close by and, where that is another, from afar.
struct Worlds
{
    whole: Arc<World>,
    /// Each is made when somebody looks from there. A world in three dimensions needs neither,
    /// and the list of a large one takes some hundred megabytes.
    near: OnceLock<SortedWorld>,
    afar: OnceLock<Option<SortedWorld>>,
}

impl Worlds
{
    fn of(world: World) -> Self
    {
        return Self { whole: Arc::new(world), near: OnceLock::new(), afar: OnceLock::new() };
    }

    fn near(&self) -> &SortedWorld
    {
        return self.near.get_or_init(|| {
            let world = &self.whole;
            if !world.is_linked()
            {
                return SortedWorld::of(Arc::clone(world), true);
            }
            // What the things leave open is filled with their closest simple versions only.
            let (placed, far) = (world.placed.iter().map(Placed::alone).collect(), world.closest_simple());
            return SortedWorld::of(Arc::new(World { models: world.models.clone(), placed, near_only: world.near_only, far, water: world.water.clone() }), false);
        });
    }

    fn afar(&self) -> Option<&SortedWorld>
    {
        let of = |world: World| return SortedWorld::of(Arc::new(world), !self.whole.is_linked());
        return self.afar.get_or_init(|| return self.whole.from_afar().map(of)).as_ref();
    }
}

/// The world of one game, ready to give any of its tiles.
pub struct Satellite
{
    files: Box<dyn WorldFiles>,
    pyramid: Pyramid,
    /// The world's place of the upper left corner of the picture, and how much of the
    /// world the whole picture is wide.
    corner: [f32; 2],
    sides: [f32; 2],
    tiles: KeptTiles,
    worlds: OnceLock<Result<Worlds, String>>,
    shelf: Mutex<Shelf>,
    readers: Readers,
    /// The light of the sky the tiles are painted in.
    sky: Sky,
}

impl Satellite
{
    /// The world of the package `package_id` under a map picture of this size.
    ///
    /// # Errors
    ///
    /// When the package has no such codec, its files cannot be read, or the picture does
    /// not lie straight over the world.
    pub fn open(package_id: &str, source: &SatelliteSource, game_root: &Path, install_root: &Path, size: [u32; 2]) -> Result<Self, AppError>
    {
        return Self::open_in(package_id, source, game_root, install_root, size, Sky::day());
    }

    /// The same in the given light of the sky, such as another time of day. Tiles for another
    /// light are painted and kept apart from the map's own.
    pub fn open_in(package_id: &str, source: &SatelliteSource, game_root: &Path, install_root: &Path, size: [u32; 2], sky: Sky) -> Result<Self, AppError>
    {
        let files = PackageWorld::new(super::model::codecs_of_package(package_id)?, &source.codec, install_root);
        let identity = files.identity()?;
        return Self::over_in(Box::new(files), &identity, source, game_root, size, sky);
    }

    /// `identity` is another text when the files of the world are others.
    fn over(files: Box<dyn WorldFiles>, identity: &str, source: &SatelliteSource, game_root: &Path, size: [u32; 2]) -> Result<Self, AppError>
    {
        return Self::over_in(files, identity, source, game_root, size, Sky::day());
    }

    fn over_in(files: Box<dyn WorldFiles>, identity: &str, source: &SatelliteSource, game_root: &Path, size: [u32; 2], sky: Sky) -> Result<Self, AppError>
    {
        let transform = MapTransform::fit(&source.transform, f64::from(size[0]), f64::from(size[1]))?;
        let (corner, sides) = straight_over(&transform, size).ok_or_else(|| return AppError::Usage("the map's picture is turned or stretched, so the world cannot lie under it".to_string()))?;
        let pyramid = Pyramid::of(size, sides[0], CLOSEST_STEP);
        let light = if sky == Sky::day() { String::new() } else { format!(" sky {:?} {:?} {:?}", sky.toward_sun, sky.sunlight, sky.skylight) };
        let tiles = KeptTiles::of(&source.codec, game_root, &format!("{identity} {size:?} {corner:?} {sides:?}{light}"));
        return Ok(Self { files, pyramid, corner, sides, tiles, worlds: OnceLock::new(), shelf: Mutex::default(), readers: Readers::default(), sky });
    }

    #[must_use]
    pub fn pyramid(&self) -> &Pyramid
    {
        return &self.pyramid;
    }

    /// Whether the whole world is painted already.
    #[must_use]
    pub fn is_made(&self) -> bool
    {
        return self.tiles.is_whole();
    }

    /// Paint the whole world, in every size up to about a metre to a point. `told` gets
    /// how much of it is done, from 0 to 1, and says whether to go on.
    ///
    /// # Errors
    ///
    /// When the world cannot be read, the tiles cannot be written, or `told` said no.
    pub fn make(&self, told: &(dyn Fn(f32) -> bool + Sync)) -> Result<(), AppError>
    {
        self.worlds()?;
        let level = self.whole_level();
        let [width, height] = self.pyramid.level_size(level);
        let mut squares: Vec<[usize; 2]> = (0..height).step_by(SQUARE).flat_map(|top| return (0..width).step_by(SQUARE).map(move |left| return [left, top])).collect();
        // What stands in one square mostly stands in the next one too.
        squares.sort_by_key(|[left, top]| return along_a_z([left / SQUARE, top / SQUARE]));
        let (next, done, laid) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        let painted = Mutex::new(Piece { width, height, points: vec![[0; 3]; width.saturating_mul(height)] });
        let failed: Mutex<Option<AppError>> = Mutex::new(None);
        let paint_squares = || {
            while let Some([left, top]) = squares.get(next.fetch_add(1, Ordering::Relaxed)).copied()
            {
                let size = [SQUARE.min(width.saturating_sub(left)), SQUARE.min(height.saturating_sub(top))];
                let square = self.painted(level, ([whole(left), whole(top)], size), Wanted::AllOfTheWorld);
                let count = done.fetch_add(1, Ordering::Relaxed).saturating_add(1);
                let goes_on = told(share(count, squares.len()));
                match square
                {
                    Ok(square) if goes_on =>
                    {
                        painted.lock().unwrap_or_else(PoisonError::into_inner).lay(&square, [left, top]);
                        laid.fetch_add(1, Ordering::Relaxed);
                    }
                    Ok(_) => next.store(squares.len(), Ordering::Relaxed),
                    Err(reason) =>
                    {
                        next.store(squares.len(), Ordering::Relaxed);
                        *failed.lock().unwrap_or_else(PoisonError::into_inner) = Some(reason);
                    }
                }
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..Self::threads()
            {
                scope.spawn(paint_squares);
            }
        });
        if let Some(reason) = failed.into_inner().unwrap_or_else(PoisonError::into_inner)
        {
            return Err(reason);
        }
        if laid.into_inner() < squares.len()
        {
            return Err(AppError::Usage("the satellite view was not made to its end".to_string()));
        }
        self.rest();
        return self.keep_all(level, painted.into_inner().unwrap_or_else(PoisonError::into_inner));
    }

    /// Cut the whole picture and every smaller one into tiles.
    fn keep_all(&self, finest: usize, mut picture: Piece) -> Result<(), AppError>
    {
        for level in finest..=self.pyramid.coarsest()
        {
            if level > finest
            {
                picture = picture.halved(self.pyramid.level_size(level));
            }
            let places: Vec<TilePlace> = self.pyramid.tiles(level).collect();
            let kept: Result<Vec<()>, AppError> = sa_mod_manager_foundation::at_once::each_of(&places, |place| {
                let ([left, top], size) = self.pyramid.bordered(*place)?;
                return Some(self.tiles.keep(*place, &picture.part([left, top], size)));
            })
            .into_iter()
            .flatten()
            .collect();
            kept?;
        }
        return self.tiles.set_whole();
    }

    /// One tile with a border of one point around it, painted when it is not there yet.
    /// `None` for a place that is not on the picture.
    ///
    /// # Errors
    ///
    /// When the world cannot be read.
    pub fn tile(&self, place: TilePlace) -> Result<Option<Piece>, AppError>
    {
        let Some((corner, size)) = self.pyramid.bordered(place) else
        {
            return Ok(None);
        };
        if let Some(kept) = self.saved_tile(place)
        {
            return Ok(Some(kept));
        }
        let piece = self.painted(place.level, (corner, size), Wanted::OnePlace)?;
        // error: allow what is kept only saves time
        let _ = self.tiles.keep(place, &piece);
        return Ok(Some(piece));
    }

    /// Whether a worker can try a saved tile without opening the world. No disk access.
    #[must_use]
    pub fn has_saved_tile(&self, place: TilePlace) -> bool
    {
        return self.tiles.contains(place);
    }

    /// A cache miss never makes the worker responsible for painting the world.
    /// A missing or damaged tile can be scheduled for a fresh render on the next frame.
    #[must_use]
    pub fn saved_tile(&self, place: TilePlace) -> Option<Piece>
    {
        let (_, size) = self.pyramid.bordered(place)?;
        let piece = self.tiles.read(place).filter(|piece| return [piece.width, piece.height] == size);
        if piece.is_none() && self.tiles.contains(place)
        {
            self.tiles.forget(place);
        }
        return piece;
    }

    /// The same for a picture of the whole world that is written away. What is painted for it
    /// is not kept: it would take the room of the places somebody looks at.
    ///
    /// # Errors
    ///
    /// When the world cannot be read.
    pub fn passing_tile(&self, place: TilePlace) -> Result<Option<Piece>, AppError>
    {
        let Some(bordered) = self.pyramid.bordered(place) else
        {
            return Ok(None);
        };
        return self.tiles.read(place).map_or_else(|| return self.painted(place.level, bordered, Wanted::AllOfTheWorld), Ok).map(Some);
    }

    /// How many tiles are painted at the same time at most: each takes some memory, and
    /// somebody may be playing the game.
    #[must_use]
    pub fn threads() -> usize
    {
        return std::thread::available_parallelism().map_or(1, usize::from).div_ceil(2).min(MOST_THREADS);
    }

    /// How many read the world at the same time at most, for somebody who waits for it.
    #[must_use]
    pub fn readers() -> usize
    {
        return std::thread::available_parallelism().map_or(1, usize::from).div_ceil(2).min(MOST_READERS);
    }

    /// The world itself, for whoever draws it in another way than from above.
    ///
    /// # Errors
    ///
    /// When it cannot be read.
    pub fn world(&self) -> Result<&World, AppError>
    {
        return self.worlds().map(|worlds| return worlds.whole.as_ref());
    }

    /// Where the upper left corner of the map's picture lies in the world, and how far the
    /// picture reaches from there to the right and down.
    #[must_use]
    pub fn ground(&self) -> ([f32; 2], [f32; 2])
    {
        return (self.corner, self.sides);
    }

    /// The shapes of some models, by the names the world has for them, and as many of the first
    /// ones as are read at once. Triangles that are smaller than `least` can be left out.
    ///
    /// # Errors
    ///
    /// When they cannot be read.
    pub fn shapes(&self, names: &[&str], least: f32) -> Result<Vec<Shape>, AppError>
    {
        return self.files.shapes(names, least).map(Option::unwrap_or_default);
    }

    /// The textures of some places, by the names the world has for these.
    ///
    /// # Errors
    ///
    /// When they cannot be read.
    pub fn textures(&self, places: &[&str]) -> Result<Vec<Vec<PackedTexture>>, AppError>
    {
        return self.files.textures(places, None).map(Option::unwrap_or_default);
    }

    /// What stands where; read once.
    fn worlds(&self) -> Result<&Worlds, AppError>
    {
        let read = || {
            if let Some(world) = self.tiles.world()
            {
                return Ok(Worlds::of(world));
            }
            let world = self.files.world().map_err(|reason| return reason.to_string())?;
            let world = world.ok_or_else(|| return "the game's files have no world".to_string())?;
            self.tiles.keep_world(&world);
            return Ok(Worlds::of(world));
        };
        return self.worlds.get_or_init(read).as_ref().map_err(|reason| return AppError::Usage(reason.clone()));
    }

    fn painted(&self, level: usize, (corner, size): ([i32; 2], [usize; 2]), wanted: Wanted) -> Result<Piece, AppError>
    {
        let worlds = self.worlds()?;
        let area = self.area(level, corner, size);
        let is_afar = area.step[0].min(area.step[1]) >= AFAR_STEP;
        let world = is_afar.then(|| return worlds.afar()).flatten().unwrap_or_else(|| return worlds.near());
        let hands = shelf::Hands::new((world, wanted), (&self.shelf, &self.readers), self.files.as_ref());
        let points = paint_in(&world.world, &hands, area, FINER, &self.sky);
        return hands.failure().map_or(Ok(Piece { width: area.width, height: area.height, points }), Err);
    }

    /// The part of the world under a part of one level.
    fn area(&self, level: usize, [left, top]: [i32; 2], [width, height]: [usize; 2]) -> Area
    {
        let ([wide, high], [across, down]) = (self.pyramid.level_size(level), self.sides);
        let step = [across / pyramid::counted(wide), down / pyramid::counted(high)];
        let [corner_x, corner_y] = self.corner;
        // cast: allow the sides of a level are far below what an f32 holds exactly
        return Area { left: corner_x + left as f32 * step[0], far: corner_y - top as f32 * step[1], step, width, height };
    }

    /// Give back the memory of the shapes and textures that were read. They are read again
    /// when something new is painted.
    pub fn rest(&self)
    {
        *self.shelf.lock().unwrap_or_else(PoisonError::into_inner) = Shelf::default();
        sa_mod_manager_plugin_host::forget_unpacked();
    }

    /// The level the whole world is painted in. All coarser ones are there too.
    #[must_use]
    pub fn whole_level(&self) -> usize
    {
        let is_enough = |level: &usize| {
            let [width, height] = self.pyramid.level_size(*level);
            return self.sides[0] / pyramid::counted(width) >= WHOLE_STEP && width.max(height) <= WHOLE_SIDE;
        };
        return (self.pyramid.finest()..=self.pyramid.coarsest()).find(is_enough).unwrap_or(self.pyramid.coarsest());
    }
}

/// The world's place of the upper left corner of a picture and how much of the world it is
/// wide and high, when the picture lies straight over the world. A codec gives its world
/// with the first number growing to the right of the picture and the second one to its top,
/// whichever way the game's own numbers go, so the corner is told in the same way.
fn straight_over(transform: &MapTransform, [width, height]: [u32; 2]) -> Option<([f32; 2], [f32; 2])>
{
    /// How much a side may lean, as a share of the other one.
    const STRAIGHT: f64 = 0.01;
    /// How much longer a metre may be drawn one way than the other.
    const ALIKE: f64 = 0.1;
    let at = |x: u32, y: u32| return transform.pixel_to_world([f64::from(x), f64::from(y)]).ok();
    let ([left, far], [right, far_too], [left_too, near]) = (at(0, 0)?, at(width, 0)?, at(0, height)?);
    let (across, down) = (right - left, far - near);
    let is_straight = (far_too - far).abs() <= across.abs() * STRAIGHT && (left_too - left).abs() <= across.abs() * STRAIGHT;
    let [along, upright] = [across.abs() * f64::from(height), down.abs() * f64::from(width)];
    let is_even = along > 0.0 && (along - upright).abs() <= along * ALIKE;
    // cast: allow the world of a game is some kilometres wide
    let told = || return ([(left * across.signum()) as f32, (far * down.signum()) as f32], [across.abs() as f32, down.abs() as f32]);
    return (is_straight && is_even).then(told);
}

/// The order in which places that lie near each other in both directions come after each
/// other: by the digits of the column and the row in turn.
fn along_a_z([column, row]: [usize; 2]) -> usize
{
    return (0..usize::BITS / 2).fold(0, |order, digit| {
        let [column, row] = [column, row].map(|number| return number >> digit & 1);
        return order | (column | row << 1) << digit.saturating_mul(2);
    });
}

/// A place on a picture as a number that can lie outside of it.
fn whole(place: usize) -> i32
{
    return i32::try_from(place).unwrap_or(i32::MAX);
}

fn share(count: usize, of: usize) -> f32
{
    return pyramid::counted(count) / pyramid::counted(of.max(1));
}

impl Piece
{
    /// Lay a smaller piece into this one.
    fn lay(&mut self, piece: &Self, [left, top]: [usize; 2])
    {
        let rows = self.points.chunks_mut(self.width.max(1)).skip(top);
        for (row, own) in rows.zip(piece.points.chunks(piece.width.max(1)))
        {
            for (point, own) in row.iter_mut().skip(left).zip(own)
            {
                *point = *own;
            }
        }
    }

    /// A part of it. What lies over the sides is as they are.
    fn part(&self, [left, top]: [i32; 2], [width, height]: [usize; 2]) -> Self
    {
        let within = |at: i32, side: usize| return usize::try_from(at).unwrap_or(0).min(side.saturating_sub(1));
        let mut points = Vec::with_capacity(width.saturating_mul(height));
        for row in 0..height
        {
            let start = within(top.saturating_add(whole(row)), self.height).saturating_mul(self.width);
            let columns = (0..width).map(|column| return start.saturating_add(within(left.saturating_add(whole(column)), self.width)));
            points.extend(columns.map(|place| return self.points.get(place).copied().unwrap_or_default()));
        }
        return Self { width, height, points };
    }

    /// Half as large, each point the mean of the four it stands for.
    fn halved(&self, [width, height]: [usize; 2]) -> Self
    {
        let mut points = Vec::with_capacity(width.saturating_mul(height));
        for row in 0..height
        {
            for column in 0..width
            {
                let corner = [whole(column.saturating_mul(2)), whole(row.saturating_mul(2))];
                let mut sums = [2_u16; 3];
                for point in self.part(corner, [2, 2]).points
                {
                    for (sum, channel) in sums.iter_mut().zip(point)
                    {
                        *sum = sum.saturating_add(u16::from(channel));
                    }
                }
                points.push(sums.map(|sum| return u8::try_from(sum / 4).unwrap_or(u8::MAX)));
            }
        }
        return Self { width, height, points };
    }
}
