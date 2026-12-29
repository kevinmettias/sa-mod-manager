//! The city as it stands: what is where, and the shapes and textures of it.

use sa_mod_manager_volition_codecs::saints_row_2::{city_shapes, city_textures, city_world, world_identity};
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::{shapes_response, textures_response, world_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::request::{least, names};
use serde_json::{Value, json};

fn or_refuse<T>(read: Result<T, String>) -> T
{
    return read.unwrap_or_else(|reason| refuse(reason));
}

pub(crate) fn source_identity() -> Value
{
    return json!({ "identity": or_refuse(world_identity(&GameFolder)) });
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
