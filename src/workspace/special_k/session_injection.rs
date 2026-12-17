//! Whether Special K injected into a launch that failed: the evidence a failed run's report names.

use crate::prelude::{Path, PathBuf};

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
    let steam = super::super::collect_steam_status(&[(String::from("launch"), game_root.to_path_buf())]);
    let instances = super::steam_instance_names(&steam);
    return super::default_special_k_roots()
        .iter()
        .find_map(|root| injected_log(root, &instances, launched_unix).map(|log| (root.clone(), log)))
        .map(|(root, log)| {
            format!(
                "Special K ({}) injected into the game during this launch (its log: {}); its hooks often crash or hang this game: add the game folder to Special K's blacklist ({}) or turn its global injection off, then launch again",
                root.display(),
                log.display(),
                root.join("Global").join("blacklist.ini").display()
            )
        });
}

/// The profile log Special K wrote during the launch, for an install it does
/// not blacklist.
pub(super) fn injected_log(special_k_root: &Path, instances: &[super::SteamInstanceNames], launched_unix: u64) -> Option<PathBuf>
{
    let status = super::collect_special_k_status(special_k_root, instances).ok()?;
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
    return std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .is_some_and(|since_epoch| since_epoch.as_secs() >= unix);
}
