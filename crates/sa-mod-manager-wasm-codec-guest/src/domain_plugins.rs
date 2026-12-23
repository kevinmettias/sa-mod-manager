//! Guest implementations of package-declared game-domain plugin operations.

use serde_json::{Value, json};

use super::{read_contained_range, read_relative_file};

fn request_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

pub(super) fn handle(operation: &str, request: &Value) -> Option<Value>
{
    return match operation
    {
        "readme_compatibility" => Some(readme_compatibility(request)),
        "detect_game_version" => Some(detect_game_version(request)),
        "save_recency" => Some(save_recency(request)),
        "save_metadata" => Some(save_metadata(request)),
        "cleo_runtime" => Some(cleo_runtime(request)),
        "special_k" => Some(special_k(request)),
        _ => None,
    };
}

fn request_layout(request: &Value) -> Option<sa_mod_manager_cleo_runtime::CleoLayout>
{
    let layout: sa_mod_manager_cleo_runtime::CleoLayout =
        serde_json::from_value(request.get("layout")?.clone()).ok()?;
    sa_mod_manager_file_system::sandbox_fs::configure_root(&layout.game_root);
    return Some(layout);
}

fn cleo_runtime(request: &Value) -> Value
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

fn path_strings(paths: Vec<std::path::PathBuf>) -> Vec<String>
{
    return paths
        .into_iter()
        .map(|path| return path.to_string_lossy().replace('\\', "/"))
        .collect();
}

fn special_k_instances(request: &Value) -> Vec<sa_mod_manager_special_k::SteamInstanceNames>
{
    let Some(items) = request.get("instances").and_then(Value::as_array) else
    {
        return Vec::new();
    };
    return items
        .iter()
        .map(|item| {
            return sa_mod_manager_special_k::SteamInstanceNames {
                instance_id: request_text(item, "instance_id").to_string(),
                root: std::path::PathBuf::from(request_text(item, "root").replace('\\', "/")),
                manifest_name: item
                    .get("manifest_name")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                common_folder: item
                    .get("common_folder")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
        })
        .collect();
}

fn special_k_roots(program_files: Option<&str>) -> Vec<std::path::PathBuf>
{
    let mut roots = Vec::new();
    if let Some(program_files) = program_files
    {
        let base = program_files.replace('\\', "/");
        roots.push(std::path::PathBuf::from(format!("{}/Special K", base.trim_end_matches('/'))));
    }
    roots.push(std::path::PathBuf::from("C:/Program Files/Special K"));
    roots.dedup();
    return roots;
}

fn special_k(request: &Value) -> Value
{
    let action = request_text(request, "action");
    if action == "roots"
    {
        let roots = special_k_roots(request.get("program_files").and_then(Value::as_str));
        return json!({ "roots": path_strings(roots) });
    }
    if action == "render_status"
    {
        let status: sa_mod_manager_special_k::SpecialKStatus = match request
            .get("status")
            .cloned()
            .and_then(|value| serde_json::from_value(value).ok())
        {
            Some(status) => status,
            None => return json!({ "error": "invalid Special K status" }),
        };
        return json!({ "text": sa_mod_manager_special_k::render_special_k_status(&status) });
    }
    if action == "render_logs"
    {
        let games: Vec<sa_mod_manager_special_k::SpecialKGameLogs> = match request
            .get("games")
            .cloned()
            .and_then(|value| serde_json::from_value(value).ok())
        {
            Some(games) => games,
            None => return json!({ "error": "invalid Special K logs" }),
        };
        return json!({ "text": sa_mod_manager_special_k::render_special_k_logs(&games) });
    }
    let root_text = request_text(request, "special_k_root").replace('\\', "/");
    let root = std::path::PathBuf::from(root_text);
    let instances = special_k_instances(request);
    if action == "injected_log"
    {
        sa_mod_manager_file_system::sandbox_fs::configure_root(&root);
        let launched = request
            .get("launched_unix")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        return json!({
            "log": sa_mod_manager_special_k::injected_log(&root, &instances, launched)
                .map(|path| return path.to_string_lossy().replace('\\', "/")),
        });
    }
    sa_mod_manager_file_system::sandbox_fs::configure_root(&root);
    return match action
    {
        "status" =>
        {
            match sa_mod_manager_special_k::collect_special_k_status(&root, &instances)
            {
                Ok(status) => serde_json::to_value(status).unwrap_or_else(|error| {
                    return json!({ "error": format!("serialize Special K status: {error}") });
                }),
                Err(error) => json!({ "error": error.to_string() }),
            }
        }
        "logs" =>
        {
            match sa_mod_manager_special_k::collect_special_k_logs(&root, &instances)
            {
                Ok(logs) => serde_json::to_value(logs).unwrap_or_else(|error| {
                    return json!({ "error": format!("serialize Special K logs: {error}") });
                }),
                Err(error) => json!({ "error": error.to_string() }),
            }
        }
        _ => json!({ "error": format!("unknown special_k action `{action}`") }),
    };
}

fn readme_compatibility(request: &Value) -> Value
{
    let adapter = request_text(request, "adapter");
    let name = request_text(request, "name");
    let text = request_text(request, "text");
    let Some(parsed) = sa_mod_manager_gta_sa_readme::compat_from_readme_text(name, text) else
    {
        return json!({ "compatibility": null });
    };
    let range = |statement: sa_mod_manager_gta_sa_readme::ReadmeStatement| {
        return json!({
            "adapter": adapter,
            "variants": statement.variants,
            "label": statement.label,
        });
    };
    return json!({
        "compatibility": {
            "supported": parsed.supported.into_iter().map(range).collect::<Vec<_>>(),
            "unsupported": parsed.unsupported.into_iter().map(range).collect::<Vec<_>>(),
            "mode": "warn",
            "origin": "readme",
            "confidence": parsed.confidence,
            "evidence": parsed.evidence,
            "confirmed": false,
        }
    });
}

fn detect_game_version(request: &Value) -> Value
{
    let path = request_text(request, "path");
    let version = read_relative_file(path)
        .map(|bytes| sa_mod_manager_gta_sa_version::detect_game_version_bytes(&bytes))
        .unwrap_or(sa_mod_manager_gta_sa_version::GameVersion::Unreadable);
    let variant = sa_mod_manager_gta_sa_version::sa_variant(version);
    let id = match version
    {
        sa_mod_manager_gta_sa_version::GameVersion::Us10 => "us10",
        sa_mod_manager_gta_sa_version::GameVersion::Eu10 => "eu10",
        sa_mod_manager_gta_sa_version::GameVersion::Eu11 => "eu11",
        sa_mod_manager_gta_sa_version::GameVersion::Steam => "steam",
        sa_mod_manager_gta_sa_version::GameVersion::Unrecognized => "unrecognized",
        sa_mod_manager_gta_sa_version::GameVersion::Unreadable => "unreadable",
    };
    return json!({
        "version": {
            "id": id,
            "display": version.to_string(),
            "supported": version.is_cleo_supported(),
        },
        "variant": {
            "id": variant.id,
            "numeric": variant.numeric,
            "display": variant.display,
        },
    });
}

fn save_recency(request: &Value) -> Value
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

fn save_metadata(request: &Value) -> Value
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
