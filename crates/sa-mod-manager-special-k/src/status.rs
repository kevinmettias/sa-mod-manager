//! The `sk status` report: Special K's blacklist, whitelist and profile state matched against registered game roots.

use crate::entry_lists::{matching_entries, normalize_path_text, read_entry_list};
use crate::profile_lookup::{profile_folder_names, profile_for_instance};
use crate::{SpecialKError, SteamInstanceNames};
use sa_mod_manager_file_system::sandbox_fs as fs;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Special K's on-disk state relevant to a modded game. Special K owns
/// injection and its own configuration; the manager only reads it and reports
/// whether a game is blacklisted, whitelisted, or has a local profile.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpecialKStatus
{
    pub root: String,
    pub blacklist_entries: usize,
    pub whitelist_entries: usize,
    pub profile_games: Vec<String>,
    pub instances: Vec<SpecialKInstanceStatus>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpecialKInstanceStatus
{
    pub instance_id: String,
    pub root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The profile's `crash.log`, when Special K recorded one. A non-blacklisted
    /// game with a profile is injected; a crash log is the evidence it hurt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crash_log: Option<String>,
    pub blacklist_matches: Vec<String>,
    pub whitelist_matches: Vec<String>,
}

/// Read Special K's blacklist, whitelist and profile folders, then match them
/// against the registered game roots. Purely read-only; no injection change.
pub fn collect_special_k_status(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<SpecialKStatus, SpecialKError>
{
    let global = special_k_root.join("Global");
    if !fs::is_dir(special_k_root)
    {
        return Err(SpecialKError::usage(format!(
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
            if fs::is_file(&path)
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
