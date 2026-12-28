//! The city as shapes, one part of it for each request.

use sa_mod_manager_volition_codecs::saints_row_2::{city_identity, city_part};
use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::drawing_part_response;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use serde_json::{Value, json};

pub(crate) fn source_identity() -> Value
{
    return json!({ "identity": city_identity(&GameFolder).unwrap_or_else(|reason| refuse(reason)) });
}

pub(crate) fn map_drawing(request: &Value) -> Value
{
    let part = request.get("part").and_then(Value::as_u64).and_then(|part| return usize::try_from(part).ok());
    let city = city_part(&GameFolder, part.unwrap_or_default()).unwrap_or_else(|reason| refuse(reason));
    return drawing_part_response(&city.drawing, city.parts, city.finest);
}
