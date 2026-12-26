//! Guest JSON operations of the shared doctor plugin: findings about the tools
//! around any game (Steam, Special K) and the installed game version. A game's
//! own checks answer the `diagnose` operation instead.

use sa_mod_manager_game_doctors::findings_json;
use serde_json::{Value, json};

fn request_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

fn request_items<'a>(request: &'a Value, key: &str) -> &'a [Value]
{
    return request
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
}

fn request_strings(request: &Value, key: &str) -> Vec<String>
{
    return request_items(request, key)
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
}

pub(super) fn handle(request: &Value) -> Value
{
    let action = request_text(request, "action");
    return match action
    {
        "game_version" => game_version(request),
        "steam_integration" => steam_integration(request),
        "special_k_integration" => special_k_integration(request),
        "special_k_local" => special_k_local(request),
        _ => json!({ "error": format!("unknown game_doctors action `{action}`") }),
    };
}

fn game_version(request: &Value) -> Value
{
    let incompatible: Vec<sa_mod_manager_game_doctors::IncompatibleModInput<'_>> =
        request_items(request, "incompatible_mods")
            .iter()
            .map(|item| {
                return sa_mod_manager_game_doctors::IncompatibleModInput {
                    id: request_text(item, "id"),
                    reason: request_text(item, "reason"),
                    evidence: item.get("evidence").and_then(Value::as_str),
                    block: item.get("block").and_then(Value::as_bool).unwrap_or(false),
                };
            })
            .collect();
    let input = sa_mod_manager_game_doctors::GameVersionDoctorInput {
        display: request_text(request, "display"),
        variant: request_text(request, "variant"),
        build_id: request.get("build_id").and_then(Value::as_u64),
        evidence: &request_strings(request, "evidence"),
        changed: request.get("changed").and_then(Value::as_bool).unwrap_or(false),
        previous_display: request.get("previous_display").and_then(Value::as_str),
        incompatible_mods: &incompatible,
    };
    return findings_json(sa_mod_manager_game_doctors::collect_game_version_findings(&input));
}

fn steam_integration(request: &Value) -> Value
{
    let input = sa_mod_manager_game_doctors::SteamIntegrationInput {
        library: request.get("library").and_then(Value::as_str),
        app_id: request.get("app_id").and_then(Value::as_str),
        name: request.get("name").and_then(Value::as_str),
        root: request_text(request, "root_value"),
        state_flags: request.get("state_flags").and_then(Value::as_u64),
    };
    return findings_json(sa_mod_manager_game_doctors::steam_integration_findings(&input));
}

fn special_k_integration(request: &Value) -> Value
{
    let instances = request_items(request, "instances");
    let matches: Vec<Vec<String>> = instances
        .iter()
        .map(|item| return request_strings(item, "blacklist_matches"))
        .collect();
    let inputs: Vec<sa_mod_manager_game_doctors::SpecialKInstanceInput<'_>> = instances
        .iter()
        .zip(&matches)
        .map(|(item, matches)| {
            return sa_mod_manager_game_doctors::SpecialKInstanceInput {
                root: request_text(item, "root"),
                profile: item.get("profile").and_then(Value::as_str),
                crash_log: item.get("crash_log").and_then(Value::as_str),
                blacklist_matches: matches,
            };
        })
        .collect();
    return findings_json(sa_mod_manager_game_doctors::special_k_integration_findings(
        request_text(request, "special_k_root"),
        &inputs,
    ));
}

fn special_k_local(request: &Value) -> Value
{
    let input = sa_mod_manager_game_doctors::SpecialKLocalInput {
        environment_root: request.get("environment_root").and_then(Value::as_str),
        proxy: request.get("proxy").and_then(Value::as_str),
    };
    return findings_json(vec![sa_mod_manager_game_doctors::special_k_local_finding(&input)]);
}
