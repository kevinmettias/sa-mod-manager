//! The names of the places a navpoint file lists.

use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::request::required_text;
use sa_mod_manager_wasm_codec_guest::volition::read_effective_file;
use serde_json::{Value, json};

/// The file the navpoint codec's identity stands for when none is named.
const DEFAULT_FILE: &str = "cds_sr2_city.cts";

pub(crate) fn source_identity(request: &Value) -> Value
{
    let file = request.get("file").and_then(Value::as_str).unwrap_or(DEFAULT_FILE);
    let bytes = read_effective_file(file);
    return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&bytes) });
}

/// The names of a navpoint file's entries, as checklist ids and names.
pub(crate) fn item_names(request: &Value) -> Value
{
    let file = required_text(request, "file");
    let prefix = required_text(request, "prefix");
    let bytes = read_effective_file(file);
    let items: Vec<Value> =
        sa_mod_manager_volition_codecs::saints_row_2::parse_navpoints(&bytes, prefix)
            .into_iter()
            .map(|navpoint| json!([navpoint.name, navpoint.name]))
            .collect();
    if items.is_empty()
    {
        refuse(format!("`{file}` has no navpoint whose name starts with `{prefix}`"));
    }
    return json!({ "items": items });
}
