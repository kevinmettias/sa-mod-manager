//! The city as it stands: what is where, and the shapes and textures of it.

use sa_mod_manager_rage_codecs::gta_iv::{city_shapes, city_textures, city_world, world_files};
use sa_mod_manager_rage_codecs::{CodecError, FileSource};
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::{files_identity, shapes_response, textures_response, world_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::request::{least, names};
use serde_json::{Value, json};

fn or_refuse<T>(read: Result<T, CodecError>) -> T
{
    return read.unwrap_or_else(|reason| refuse(reason));
}

/// The lists count as they are. Of the archives, which take gigabytes, only the lengths do.
pub(crate) fn source_identity() -> Value
{
    let files = or_refuse(world_files(&GameFolder));
    let lengths = files.archives.iter().map(|path| return GameFolder.file_len(path).unwrap_or_else(|reason| refuse(reason)));
    let lengths: Vec<u64> = lengths.flatten().collect();
    return json!({ "identity": format!("{} {lengths:?}", files_identity(&files.lists)) });
}

pub(crate) fn world() -> Value
{
    return world_response(&or_refuse(city_world(&GameFolder)));
}

pub(crate) fn shapes(request: &Value) -> Value
{
    return shapes_response(&or_refuse(city_shapes(&GameFolder, &names(request).unwrap_or_default(), least(request))));
}

pub(crate) fn textures(request: &Value) -> Value
{
    return textures_response(&or_refuse(city_textures(&GameFolder, &names(request).unwrap_or_default())));
}
