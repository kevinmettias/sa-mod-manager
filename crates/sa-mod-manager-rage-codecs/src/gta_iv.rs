//! What GTA IV's own files say about its map: the pause-map image and the
//! marker positions its scripts create.

mod pause_map;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
mod real_data;
mod script_positions;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::indexing_slicing)]
mod tests;

use crate::archive_cipher::ArchiveCipher;
use crate::{CodecError, FileSource};

pub use pause_map::PauseMap;
pub use script_positions::{
    most_wanted_positions, pigeon_positions, position_source, stunt_jump_positions,
};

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
