//! The plugin module of the `openiv-payloads` package: what an OpenIV package writes, read from its
//! `assembly.xml`, and the texts of a new one.

mod assembly_reading;
mod markup;
mod scaffold_texts;
mod xml_entities;
#[cfg(test)]
mod tests;

use sa_mod_manager_wasm_codec_guest::export_plugin;
use sa_mod_manager_wasm_codec_guest::request::{operation, refuse_operation};
use serde_json::{Value, json};

export_plugin!(answer);

/// One file an OpenIV package writes into a game archive, or beside the archives when `archive` is
/// empty.
struct InstallTarget
{
    archive: String,
    destination: String,
    source: String,
}

fn answer(request: &Value) -> Value
{
    if operation(request) != "tool_package"
    {
        return refuse_operation(request);
    }
    return match request.get("action").and_then(Value::as_str)
    {
        Some("read") => assembly_reading::handle(request),
        Some("write") => scaffold_texts::handle(request),
        _ => json!({ "error": "tool_package needs the action `read` or `write`" }),
    };
}
