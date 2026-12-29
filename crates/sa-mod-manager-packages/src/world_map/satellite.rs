//! The world of a game seen from above, for a game whose world can be read: painted from
//! its own shapes and textures, in tiles that lie exactly over the map's picture.
//!
//! The whole world is painted once, about a metre to a point, and kept in the manager's
//! folder of the game. What is seen from closer by is painted when somebody looks there.

mod kept_tiles;
mod pyramid;
mod shelf;
#[cfg(test)]
mod tests;
mod world_files;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use sa_mod_manager_world_scene::World;
use sa_mod_manager_world_view::{Area, paint};

pub use self::pyramid::{Pyramid, TilePlace};

use self::kept_tiles::KeptTiles;
use self::shelf::Shelf;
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
/// It is not painted larger than this along a side, however large the world is.
const WHOLE_SIDE: usize = 9000;
/// The whole world is painted in squares of this many points.
const SQUARE: usize = 512;
/// How many samples a point is made of, along each side.
const FINER: usize = 2;
/// Closer than this there is nothing more to see: the textures end there.
const CLOSEST_STEP: f32 = 0.10;

/// A piece of the picture: red, green and blue of each point, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece
{
    pub width: usize,
    pub height: usize,
    pub points: Vec<[u8; 3]>,
}

/// The world of one game, ready to give any of its tiles.
pub struct Satellite
{
    files: Box<dyn WorldFiles>,
    pyramid: Pyramid,
    /// The world's place of the upper left corner of the picture, and how much of the
    /// world the whole picture is wide.
    corner: [f32; 2],
    across: f32,
    tiles: KeptTiles,
    world: OnceLock<Result<World, String>>,
    shelf: Mutex<Shelf>,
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
        let files = PackageWorld::new(super::model::codecs_of_package(package_id)?, &source.codec, install_root);
        let identity = files.identity()?;
        return Self::over(Box::new(files), &identity, source, game_root, size);
    }

    /// `identity` is another text when the files of the world are others.
    fn over(files: Box<dyn WorldFiles>, identity: &str, source: &SatelliteSource, game_root: &Path, size: [u32; 2]) -> Result<Self, AppError>
    {
        let transform = MapTransform::fit(&source.transform, f64::from(size[0]), f64::from(size[1]))?;
        let (corner, across) = straight_over(&transform, size).ok_or_else(|| return AppError::Usage("the map's picture is turned or stretched, so the world cannot lie under it".to_string()))?;
        let pyramid = Pyramid::of(size, across, CLOSEST_STEP);
        let tiles = KeptTiles::of(&source.codec, game_root, &format!("{identity} {size:?} {corner:?} {across}"));
        return Ok(Self { files, pyramid, corner, across, tiles, world: OnceLock::new(), shelf: Mutex::default() });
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
        let world = self.world()?;
        let level = self.whole_level();
        let [width, height] = self.pyramid.level_size(level);
        let squares: Vec<[usize; 2]> = (0..height).step_by(SQUARE).flat_map(|top| return (0..width).step_by(SQUARE).map(move |left| return [left, top])).collect();
        let (next, done, laid) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        let painted = Mutex::new(Piece { width, height, points: vec![[0; 3]; width.saturating_mul(height)] });
        let failed: Mutex<Option<AppError>> = Mutex::new(None);
        let paint_squares = || {
            while let Some([left, top]) = squares.get(next.fetch_add(1, Ordering::Relaxed)).copied()
            {
                let area = self.area(level, [whole(left), whole(top)], [SQUARE.min(width.saturating_sub(left)), SQUARE.min(height.saturating_sub(top))]);
                let square = self.painted(world, area);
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
        // Not on all threads: somebody may be playing the game.
        let threads = std::thread::available_parallelism().map_or(1, usize::from).div_ceil(2);
        std::thread::scope(|scope| {
            for _ in 0..threads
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
            let kept: Result<Vec<()>, AppError> = super::at_once::each_of(&places, |place| {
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
        if let Some(kept) = self.tiles.read(place)
        {
            return Ok(Some(kept));
        }
        let piece = self.painted(self.world()?, self.area(place.level, corner, size))?;
        // error: allow what is kept only saves time
        let _ = self.tiles.keep(place, &piece);
        return Ok(Some(piece));
    }

    /// What stands where; read once.
    fn world(&self) -> Result<&World, AppError>
    {
        let read = || {
            if let Some(world) = self.tiles.world()
            {
                return Ok(world);
            }
            let world = self.files.world().map_err(|reason| return reason.to_string())?;
            let world = world.ok_or_else(|| return "the game's files have no world".to_string())?;
            self.tiles.keep_world(&world);
            return Ok(world);
        };
        return self.world.get_or_init(read).as_ref().map_err(|reason| return AppError::Usage(reason.clone()));
    }

    fn painted(&self, world: &World, area: Area) -> Result<Piece, AppError>
    {
        let hands = shelf::Hands::new(world, &self.shelf, self.files.as_ref());
        let points = paint(world, &hands, area, FINER);
        return hands.failure().map_or(Ok(Piece { width: area.width, height: area.height, points }), Err);
    }

    /// The part of the world under a part of one level.
    fn area(&self, level: usize, [left, top]: [i32; 2], [width, height]: [usize; 2]) -> Area
    {
        let step = self.across / pyramid::counted(self.pyramid.level_size(level)[0]);
        let [corner_x, corner_y] = self.corner;
        // cast: allow the sides of a level are far below what an f32 holds exactly
        return Area { left: corner_x + left as f32 * step, far: corner_y - top as f32 * step, step, width, height };
    }

    /// Give back the memory of the shapes and textures that were read. They are read again
    /// when something new is painted.
    pub fn rest(&self)
    {
        *self.shelf.lock().unwrap_or_else(PoisonError::into_inner) = Shelf::default();
    }

    /// The level the whole world is painted in. All coarser ones are there too.
    #[must_use]
    pub fn whole_level(&self) -> usize
    {
        let is_enough = |level: &usize| {
            let [width, height] = self.pyramid.level_size(*level);
            return self.across / pyramid::counted(width) >= WHOLE_STEP && width.max(height) <= WHOLE_SIDE;
        };
        return (self.pyramid.finest()..=self.pyramid.coarsest()).find(is_enough).unwrap_or(self.pyramid.coarsest());
    }
}

/// The world's place of the upper left corner of a picture and how much of the world it is
/// wide, when the picture lies straight over the world and is as large along both sides.
fn straight_over(transform: &MapTransform, [width, height]: [u32; 2]) -> Option<([f32; 2], f32)>
{
    /// How much longer one side may be drawn than the other.
    const ALIKE: f64 = 0.01;
    let at = |x: u32, y: u32| return transform.pixel_to_world([f64::from(x), f64::from(y)]).ok();
    let ([left, far], [right, far_too], [left_too, near]) = (at(0, 0)?, at(width, 0)?, at(0, height)?);
    let (across, down) = (right - left, far - near);
    let is_straight = (far_too - far).abs() <= across.abs() * ALIKE && (left_too - left).abs() <= across.abs() * ALIKE;
    let is_even = (across * f64::from(height) - down * f64::from(width)).abs() <= (across * f64::from(height)).abs() * ALIKE;
    // cast: allow the world of a game is some kilometres wide
    return (across > 0.0 && down > 0.0 && is_straight && is_even).then_some(([left as f32, far as f32], across as f32));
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
