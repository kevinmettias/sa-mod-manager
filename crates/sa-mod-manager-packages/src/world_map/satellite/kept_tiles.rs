//! The tiles that are painted already, in the manager's folder of the game. They are
//! thrown away when the files of the game change that they were painted from.

use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};
use std::time::SystemTime;

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageFormat, ImageReader};
use sa_mod_manager_content_identity::sha256_bytes;
use sa_mod_manager_foundation::atomic::write_bytes_atomic;
use sa_mod_manager_foundation::state::state_directory;
use sa_mod_manager_world_scene::World;

use super::{Piece, Pyramid, TilePlace};
use crate::prelude::AppError;

/// Another number when the same world would be painted otherwise.
const KIND: &str = "satellite 6";
/// The original map size is always level 5 on disk, even as finer levels are added.
const STORED_BASE: usize = 5;
/// The file that says that the whole world is there.
const WHOLE: &str = "whole";
const WORLD: &str = "world";
/// How well a tile is kept, of 100.
const QUALITY: u8 = 90;
/// About half a gigabyte. What is seen from close by is painted again beyond that.
const MOST_TILES: usize = 4096;
/// Letters of the identity in the name of the folder.
const NAME_LETTERS: usize = 16;
/// One for the files as they are, and one for those another profile has.
const MOST_WORLDS: usize = 2;

pub(super) struct KeptTiles
{
    folder: PathBuf,
    // Consulted by the window while moving. Never touch the disk under this lock.
    saved: RwLock<BTreeSet<TilePlace>>,
}

impl KeptTiles
{
    /// Where the tiles of a codec's world are kept. `world` is another text for another
    /// world, and for another picture over it.
    pub(super) fn of(codec: &str, game_root: &Path, world: &str) -> Self
    {
        let identity = sha256_bytes(format!("{KIND} {world}").as_bytes());
        let letters: String = identity.rsplit(':').next().unwrap_or(&identity).chars().take(NAME_LETTERS).collect();
        let folder = state_directory(game_root).join("cache").join("map").join(format!("{codec}.satellite")).join(letters);
        let saved: BTreeSet<_> = fs::read_dir(&folder).into_iter().flatten()
            .filter_map(|entry| return Self::place(entry.ok()?.file_name().to_str()?)).collect();
        return Self { folder, saved: RwLock::new(saved) };
    }

    fn place(name: &str) -> Option<TilePlace>
    {
        let mut parts = name.strip_suffix(".jpg")?.split('-');
        let added = Pyramid::BASE_LEVEL.saturating_sub(STORED_BASE);
        let level = match parts.next()?
        {
            detail if detail.starts_with("detail") => added.checked_sub(detail.strip_prefix("detail")?.parse().ok()?)?,
            original => added.checked_add(original.parse().ok()?)?,
        };
        let column = parts.next()?.parse().ok()?;
        let row = parts.next()?.parse().ok()?;
        return parts.next().is_none().then_some(TilePlace { level, column, row });
    }

    pub(super) fn contains(&self, place: TilePlace) -> bool
    {
        return self.saved.read().unwrap_or_else(PoisonError::into_inner).contains(&place);
    }

    pub(super) fn forget(&self, place: TilePlace)
    {
        self.saved.write().unwrap_or_else(PoisonError::into_inner).remove(&place);
    }

    fn file(&self, place: TilePlace) -> PathBuf
    {
        let added = Pyramid::BASE_LEVEL.saturating_sub(STORED_BASE);
        let level = match place.level.checked_sub(added)
        {
            Some(original) => original.to_string(),
            None => format!("detail{}", added.saturating_sub(place.level)),
        };
        return self.folder.join(format!("{level}-{}-{}.jpg", place.column, place.row));
    }

    /// Whether the whole world is painted.
    pub(super) fn is_whole(&self) -> bool
    {
        return self.folder.join(WHOLE).is_file();
    }

