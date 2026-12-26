//! The `cleo_runtime` operation: CLEO, its scripts and its plugins.

use sa_mod_manager_wasm_codec_guest::answers::path_strings;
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
        "scripts" | "plugins" | "text_key_conflicts" | "diagnostics" | "script_inventory" =>
        {
            let Some(layout) = layout else
            {
                return match action
                {
                    "scripts" | "plugins" => json!({ "paths": [] }),
                    "text_key_conflicts" => json!({ "conflicts": [] }),
                    "diagnostics" => json!({
                        "blacklisted_plugins": [],
                        "fxt_conflicts": [],
                        "script_issues": [],
                    }),
                    _ => json!({ "text": "" }),
                };
            };
            match action
            {
                "scripts" => json!({
                    "paths": path_strings(sa_mod_manager_cleo_runtime::collect_cleo_scripts(Some(&layout))),
                }),
                "plugins" => json!({
                    "paths": path_strings(sa_mod_manager_cleo_runtime::collect_cleo_plugins(Some(&layout))),
                }),
                "text_key_conflicts" => json!({
                    "conflicts": sa_mod_manager_cleo_runtime::collect_text_key_conflicts(Some(&layout)),
                }),
                "diagnostics" => json!({
                    "diagnostics": sa_mod_manager_cleo_runtime::collect_cleo_diagnostics(Some(&layout)),
                }),
                "script_inventory" => json!({
                    "text": sa_mod_manager_cleo_runtime::script_inventory::render_game_script_inventory(
                        &layout.game_root,
                        Some(&layout),
                    ),
                }),
                _ => json!({}),
            }
        }
        "blacklisted_paths" =>
        {
            let plugins: Vec<std::path::PathBuf> = request
                .get("plugins")
                .and_then(Value::as_array)
                .map(|items| {
                    return items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(std::path::PathBuf::from)
                        .collect();
                })
                .unwrap_or_default();
            let paths = sa_mod_manager_cleo_runtime::blacklisted_plugin_paths(
                layout.as_ref(),
                &plugins,
            );
            json!({ "paths": path_strings(paths) })
        }
        "is_cleo_module" | "is_pe_image" =>
        {
            let root = request_text(request, "root");
            let path = request_text(request, "path");
            sa_mod_manager_file_system::sandbox_fs::configure_root(std::path::Path::new(root));
            let path = std::path::Path::new(path);
            if action == "is_cleo_module"
            {
                json!({ "result": sa_mod_manager_cleo_runtime::script_inventory::is_cleo_module(path) })
            }
            else
            {
                json!({ "result": sa_mod_manager_cleo_runtime::script_inventory::is_pe_image(path) })
            }
        }
        _ => json!({ "error": format!("unknown cleo_runtime action `{action}`") }),
    };
}
