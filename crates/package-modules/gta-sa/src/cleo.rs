//! The `script_runtime` operation: CLEO, its scripts and its plugins.

use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};

fn request_layout(request: &Value) -> Option<sa_mod_manager_cleo_runtime::CleoLayout>
{
    let layout: sa_mod_manager_cleo_runtime::CleoLayout =
        serde_json::from_value(request.get("layout")?.clone()).ok()?;
    sa_mod_manager_file_system::sandbox_fs::configure_root(&layout.game_root);
    return Some(layout);
}

pub(crate) fn cleo_runtime(request: &Value) -> Value
{
    let action = request_text(request, "action");
    let layout = request_layout(request);
    return match action
    {
        "detect" =>
        {
            let runtime = sa_mod_manager_cleo_runtime::detect_cleo_runtime(layout.as_ref());
            let id = match runtime
            {
                sa_mod_manager_cleo_runtime::CleoRuntime::Absent => "absent",
                sa_mod_manager_cleo_runtime::CleoRuntime::Present => "present",
                sa_mod_manager_cleo_runtime::CleoRuntime::Cleo4 => "cleo4",
                sa_mod_manager_cleo_runtime::CleoRuntime::Cleo5 => "cleo5",
            };
            json!({ "runtime": id })
        }
        "legacy" =>
        {
            json!({ "legacy": sa_mod_manager_cleo_runtime::is_legacy_cleo_runtime(layout.as_ref()) })
        }
        "diagnostics" =>
        {
            json!({ "diagnostics": sa_mod_manager_cleo_runtime::collect_cleo_diagnostics(layout.as_ref()) })
        }
        "script_inventory" =>
        {
            let text = layout.as_ref().map_or_else(String::new, |layout| {
                return sa_mod_manager_cleo_runtime::script_inventory::render_game_script_inventory(
                    &layout.game_root,
                    Some(layout),
                );
            });
            json!({ "text": text })
        }
        _ => json!({ "error": format!("unknown script_runtime action `{action}`") }),
    };
}
