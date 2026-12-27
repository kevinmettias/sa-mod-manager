//! The `loader_config` operation: reading and writing ModLoader's settings.

use sa_mod_manager_modloader_ini::LoaderFacts;
use sa_mod_manager_plugin_contract::loader::LOADER;
use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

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

pub(crate) fn handle(request: &Value) -> Value
{
    let action = request_text(request, "action");
    if let Some(answer) = about_the_text(request, action)
    {
        return answer;
    }
    let Some(loader) = LoaderFacts::of_request(request) else
    {
        return json!({ "error": format!("loader_config action `{action}` without `{LOADER}`, what the package declares") });
    };
    return about_the_loader(request, action, &loader);
}

/// The actions the text of a file, or a path, answers alone.
fn about_the_text(request: &Value, action: &str) -> Option<Value>
{
    let answer = match action
    {
        "set_profile" =>
        {
            let text = sa_mod_manager_modloader_ini::set_folder_config_profile(
                request_text(request, "text"),
                request_text(request, "profile"),
            );
            json!({ "text": text })
        }
        "ini_sections" =>
        {
            json!({ "sections": sections_json(sa_mod_manager_modloader_ini::ini_sections(request_text(request, "text"))) })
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
        "load_rules" =>
        {
            let folders = request_strings(request, "folders");
            let profile = request_text(request, "profile");
            let rules = sa_mod_manager_modloader_ini::load_rules(&sa_mod_manager_modloader_ini::LoadRulesQuery {
                ini: request_text(request, "text"),
                profile,
                as_parent: request.get("as_parent").and_then(Value::as_bool).unwrap_or(false),
                folders: &folders,
            });
            json!({
                "excluding": rules.excluding,
                "skipped": rules.skipped,
                "ignoring_entries": rules.ignoring_entries,
                "ignore_files": rules.ignore_files,
                "exclusion_setting": sa_mod_manager_modloader_ini::EXCLUSION_SETTING,
                "include_section": sa_mod_manager_modloader_ini::include_section(profile),
                "ignore_section": sa_mod_manager_modloader_ini::ignore_section(profile),
            })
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
        _ => return None,
    };
    return Some(answer);
}

/// The actions that fall back to what the package declares about its loader.
fn about_the_loader(request: &Value, action: &str, loader: &LoaderFacts) -> Value
{
    return match action
    {
        "active_profile" =>
        {
            let profile = sa_mod_manager_modloader_ini::modloader_active_profile(request_text(request, "text"), loader);
            json!({ "profile": profile })
        }
        "priority_limit" =>
        {
            let limit = sa_mod_manager_modloader_ini::modloader_priority_limit(request_text(request, "text"), loader);
            json!({ "limit": limit })
        }
        "managed_profile_name" =>
        {
            let name = sa_mod_manager_modloader_ini::modloader_managed_profile_name(request_text(request, "profile"), loader);
            json!({ "name": name })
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
                .unwrap_or(loader.priority_limit);
            let rendered = sa_mod_manager_modloader_ini::render_modloader_managed_profile(
                sa_mod_manager_modloader_ini::ModLoaderManagedProfileRender {
                    loader,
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
            json!({ "priorities": priorities_json(sa_mod_manager_modloader_ini::parse_modloader_priorities(request_text(request, "text"), loader)) })
        }
        "parse_priorities_for" =>
        {
            json!({ "priorities": priorities_json(sa_mod_manager_modloader_ini::parse_modloader_priorities_for(
                request_text(request, "text"),
                request_text(request, "profile"),
                loader,
            )) })
        }
        "render_priority_ini" =>
        {
            let existing = request.get("existing").and_then(Value::as_str);
            let priorities = request_priorities(request);
            let limit = request
                .get("limit")
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok())
                .unwrap_or(loader.priority_limit);
            let rendered = sa_mod_manager_modloader_ini::render_modloader_priority_ini(
                existing,
                request_text(request, "profile"),
                limit,
                &priorities,
            );
            json!({ "rendered": rendered })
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
                loader,
            );
            json!({
                "rendered": pruned.rendered,
                "removed_profiles": pruned.removed_profiles,
                "reset_active_profile": pruned.reset_active_profile,
            })
        }
        _ => json!({ "error": format!("unknown loader_config action `{action}`") }),
    };
}
