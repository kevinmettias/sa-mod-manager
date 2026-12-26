//! Per-user map calibration pairs, stored under
//! `<game>/.sa-mod-manager/cache/map/calibration.toml`, never in a package.
//! A pair names a pixel, so it holds only for a picture of the size it was
//! placed on.

use std::fmt::Write as _;
use crate::prelude::*;
use super::schema::CalibrationPoint;

pub(crate) fn calibration_path(game_root: &Path) -> PathBuf
{
    return game_root
        .join(".sa-mod-manager")
        .join("cache")
        .join("map")
        .join("calibration.toml");
}

/// The pairs placed on a picture of `size`; none when they were placed on one
/// of another size. A file without a size is taken for any picture.
pub(crate) fn load(game_root: &Path, size: [u32; 2]) -> Vec<CalibrationPoint>
{
    let path = calibration_path(game_root);
    let Ok(text) = fs::read_to_string(&path) else
    {
        return Vec::new();
    };
    let Ok(value) = text.parse::<toml::Value>() else
    {
        return Vec::new();
    };
    if value.get("picture").is_some_and(|placed_on| return *placed_on != picture_size(size))
    {
        return Vec::new();
    }
    let Some(pairs) = value.get("pair").and_then(toml::Value::as_array) else
    {
        return Vec::new();
    };
    let mut points = Vec::new();
    for pair in pairs
    {
        let Some(world) = pair.get("world").and_then(toml::Value::as_array) else
        {
            continue;
        };
        let Some(pixel) = pair.get("pixel").and_then(toml::Value::as_array) else
        {
            continue;
        };
        let (Some(world_x), Some(world_y), Some(pixel_u), Some(pixel_v)) = (
            world.first().and_then(number),
            world.get(1).and_then(number),
            pixel.first().and_then(number),
            pixel.get(1).and_then(number),
        ) else
        {
            continue;
        };
        place(&mut points, CalibrationPoint {
            world: [world_x, world_y],
            pixel: [pixel_u, pixel_v],
        });
    }
    return points;
}

/// Add a pair. A place in the world has one pixel, so placing it again moves it.
pub(crate) fn place(points: &mut Vec<CalibrationPoint>, point: CalibrationPoint)
{
    // Both come from the same marker, so the same place has the same bits.
    let place = point.world.map(f64::to_bits);
    points.retain(|placed| return placed.world.map(f64::to_bits) != place);
    points.push(point);
}

fn picture_size([width, height]: [u32; 2]) -> toml::Value
{
    return toml::Value::Array(vec![
        toml::Value::Integer(i64::from(width)),
        toml::Value::Integer(i64::from(height)),
    ]);
}

pub(crate) fn store(
    game_root: &Path,
    size: [u32; 2],
    points: &[CalibrationPoint],
) -> Result<PathBuf, AppError>
{
    let path = calibration_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from("# User map calibration pairs; per-user, never package data.\n");
    let _ = writeln!(text, "picture = {}", picture_size(size));
    for point in points
    {
        let _ = writeln!(
            text,
            "\n[[pair]]\nworld = [{:?}, {:?}]\npixel = [{:?}, {:?}]\n",
            point.world[0], point.world[1], point.pixel[0], point.pixel[1]
        );
    }
    write_bytes_atomic(&path, text.as_bytes())?;
    return Ok(path);
}

pub(crate) fn clear(game_root: &Path) -> Result<(), AppError>
{
    let path = calibration_path(game_root);
    if path.is_file()
    {
        fs::remove_file(&path)?;
    }
    return Ok(());
}

fn number(value: &toml::Value) -> Option<f64>
{
    return value
        .as_float()
        .or_else(|| value.as_integer().map(|integer| return integer as f64));
}
