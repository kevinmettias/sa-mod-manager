//! The codec module of the `saints-row-3-saves` package.

mod map_picture;

use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation, text};
use serde_json::Value;

const MAP_CODEC: &str = "saints-row-3-saves.vbm-pc";

export_plugin!(answer);

fn answer(request: &Value) -> Value
{
    let codec_id = text(request, "codec_id");
    return match operation(request)
    {
        "map_image" if codec_id == MAP_CODEC => map_picture::map_image(request),
        "source_identity" if codec_id == MAP_CODEC => map_picture::source_identity(request),
        _ => refuse_operation(request),
    };
}
