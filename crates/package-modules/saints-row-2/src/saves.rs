//! The `save_recency` operation: which of several saves was written last.

use sa_mod_manager_volition_codecs::saints_row_2::save_name;
use sa_mod_manager_wasm_codec_guest::request::text;
use serde_json::{Value, json};

pub(crate) fn save_recency(request: &Value) -> Value
{
    let name = text(request, "name");
    return json!({
        "is_save_name": save_name::is_save_name(name),
        "key": save_name::written_at(name).map(|(day, time)| return json!([day, time])),
    });
}
