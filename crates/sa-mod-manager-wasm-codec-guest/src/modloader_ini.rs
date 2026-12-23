//! Guest JSON operations for the package-declared `modloader_ini` plugin.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn request_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

fn request_strings(request: &Value, key: &str) -> Vec<String>
{
    return request
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
}

fn request_priorities(request: &Value) -> BTreeMap<String, i32>
{
    let mut priorities = BTreeMap::new();
    if let Some(map) = request.get("folder_priorities").and_then(Value::as_object)
    {
        for (folder, priority) in map
        {
            if let Some(value) = priority.as_i64().and_then(|value| i32::try_from(value).ok())
            {
                priorities.insert(folder.clone(), value);
            }
        }
    }
    return priorities;
}

fn priorities_json(priorities: sa_mod_manager_modloader_ini::ModLoaderPriorities) -> Value
{
    return json!({
        "default": priorities.default,
        "by_folder": priorities.by_folder,
    });
}

fn sections_json(sections: Vec<sa_mod_manager_modloader_ini::IniSection>) -> Value
{
    return Value::Array(
        sections
            .into_iter()
            .map(|section| {
                return json!({
                    "name": section.name,
                    "entries": section.entries,
                });
            })
            .collect(),
    );
}

pub(super) fn handle(request: &Value) -> Value
{
    let action = request_text(request, "action");
    return match action
    {
        "active_profile" =>
        {
            let profile = sa_mod_manager_modloader_ini::modloader_active_profile(request_text(request, "text"));
            json!({ "profile": profile })
        }
        "priority_limit" =>
        {
            let limit = sa_mod_manager_modloader_ini::modloader_priority_limit(request_text(request, "text"));
            json!({ "limit": limit })
        }
        "set_profile" =>
        {
            let text = sa_mod_manager_modloader_ini::set_folder_config_profile(
                request_text(request, "text"),
                request_text(request, "profile"),
            );
            json!({ "text": text })
        }
        "set_value" =>
        {
            let text = sa_mod_manager_modloader_ini::set_folder_config_value(
                sa_mod_manager_modloader_ini::FolderConfigEdit {
                    text: request_text(request, "text"),
                    key: request_text(request, "key"),
                    value: request_text(request, "value"),
                },
            );
            json!({ "text": text })
        }
        "ini_sections" =>
        {
            json!({ "sections": sections_json(sa_mod_manager_modloader_ini::ini_sections(request_text(request, "text"))) })
        }
        "ini_value" =>
        {
            let value = sa_mod_manager_modloader_ini::ini_value_in_section(
                sa_mod_manager_modloader_ini::IniLookup {
                    ini: request_text(request, "text"),
                    section: request_text(request, "section"),
                    key: request_text(request, "key"),
                },
            );
            json!({ "value": value })
        }
        "parse_log" =>
        {
            let summary = sa_mod_manager_modloader_ini::parse_modloader_log(request_text(request, "text"));
            json!({
                "summary": {
                    "version": summary.version,
                    "errors": summary.errors,
                    "warnings": summary.warnings,
                    "truncated": summary.truncated,
                }
            })
        }
        "managed_profile_name" =>
        {
            let name = sa_mod_manager_modloader_ini::modloader_managed_profile_name(request_text(request, "profile"));
            json!({ "name": name })
        }
        "managed_parent" =>
        {
            let parent = sa_mod_manager_modloader_ini::modloader_managed_parent(request_text(request, "active"));
            json!({ "parent": parent })
        }
        "render_managed_profile" =>
        {
            let existing = request.get("existing").and_then(Value::as_str);
            let priorities = request_priorities(request);
            let ignore_folders = request_strings(request, "ignore_folders");
            let ignore_files = request_strings(request, "ignore_files");
            let limit = request
                .get("limit")
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok())
                .unwrap_or(100);
            let rendered = sa_mod_manager_modloader_ini::render_modloader_managed_profile(
                sa_mod_manager_modloader_ini::ModLoaderManagedProfileRender {
                    existing,
                    profile: request_text(request, "profile"),
                    parent: request_text(request, "parent"),
                    limit,
                    folder_priorities: &priorities,
                    ignore_folders: &ignore_folders,
                    ignore_files: &ignore_files,
                },
            );
            json!({ "rendered": rendered })
        }
        "parse_priorities" =>
        {
            json!({ "priorities": priorities_json(sa_mod_manager_modloader_ini::parse_modloader_priorities(request_text(request, "text"))) })
        }
        "parse_priorities_for" =>
        {
            json!({ "priorities": priorities_json(sa_mod_manager_modloader_ini::parse_modloader_priorities_for(
                request_text(request, "text"),
                request_text(request, "profile"),
            )) })
        }
        "spread_priority" =>
        {
            let rank = request.get("rank").and_then(Value::as_u64).and_then(|value| usize::try_from(value).ok()).unwrap_or(0);
            let count = request.get("count").and_then(Value::as_u64).and_then(|value| usize::try_from(value).ok()).unwrap_or(0);
            let limit = request.get("limit").and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok()).unwrap_or(100);
            json!({ "value": sa_mod_manager_modloader_ini::spread_priority(rank, count, limit) })
        }
        "render_priority_ini" =>
        {
            let existing = request.get("existing").and_then(Value::as_str);
            let priorities = request_priorities(request);
            let limit = request
                .get("limit")
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok())
                .unwrap_or(100);
            let rendered = sa_mod_manager_modloader_ini::render_modloader_priority_ini(
                existing,
                request_text(request, "profile"),
                limit,
                &priorities,
            );
            json!({ "rendered": rendered })
        }
        "sandbox_folder" =>
        {
            let folder = sa_mod_manager_modloader_ini::sandbox_folder_for(
                request_text(request, "target"),
                &request_strings(request, "loader_words"),
            );
            json!({ "folder": folder })
        }
        "is_reserved_sandbox" =>
        {
            let reserved = sa_mod_manager_modloader_ini::is_reserved_sandbox_folder(request_text(request, "folder"));
            json!({ "reserved": reserved })
        }
        "sandbox_virtual_asset" =>
        {
            let asset = sa_mod_manager_modloader_ini::sandbox_virtual_asset_for(
                request_text(request, "target"),
                &request_strings(request, "loader_words"),
                &request_strings(request, "archive_extensions"),
                &request_strings(request, "streamed_extensions"),
            );
            json!({ "asset": asset })
        }
        "sandbox_folder_from_target" =>
        {
            let folder = sa_mod_manager_modloader_ini::sandbox_folder_from_target_for(
                request_text(request, "target"),
                &request_strings(request, "loader_words"),
            );
            json!({ "folder": folder })
        }
        "solve_folder_order" =>
        {
            let folders: Vec<BTreeSet<String>> = request
                .get("mods_folders")
                .and_then(Value::as_array)
                .map(|groups| {
                    groups
                        .iter()
                        .map(|group| {
                            return group
                                .as_array()
                                .map(|items| {
                                    return items
                                        .iter()
                                        .filter_map(Value::as_str)
                                        .map(str::to_string)
                                        .collect::<BTreeSet<String>>();
                                })
                                .unwrap_or_default();
                        })
                        .collect()
                })
                .unwrap_or_default();
            let constraints: Vec<sa_mod_manager_modloader_ini::PriorityConstraint> = request
                .get("constraints")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|item| {
                            return sa_mod_manager_modloader_ini::PriorityConstraint {
                                id: request_text(item, "id").to_string(),
                                above_contains: request_text(item, "above_contains").to_string(),
                                below_contains: request_text(item, "below_contains").to_string(),
                            };
                        })
                        .collect()
                })
                .unwrap_or_default();
            match sa_mod_manager_modloader_ini::solve_folder_order_with(&folders, &constraints)
            {
                Ok(order) => json!({ "order": order }),
                Err(error) => json!({ "error": error }),
            }
        }
        "prune_stale_profiles" =>
        {
            let live: BTreeSet<String> = request_strings(request, "live_managed_profiles")
                .into_iter()
                .map(|name| return name.to_ascii_lowercase())
                .collect();
            let pruned = sa_mod_manager_modloader_ini::prune_stale_managed_profiles_text(
                request_text(request, "text"),
                &live,
            );
            json!({
                "rendered": pruned.rendered,
                "removed_profiles": pruned.removed_profiles,
                "reset_active_profile": pruned.reset_active_profile,
            })
        }
        _ => json!({ "error": format!("unknown modloader_ini action `{action}`") }),
    };
}
