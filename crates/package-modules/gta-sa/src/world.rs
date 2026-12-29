//! The world itself: what stands where, and the shapes and textures of it.

use sa_mod_manager_gta_sa_codec::{CodecError, MAIN_ARCHIVE, model_shapes, model_textures, world as read_world, world_sources};
use sa_mod_manager_wasm_codec_guest::answers::{files_identity, shapes_response, textures_response, world_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_range_exact, read_relative_file};
use sa_mod_manager_wasm_codec_guest::request::names;
use serde_json::Value;

/// So many are handed over at once: a model has some kilobytes, and a set of textures some
/// hundred.
const SHAPES_AT_ONCE: usize = 48;
const TEXTURES_AT_ONCE: usize = 12;

/// The first of the names that are asked for.
fn first_names(request: &Value, most: usize) -> Vec<String>
{
    let mut names = names(request).unwrap_or_default();
    names.truncate(most);
    return names;
}

fn archive(offset: u64, length: usize) -> Option<Vec<u8>>
{
    return read_range_exact(MAIN_ARCHIVE, offset, length);
}

fn or_refuse<T>(read: Result<T, CodecError>) -> T
{
    return read.unwrap_or_else(|reason| refuse(reason));
}

/// The archive counts as a whole: any of its files can be a part of the world.
pub(crate) fn source_identity() -> Value
{
    let mut sources = or_refuse(world_sources(&read_relative_file));
    sources.push(MAIN_ARCHIVE.to_string());
    sources.retain(|source| return contained_file_size(source).is_some());
    return files_identity(&sources);
}

pub(crate) fn world() -> Value
{
    return world_response(&or_refuse(read_world(&read_relative_file, &archive)));
}

pub(crate) fn shapes(request: &Value) -> Value
{
    return shapes_response(&or_refuse(model_shapes(&first_names(request, SHAPES_AT_ONCE), &archive)));
}

pub(crate) fn textures(request: &Value) -> Value
{
    return textures_response(&or_refuse(model_textures(&first_names(request, TEXTURES_AT_ONCE), &archive)));
}
