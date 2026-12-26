//! The `save_recency` operation: which save the game would load.

use sa_mod_manager_wasm_codec_guest::host_files::read_contained_range;
use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};

pub(crate) fn save_recency(request: &Value) -> Value
{
    let name = request_text(request, "name");
    let is_save = sa_mod_manager_gta_iv_save::is_save_name(name);
    let path = request.get("path").and_then(Value::as_str);
    let key = match path
    {
        Some(path) if is_save =>
        {
            read_contained_range(path, 0, 0x160)
                .and_then(|header| sa_mod_manager_gta_iv_save::recency_key_bytes(&header, name))
        }
        _ => None,
    };
    return json!({
        "is_save_name": is_save,
        "key": key.map(|(timer, date)| json!([timer, date])),
    });
}
