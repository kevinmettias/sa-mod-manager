//! Per-user map calibration pairs, stored under
//! `<game>/.sa-mod-manager/cache/map/calibration.toml`, never in a package.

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

pub(crate) fn load(game_root: &Path) -> Vec<CalibrationPoint>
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
        points.push(CalibrationPoint {
            world: [world_x, world_y],
            pixel: [pixel_u, pixel_v],
        });
    }
    return points;
}

pub(crate) fn store(game_root: &Path, points: &[CalibrationPoint]) -> Result<PathBuf, AppError>
{
    let path = calibration_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from("# User map calibration pairs; per-user, never package data.\n");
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
