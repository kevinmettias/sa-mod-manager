//! Whether Special K injected into a launch that failed: the evidence a failed run's report names.

use crate::{SteamInstanceNames, collect_special_k_status};
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::{Path, PathBuf};

/// The profile log Special K wrote during the launch, for an install it does
/// not blacklist.
pub fn injected_log(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
    launched_unix: u64,
) -> Option<PathBuf>
{
    let status = collect_special_k_status(special_k_root, instances).ok()?;
    return status
        .instances
        .iter()
        .filter(|instance| instance.blacklist_matches.is_empty())
        .filter_map(|instance| instance.profile.as_deref())
        .map(|profile| special_k_root.join("Profiles").join(profile).join("logs").join("SpecialK.log"))
        .find(|log| is_written_since(log, launched_unix));
}

fn is_written_since(path: &Path, unix: u64) -> bool
{
    return fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .is_some_and(|since_epoch| since_epoch.as_secs() >= unix);
}
