//! The markers the user placed by hand: pairs of a place in the world and a pixel
//! of the map picture. They are kept beside the pins, in the manager's folder of
//! the game, and never in a package. A pixel is another place on another picture,
//! so each pair names the size of its own, and all of them stay.

use crate::prelude::*;
use sa_mod_manager_foundation::state::{MAX_CONTROL_FILE_BYTES, read_capped};
use super::schema::CalibrationPoint;

const CALIBRATION_FILE: &str = "calibration.toml";

pub fn calibration_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("map").join(CALIBRATION_FILE);
}

/// Where the pairs were kept before: a cache, which no backup of the state has.
fn cached_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("cache").join("map").join(CALIBRATION_FILE);
}

#[derive(Default, Deserialize, Serialize)]
struct KeptPairs
{
    /// The picture of all pairs, as files were written that knew only one.
    #[serde(default, skip_serializing)]
    picture: Option<[u32; 2]>,
    #[serde(default, rename = "pair")]
    pairs: Vec<KeptPair>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
struct KeptPair
{
    /// The size of the picture it was placed on. Without one it is taken for any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<[u32; 2]>,
    world: [f64; 2],
    pixel: [f64; 2],
}

/// The file that has the pairs. One that is still in the cache moves to its new
/// place, and is read where it lies when it cannot.
fn kept_file(game_root: &Path) -> PathBuf
{
    let (path, cached) = (calibration_path(game_root), cached_path(game_root));
    if path.exists() || !cached.is_file()
    {
        return path;
    }
    let folder = path.parent().map_or(Ok(()), |folder| return fs::create_dir_all(folder));
    let moved = folder.and_then(|()| return fs::rename(&cached, &path));
    // Another window may have moved it in the meantime.
    return if moved.is_ok() || path.exists() { path } else { cached };
}

/// Every pair of the game, whatever its picture; none when none was placed yet.
fn read_all(game_root: &Path) -> Result<Vec<KeptPair>, AppError>
{
    let path = kept_file(game_root);
    if !path.exists()
    {
        return Ok(Vec::new());
    }
    let unread = |reason: String| return AppError::Tool(format!("{} cannot be read: {reason}", path.display()));
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES).map_err(|err| return unread(err.to_string()))?;
    let kept: KeptPairs = toml::from_str(&text).map_err(|err| return unread(err.to_string()))?;
    if kept.pairs.iter().any(|pair| return pair.world.iter().chain(&pair.pixel).any(|number| return !number.is_finite()))
    {
        return Err(unread("a pair has a place that is no number".to_string()));
    }
    return Ok(kept.pairs.into_iter().map(|pair| return KeptPair { picture: pair.picture.or(kept.picture), ..pair }).collect());
}

/// The pairs placed on a picture of `size`. A file that is damaged is an error
/// that says so.
pub fn placed_on(game_root: &Path, size: [u32; 2]) -> Result<Vec<CalibrationPoint>, AppError>
{
    let mut points = Vec::new();
    for pair in read_all(game_root)?.into_iter().filter(|pair| return pair.picture.is_none_or(|picture| return picture == size))
    {
        place(&mut points, CalibrationPoint { world: pair.world, pixel: pair.pixel });
    }
    return Ok(points);
}

/// The same for where the reason is told elsewhere: a damaged file gives none, and
/// [`store`] refuses to write over it.
pub fn load(game_root: &Path, size: [u32; 2]) -> Vec<CalibrationPoint>
{
    return placed_on(game_root, size).unwrap_or_default();
}

/// Add a pair. A place in the world has one pixel, so placing it again moves it.
pub fn place(points: &mut Vec<CalibrationPoint>, point: CalibrationPoint)
{
    // Both come from the same marker, so the same place has the same bits.
    let place = point.world.map(f64::to_bits);
    points.retain(|placed| return placed.world.map(f64::to_bits) != place);
    points.push(point);
}

/// Keep these as the pairs of a picture of `size`. Those of other pictures stay,
/// and nothing is written over a file that cannot be read.
pub fn store(
    game_root: &Path,
    size: [u32; 2],
    points: &[CalibrationPoint],
) -> Result<PathBuf, AppError>
{
    let mut pairs = read_all(game_root)?;
    pairs.retain(|pair| return pair.picture.is_some_and(|picture| return picture != size));
    pairs.extend(points.iter().map(|point| return KeptPair { picture: Some(size), world: point.world, pixel: point.pixel }));
    let path = calibration_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = toml::to_string(&KeptPairs { picture: None, pairs })
        .map_err(|err| return AppError::Tool(format!("write {}: {err}", path.display())))?;
    write_bytes_atomic(&path, format!("# Markers you placed on the map by hand, each with the size of its picture.\n\n{text}").as_bytes())?;
    return Ok(path);
}

/// Forget the pairs of a picture of `size`, and leave those of the others.
pub fn forget(game_root: &Path, size: [u32; 2]) -> Result<(), AppError>
{
    if read_all(game_root)?.iter().any(|pair| return pair.picture.is_some_and(|picture| return picture != size))
    {
        return store(game_root, size, &[]).map(drop);
    }
    return clear(game_root);
}

/// Forget every pair of the game.
fn clear(game_root: &Path) -> Result<(), AppError>
{
    for path in [calibration_path(game_root), cached_path(game_root)]
    {
        if path.is_file()
        {
            fs::remove_file(&path)?;
        }
    }
    return Ok(());
}
