//! `map --picture`: the map, or the world seen from above, written to a picture file, in 4K,
//! 8K or another size.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::capabilities::world_map::WorldMapModel;
use crate::capabilities::world_map::drawing::{MapDrawing, placed_on, read_drawing, unread_note};
use crate::prelude::AppError;
use super::super::{print_json_report, usage_error};

/// Where the map is written, and how large.
#[derive(Debug)]
pub(super) struct PictureRequest
{
    output: PathBuf,
    /// The longer side in pixels; the usual one when nobody says it.
    longest: Option<usize>,
    /// The world of the game seen from above, and not its map.
    is_satellite: bool,
}

impl PictureRequest
{
    pub(super) fn new(output: PathBuf, longest: Option<usize>, is_satellite: bool) -> Self
    {
        return Self { output, longest, is_satellite };
    }
}

/// The longer side in pixels, also said as 4k, 8k or 16k.
pub(super) fn side_from(text: &str) -> Result<usize, AppError>
{
    let side = match text.trim().to_ascii_lowercase().as_str()
    {
        "4k" => Some(4096),
        "8k" => Some(8192),
        "16k" => Some(16_384),
        number => number.parse().ok(),
    };
    return side.ok_or_else(|| return usage_error(&format!("--side requires a number of pixels, 4k, 8k or 16k, not `{text}`")));
}

/// The game whose map is written.
pub(super) struct GameFolders<'a>
{
    pub(super) game_root: &'a Path,
    /// Where its files lie as the chosen profile has them.
    pub(super) files_root: &'a Path,
}

/// The shapes that make the map sharp at every size, for a game that has some.
fn drawing_of(model: &WorldMapModel, folders: &GameFolders, size: [u32; 2]) -> Option<Result<MapDrawing, AppError>>
{
    let source = model.layout.drawing.as_ref()?;
    let read = read_drawing(&model.package.id, source, folders.game_root, folders.files_root);
    return Some(read.and_then(|drawing| return placed_on(drawing, source, size)));
}

/// The world lies under the map, so its picture has the shape of the map's own of this size.
fn write_world(model: &WorldMapModel, folders: &GameFolders, request: &PictureRequest, size: [u32; 2]) -> Result<[u32; 2], AppError>
{
    let source = model.layout.satellite.clone().ok_or_else(|| return AppError::Usage("this game has no satellite view".to_string()))?;
    let world = crate::ui::WorldAsked { package: model.package.id.clone(), source, files_root: folders.files_root.to_path_buf(), size };
    // It can take minutes the first time, so every tenth of it is said.
    let said = AtomicU32::new(0);
    let told = |share: f32| {
        // cast: allow a share is between 0 and 1
        let tenths = (share * 10.0) as u32;
        if said.swap(tenths, Ordering::Relaxed) != tenths && tenths > 0
        {
            eprintln!("painting the world: {}%", tenths.saturating_mul(10));
        }
    };
    return crate::ui::write_satellite_picture(&world, folders.game_root, (&request.output, request.longest), &told);
}

pub(super) fn write_picture(model: &WorldMapModel, folders: &GameFolders, request: &PictureRequest, is_json: bool) -> Result<(), AppError>
{
    let Some(image) = &model.image else
    {
        // The notes say why it could not be read, when there is one.
        let reasons = model.notes().join("; ");
        return Err(AppError::Usage(format!("there is no picture of this game's map{}{reasons}", if reasons.is_empty() { "" } else { ": " })));
    };
    let output: &Path = &request.output;
    let [width, height] = if request.is_satellite
    {
        write_world(model, folders, request, [image.width, image.height])?
    }
    else
    {
        let drawing = drawing_of(model, folders, [image.width, image.height]);
        if let Some(Err(reason)) = &drawing
        {
            eprintln!("warning: {}", unread_note(reason));
        }
        crate::ui::write_map_picture(image, drawing.and_then(Result::ok), output, request.longest)?
    };
    if is_json
    {
        return print_json_report(&serde_json::json!({
            "file": crate::reporting::absolute_path(output.to_path_buf()),
            "width": width,
            "height": height,
            "game_width": image.width,
            "game_height": image.height,
        }));
    }
    println!("wrote {} ({width}x{height}; the game's own picture has {}x{})", output.display(), image.width, image.height);
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_side_is_a_number_or_a_usual_size()
    {
        for (text, side) in [("4k", 4096), ("8K", 8192), ("16k", 16_384), ("6000", 6000)]
        {
            assert_eq!(side_from(text).expect(text), side);
        }
        assert!(side_from("large").is_err());
        assert!(side_from("-5").is_err());
    }

    #[test]
    fn a_picture_is_that_of_the_map_unless_the_world_is_asked_for()
    {
        let asked = |more: &[&str]| {
            let arguments = ["--picture", "map.jpg", "--side", "4k"].iter().chain(more).map(|word| return (*word).to_string()).collect();
            let picture = super::super::parse_map_arguments(arguments).expect("understood").picture.expect("a picture");
            return (picture.output, picture.longest, picture.is_satellite);
        };
        assert_eq!(asked(&[]), (PathBuf::from("map.jpg"), Some(4096), false));
        assert_eq!(asked(&["--satellite"]), (PathBuf::from("map.jpg"), Some(4096), true));
    }
}
