//! The `save_metadata` operation: what a save says about itself.

use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};

pub(crate) fn save_metadata(request: &Value) -> Value
{
    let action = request_text(request, "action");
    let path = request_text(request, "path");
    let file = request_text(request, "file");
    let file_name = request_text(request, "file_name");
    let Some(bytes) = read_relative_file(path) else
    {
        return json!({ "error": format!("read save file {file}") });
    };
    return match action
    {
        "inspect_save_file" =>
        {
            match sa_mod_manager_gta_sa_save::inspect_save_file_bytes(&bytes, file, file_name)
            {
                Ok(info) => serde_json::to_value(info).unwrap_or_else(|error| {
                    return json!({ "error": format!("serialize save info: {error}") });
                }),
                Err(error) => json!({ "error": error.to_string() }),
            }
        }
        "inspect_save_metadata" =>
        {
            let metadata = sa_mod_manager_gta_sa_save::inspect_save_metadata_bytes(
                &bytes,
                file,
                file_name,
            );
            json!({ "metadata": metadata })
        }
        _ => json!({ "error": format!("unknown save_metadata action `{action}`") }),
    };
}
