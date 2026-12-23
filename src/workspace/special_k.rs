//! Package-plugin facade for Special K status, logs and launch-session notes.
//!
//! The package declares the `special_k` plugin operation; this module validates
//! and deserializes its JSON responses.

use crate::prelude::{AppError, Path, PathBuf};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SpecialKStatus
{
    pub(crate) root: String,
    pub(crate) blacklist_entries: usize,
    pub(crate) whitelist_entries: usize,
    pub(crate) profile_games: Vec<String>,
    pub(crate) instances: Vec<SpecialKInstanceStatus>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SpecialKInstanceStatus
{
    pub(crate) instance_id: String,
    pub(crate) root: String,
    pub(crate) profile: Option<String>,
    pub(crate) crash_log: Option<String>,
    pub(crate) blacklist_matches: Vec<String>,
    pub(crate) whitelist_matches: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SpecialKGameLogs
{
    pub(crate) instance_id: String,
    pub(crate) profile: String,
    pub(crate) log_folder: String,
    pub(crate) files: Vec<SpecialKLogFile>,
    pub(crate) crash_tail: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SpecialKLogFile
{
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) modified_unix: u64,
}

#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct SteamInstanceNames
{
    pub(crate) instance_id: String,
    pub(crate) root: PathBuf,
    pub(crate) manifest_name: Option<String>,
    pub(crate) common_folder: Option<String>,
}

fn instances_payload(instances: &[SteamInstanceNames]) -> serde_json::Value
{
    return serde_json::Value::Array(
        instances
            .iter()
            .map(|instance| {
                return serde_json::json!({
                    "instance_id": instance.instance_id,
                    "root": instance.root.to_string_lossy().to_string(),
                    "manifest_name": instance.manifest_name,
                    "common_folder": instance.common_folder,
                });
            })
            .collect(),
    );
}

fn slash_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

fn special_k_plugin_path(
    payload: &serde_json::Value,
    install_root: &Path,
) -> Result<serde_json::Value, AppError>
{
    let Some(plugin) = crate::capabilities::global_plugin_for_operation(
        crate::capabilities::PluginOperation::SpecialK.id(),
    )?
    else
    {
        return Err(AppError::Usage(
            "no loaded package enables the Special K plugin".to_string(),
        ));
    };
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        &plugin,
        install_root,
        crate::capabilities::PluginOperation::SpecialK.id(),
        payload,
    )?;
    if let Some(error) = response.get("error").and_then(serde_json::Value::as_str)
    {
        return Err(AppError::Usage(error.to_string()));
    }
    return Ok(response);
}

/// Build the profile-matching names for Special K from Steam status rows. One
/// owner for the mapping keeps doctor, the support bundle and the CLI report
/// agreeing on how a game is named.
pub(crate) fn steam_instance_names(
    statuses: &[super::steam::SteamGameStatus],
) -> Vec<SteamInstanceNames>
{
    return statuses
        .iter()
        .map(|status| SteamInstanceNames {
            instance_id: status.instance_id.clone(),
            root: PathBuf::from(&status.root),
            manifest_name: status.name.clone(),
            common_folder: status.common_folder.clone(),
        })
        .collect();
}

pub(crate) fn default_special_k_roots() -> Vec<PathBuf>
{
    let program_files = std::env::var_os("ProgramFiles")
        .map(|value| return value.to_string_lossy().to_string());
    let payload = serde_json::json!({
        "action": "roots",
        "program_files": program_files,
    });
    let Ok(response) = special_k_plugin_path(&payload, Path::new(".")) else
    {
        return Vec::new();
    };
    return response
        .get("roots")
        .and_then(serde_json::Value::as_array)
        .map(|roots| {
            roots
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
}

pub(crate) fn collect_special_k_status(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<SpecialKStatus, AppError>
{
    let payload = serde_json::json!({
        "action": "status",
        "special_k_root": slash_path(special_k_root),
        "instances": instances_payload(instances),
    });
    let response = special_k_plugin_path(&payload, special_k_root)?;
    return serde_json::from_value(response)
        .map_err(|err| return AppError::Usage(format!("Special K plugin returned invalid status: {err}")));
}

pub(crate) fn collect_special_k_logs(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<Vec<SpecialKGameLogs>, AppError>
{
    let payload = serde_json::json!({
        "action": "logs",
        "special_k_root": slash_path(special_k_root),
        "instances": instances_payload(instances),
    });
    let response = special_k_plugin_path(&payload, special_k_root)?;
    return serde_json::from_value(response)
        .map_err(|err| return AppError::Usage(format!("Special K plugin returned invalid logs: {err}")));
}

pub(crate) fn render_special_k_status(status: &SpecialKStatus) -> String
{
    let payload = serde_json::json!({
        "action": "render_status",
        "status": status,
    });
    let Ok(response) = special_k_plugin_path(&payload, Path::new(".")) else
    {
        return "Special K support is not available in this build".to_string();
    };
    return response
        .get("text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Special K support is not available in this build")
        .to_string();
}

pub(crate) fn render_special_k_logs(games: &[SpecialKGameLogs]) -> String
{
    let payload = serde_json::json!({
        "action": "render_logs",
        "games": games,
    });
    let Ok(response) = special_k_plugin_path(&payload, Path::new(".")) else
    {
        return "Special K support is not available in this build".to_string();
    };
    return response
        .get("text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Special K support is not available in this build")
        .to_string();
}

fn special_k_injected_log(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
    launched_unix: u64,
) -> Option<PathBuf>
{
    let payload = serde_json::json!({
        "action": "injected_log",
        "special_k_root": slash_path(special_k_root),
        "instances": instances_payload(instances),
        "launched_unix": launched_unix,
    });
    let response = special_k_plugin_path(&payload, special_k_root).ok()?;
    return response
        .get("log")
        .and_then(serde_json::Value::as_str)
        .map(PathBuf::from);
}

#[cfg(test)]
pub(crate) fn injected_log(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
    launched_unix: u64,
) -> Option<PathBuf>
{
    return special_k_injected_log(special_k_root, instances, launched_unix);
}

#[cfg(test)]
pub(crate) fn special_k_status_line(status: &SpecialKInstanceStatus) -> String
{
    let profile = status
        .profile
        .as_deref()
        .map(|profile| format!("profile: {profile}"))
        .unwrap_or_else(|| "no local profile".to_string());
    let blocked = if status.blacklist_matches.is_empty()
    {
        String::new()
    }
    else
    {
        format!(" BLACKLISTED by {}", status.blacklist_matches.join(", "))
    };
    let allowed = if status.whitelist_matches.is_empty()
    {
        String::new()
    }
    else
    {
        format!(" whitelisted by {}", status.whitelist_matches.join(", "))
    };
    let crashed = if status.crash_log.is_some()
    {
        " CRASH LOG"
    }
    else
    {
        ""
    };
    return format!("{}: {profile}{blocked}{allowed}{crashed}", status.instance_id);
}

/// A note for a launch that ended in a crash or a hang when Special K's
/// global injection reached the game during it: Special K wrote its profile's
/// `SpecialK.log` at or after `launched_unix` and does not blacklist the
/// install. Special K hooks the game's renderer and input from outside every
/// profile, so neither a run nor a cleanup changes it, and its hooks are a
/// frequent cause of exactly such failures; without the note the report only
/// shows the game's exit code. `None` when Special K is absent, blacklists the
/// game, or did not run in the session.
pub(crate) fn special_k_session_note(game_root: &Path, launched_unix: u64) -> Option<String>
{
    let steam = super::collect_steam_status(&[(String::from("launch"), game_root.to_path_buf())]);
    let instances = steam_instance_names(&steam);
    for root in default_special_k_roots()
    {
        let Some(log) = special_k_injected_log(&root, &instances, launched_unix) else
        {
            continue;
        };
        return Some(format!(
            "Special K ({}) injected into the game during this launch (its log: {}); its hooks often crash or hang this game: add the game folder to Special K's blacklist ({}) or turn its global injection off, then launch again",
            root.display(),
            log.display(),
            root.join("Global").join("blacklist.ini").display()
        ));
    }
    return None;
}

#[cfg(test)]
mod tests;
