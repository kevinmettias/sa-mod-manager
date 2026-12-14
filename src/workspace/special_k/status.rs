//! The `sk status` report: Special K's blacklist, whitelist and profile state matched against registered game roots.

use crate::prelude::{AppError, Path, Serialize};
use super::{SteamInstanceNames, read_entry_list, profile_folder_names, normalize_path_text, matching_entries, profile_for_instance};

/// Special K's on-disk state relevant to a modded game. Special K owns
/// injection and its own configuration; the manager only reads it and reports
/// whether a game is blacklisted, whitelisted, or has a local profile.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SpecialKStatus
{
    pub(crate) root: String,
    pub(crate) blacklist_entries: usize,
    pub(crate) whitelist_entries: usize,
    pub(crate) profile_games: Vec<String>,
    pub(crate) instances: Vec<SpecialKInstanceStatus>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SpecialKInstanceStatus
{
    pub(crate) instance_id: String,
    pub(crate) root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    /// The profile's `crash.log`, when Special K recorded one. A non-blacklisted
    /// game with a profile is injected; a crash log is the evidence it hurt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) crash_log: Option<String>,
    pub(crate) blacklist_matches: Vec<String>,
    pub(crate) whitelist_matches: Vec<String>,
}

/// Read Special K's blacklist, whitelist and profile folders, then match them
/// against the registered game roots. Purely read-only; no injection change.
pub(crate) fn collect_special_k_status(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<SpecialKStatus, AppError>
{
    let global = special_k_root.join("Global");
    if !special_k_root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "Special K folder not found: {}",
            special_k_root.display()
        )));
    }
    let blacklist = read_entry_list(&global.join("blacklist.ini"));
    let whitelist = read_entry_list(&global.join("whitelist.ini"));
    let profiles = profile_folder_names(&special_k_root.join("Profiles"));
    let mut statuses = Vec::new();
    for instance in instances
    {
        let normalized_root = normalize_path_text(&instance.root.display().to_string());
        let blacklist_matches = matching_entries(&blacklist, &normalized_root);
        let whitelist_matches = matching_entries(&whitelist, &normalized_root);
        let profile = profile_for_instance(instance, &profiles);
        let crash_log = profile.as_ref().and_then(|profile| {
            let path = special_k_root
                .join("Profiles")
                .join(profile)
                .join("logs")
                .join("crash.log");
            if path.is_file()
            {
                return Some(path.display().to_string());
            }
            return None;
        });
        statuses.push(SpecialKInstanceStatus {
            instance_id: instance.instance_id.clone(),
            root: instance.root.display().to_string(),
            profile,
            crash_log,
            blacklist_matches,
            whitelist_matches,
        });
    }
    return Ok(SpecialKStatus {
        root: special_k_root.display().to_string(),
        blacklist_entries: blacklist.len(),
        whitelist_entries: whitelist.len(),
        profile_games: profiles,
        instances: statuses,
    });
}