    /// Say that the whole world is there, and throw away what is left of older ones.
    pub(super) fn set_whole(&self) -> Result<(), AppError>
    {
        write_bytes_atomic(&self.folder.join(WHOLE), KIND.as_bytes())?;
        let changed = |folder: &PathBuf| return fs::metadata(folder).and_then(|about| return about.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let mut worlds: Vec<PathBuf> = self.folder.parent().and_then(|folder| return fs::read_dir(folder).ok()).into_iter().flatten().flatten().map(|entry| return entry.path()).filter(|folder| return is_a_world(folder)).collect();
        worlds.sort_by_key(|folder| return std::cmp::Reverse((folder == &self.folder, changed(folder))));
        for old in worlds.into_iter().skip(MOST_WORLDS)
        {
            // error: allow what cannot be thrown away now is the next time
            let _ = fs::remove_dir_all(old);
        }
        return Ok(());
    }

    pub(super) fn read(&self, place: TilePlace) -> Option<Piece>
    {
        let bytes = fs::read(self.file(place)).ok()?;
        let picture = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg).decode().ok()?.into_rgb8();
        let (width, height) = (usize::try_from(picture.width()).ok()?, usize::try_from(picture.height()).ok()?);
        return Some(Piece { width, height, points: picture.into_raw().as_chunks::<3>().0.to_vec() });
    }

    /// Keep a tile, unless enough are kept.
    pub(super) fn keep(&self, place: TilePlace, piece: &Piece) -> Result<(), AppError>
    {
        if self.saved.read().unwrap_or_else(PoisonError::into_inner).len() >= MOST_TILES
        {
            return Ok(());
        }
        let unwritten = |reason: &dyn std::fmt::Display| return AppError::Usage(format!("a tile of the satellite view was not written: {reason}"));
        let side = |length: usize| return u32::try_from(length).map_err(|reason| return unwritten(&reason));
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, QUALITY)
            .encode(piece.points.as_flattened(), side(piece.width)?, side(piece.height)?, ExtendedColorType::Rgb8)
            .map_err(|reason| return unwritten(&reason))?;
        fs::create_dir_all(&self.folder).map_err(|reason| return unwritten(&reason))?;
        write_bytes_atomic(&self.file(place), &bytes)?;
        self.saved.write().unwrap_or_else(PoisonError::into_inner).insert(place);
        return Ok(());
    }

    /// What stands where, as it was read before.
    pub(super) fn world(&self) -> Option<World>
    {
        return World::from_bytes(&fs::read(self.folder.join(WORLD)).ok()?).ok();
    }

    pub(super) fn keep_world(&self, world: &World)
    {
        if fs::create_dir_all(&self.folder).is_ok()
        {
            // error: allow what is kept only saves time
            let _ = write_bytes_atomic(&self.folder.join(WORLD), &world.to_bytes());
        }
    }
}

#[test]
fn closer_tiles_have_their_own_names_and_old_tiles_keep_theirs()
{
    let tiles = KeptTiles { folder: PathBuf::new(), saved: RwLock::default() };
    let file = |level| return tiles.file(TilePlace { level, column: 2, row: 4 });
    assert_eq!(file(Pyramid::BASE_LEVEL + 1), Path::new("6-2-4.jpg"));
    assert_eq!(file(Pyramid::BASE_LEVEL), Path::new("5-2-4.jpg"));
    assert_eq!(file(Pyramid::BASE_LEVEL - 5), Path::new("0-2-4.jpg"));
    assert_eq!(file(Pyramid::BASE_LEVEL - 6), Path::new("detail1-2-4.jpg"));
    assert_eq!(file(Pyramid::BASE_LEVEL - 8), Path::new("detail3-2-4.jpg"));
    for level in 0..=Pyramid::BASE_LEVEL + 3
    {
        assert_eq!(KeptTiles::place(file(level).to_str().expect("a name")), Some(TilePlace { level, column: 2, row: 4 }));
    }
    assert_eq!(KeptTiles::place("detail4-1-1.jpg"), None);
    assert_eq!(KeptTiles::place("whole"), None);
}

/// A folder this module made, by its name and what is in it.
fn is_a_world(folder: &Path) -> bool
{
    let name = folder.file_name().and_then(|name| return name.to_str()).unwrap_or_default();
    return name.len() == NAME_LETTERS && name.chars().all(|letter| return letter.is_ascii_hexdigit()) && folder.join(WORLD).is_file();
}
