//! The `special_k` operation: Special K's service, profiles and logs.

use sa_mod_manager_wasm_codec_guest::answers::path_strings;
use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};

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

pub(crate) fn special_k(request: &Value) -> Value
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
