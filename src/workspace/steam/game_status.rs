//! What Steam reports about each registered game install, and its text report.

use crate::prelude::{AppError, Path, PathBuf, Serialize};
use std::fs;
use super::{steam_library_for, find_app_manifest};

/// Steam's state flag 4 means the app still needs an update.
const STEAM_STATE_UPDATE_REQUIRED: u64 = 4;

/// What Steam's own files say about one registered game install. The manager
/// reads these manifests rather than maintaining its own app-id or workshop
/// database: Steam owns that state.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamGameStatus
{
    pub(crate) instance_id: String,
    pub(crate) root: String,
    /// The Steam library root when the install sits under `<library>/steamapps/common`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) library: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) app_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// The `steamapps/common/<folder>` name the install lives under.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) common_folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) state_flags: Option<u64>,
    /// The app manifest's `buildid`; changes when Steam updates the game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) build_id: Option<u64>,
    /// The app manifest's `LastUpdated` unix timestamp; a second update signal
    /// when Steam revalidates without changing the build id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_updated: Option<u64>,
    /// Installed workshop items from Steam's content folder for this app.
    pub(crate) workshop_items: usize,
}

/// Read Steam state for the given game roots. Purely read-only: Steam remains
/// the authoritative owner of installations, app ids and workshop content.
pub(crate) fn collect_steam_status(roots: &[(String, PathBuf)]) -> Vec<SteamGameStatus>
{
    let mut statuses = Vec::new();
    for (instance_id, root) in roots
    {
        let Some(library) = steam_library_for(root) else
        {
            statuses.push(SteamGameStatus {
                instance_id: instance_id.clone(),
                root: root.display().to_string(),
                library: None,
                app_id: None,
                name: None,
                common_folder: None,
                state_flags: None,
                build_id: None,
                last_updated: None,
                workshop_items: 0,
            });
            continue;
        };
        let steamapps = library.root.join("steamapps");
        let manifest = find_app_manifest(&steamapps, &library.install_folder);
        let app_id = manifest.as_ref().map(|(id, _)| id.clone());
        let fields = manifest.map(|(_, fields)| fields).unwrap_or_default();
        let workshop_items = app_id
            .as_deref()
            .map(|app_id| workshop_item_count(&steamapps, app_id))
            .unwrap_or(0);
        statuses.push(SteamGameStatus {
            instance_id: instance_id.clone(),
            root: root.display().to_string(),
            library: Some(library.root.display().to_string()),
            app_id,
            name: fields.get("name").cloned(),
            common_folder: Some(library.install_folder.clone()),
            state_flags: fields
                .get("stateflags")
                .and_then(|value| value.parse::<u64>().ok()),
            build_id: fields.get("buildid").and_then(|value| value.parse::<u64>().ok()),
            last_updated: fields
                .get("lastupdated")
                .and_then(|value| value.parse::<u64>().ok()),
            workshop_items,
        });
    }
    return statuses;
}

/// Installed workshop items: Steam keeps one folder per item under
/// `steamapps/workshop/content/<appid>`.
pub(super) fn workshop_item_count(steamapps: &Path, app_id: &str) -> usize
{
    let content = steamapps.join("workshop").join("content").join(app_id);
    let Ok(entries) = fs::read_dir(content) else
    {
        return 0;
    };
    return entries.flatten().filter(|entry| entry.path().is_dir()).count();
}

/// Format one status row for the text report.
pub(crate) fn steam_status_line(status: &SteamGameStatus) -> String
{
    let Some(library) = &status.library else
    {
        return format!("{}: not inside a Steam library ({})", status.instance_id, status.root);
    };
    let Some(app_id) = &status.app_id else
    {
        return format!(
            "{}: Steam library {} but no app manifest for its common folder",
            status.instance_id, library
        );
    };
    let name = status.name.as_deref().unwrap_or("unnamed app");
    let installed = match status.state_flags
    {
        Some(flags) if flags & STEAM_STATE_UPDATE_REQUIRED != 0 => "installed",
        Some(_) => "not fully installed",
        None => "state unknown",
    };
    return format!(
        "{}: app {app_id} \"{name}\" in {library} ({installed}, {} workshop item(s))",
        status.instance_id, status.workshop_items
    );
}

/// Reserved for callers that need to explain why Steam data is unavailable.
pub(crate) fn no_instances_error() -> AppError
{
    return AppError::Usage(
        "no registered game instances to inspect; run `games --register` first".to_string(),
    );
}

/// Text rendering for `steam status`; the CLI handles only JSON.
pub(crate) fn render_steam_status(statuses: &[SteamGameStatus]) -> String
{
    let mut rows = vec![format!("steam: {} registered install(s)", statuses.len())];
    for status in statuses
    {
        rows.push(format!("  {}", steam_status_line(status)));
    }
    return rows.join("
");
}
