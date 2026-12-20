//! Adapter over the extracted Special K crate: Steam status rows map to the
//! crate's instance names, and errors map onto the manager's usage error.

use crate::prelude::{AppError, Path, PathBuf};

pub(crate) use sa_mod_manager_special_k::{
    SpecialKGameLogs, SpecialKInstanceStatus, SpecialKLogFile, SpecialKStatus,
    SteamInstanceNames,
};

fn map_error(error: sa_mod_manager_special_k::SpecialKError) -> AppError
{
    return AppError::Usage(error.to_string());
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

/// The default Special K installation folders to probe when no root is given.
pub(crate) fn default_special_k_roots() -> Vec<PathBuf>
{
    return sa_mod_manager_special_k::default_special_k_roots();
}

pub(crate) fn collect_special_k_status(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<SpecialKStatus, AppError>
{
    return sa_mod_manager_special_k::collect_special_k_status(special_k_root, instances)
        .map_err(map_error);
}

pub(crate) fn collect_special_k_logs(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<Vec<SpecialKGameLogs>, AppError>
{
    return sa_mod_manager_special_k::collect_special_k_logs(special_k_root, instances)
        .map_err(map_error);
}

pub(crate) fn render_special_k_status(status: &SpecialKStatus) -> String
{
    return sa_mod_manager_special_k::render_special_k_status(status);
}

pub(crate) fn render_special_k_logs(games: &[SpecialKGameLogs]) -> String
{
    return sa_mod_manager_special_k::render_special_k_logs(games);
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
    return default_special_k_roots()
        .iter()
        .find_map(|root| {
            sa_mod_manager_special_k::injected_log(root, &instances, launched_unix)
                .map(|log| (root.clone(), log))
        })
        .map(|(root, log)| {
            format!(
                "Special K ({}) injected into the game during this launch (its log: {}); its hooks often crash or hang this game: add the game folder to Special K's blacklist ({}) or turn its global injection off, then launch again",
                root.display(),
                log.display(),
                root.join("Global").join("blacklist.ini").display()
            )
        });
}

/// Preserves the module path the classification test names.
mod text_report
{
    pub(crate) use sa_mod_manager_special_k::special_k_status_line;
}

/// Preserves the module path the session-injection test names.
mod session_injection
{
    pub(crate) use sa_mod_manager_special_k::injected_log;
}

#[cfg(test)]
mod tests;
