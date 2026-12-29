//! What GTA IV's own files say about its map: the pause-map image, the marks on
//! it, the names of the neighbourhoods, the roads and the marker positions its
//! scripts create.

pub mod activities;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod area_tests;
pub mod areas;
pub mod cab_jobs;
pub mod characters;
pub mod city_places;
pub mod city_things;
mod game_text;
mod item_places;
mod map_icons;
pub mod odd_jobs;
mod pause_map;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod police_car_tests;
pub mod pickups;
pub mod police_cars;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
mod real_data;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::indexing_slicing)]
mod place_tests;
mod script_places;
pub mod script_positions;
pub mod roads;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod road_tests;
mod scripts;
pub mod story_missions;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::indexing_slicing)]
mod tests;
mod world;
mod world_tables;

use crate::archive_cipher::ArchiveCipher;
use crate::{CodecError, FileSource};

pub use item_places::{Choice, ItemPlaces, Span, Told};
pub use map_icons::{MapIcon, icon_sources, map_icons};
pub use pause_map::PauseMap;
pub use scripts::{Edition, Scripts, position_source};
pub use world::{WorldFiles, city_shapes, city_textures, city_world, world_files};

const EXECUTABLE: &str = "GTAIV.exe";
/// The folder whose files replace the base game's at run time.
const OVERLAY_PREFIX: &str = "update/";

/// The path the game reads for `path`: the overlay's copy when there is one.
fn effective_path<S: FileSource>(source: &S, path: &str) -> Result<Option<String>, CodecError>
{
    let overlay = format!("{OVERLAY_PREFIX}{path}");
    if source.file_len(&overlay)?.is_some()
    {
        return Ok(Some(overlay));
    }
    return Ok(source.file_len(path)?.map(|_| path.to_string()));
}

fn cipher<S: FileSource>(source: &S) -> Result<ArchiveCipher, CodecError>
{
    return ArchiveCipher::from_executable(source, EXECUTABLE);
}
