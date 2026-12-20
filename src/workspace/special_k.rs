//! Adapter over the extracted Special K crate: Steam status rows map to the
//! crate's instance names, and errors map onto the manager's usage error.
//!
//! With the default `special-k` feature the crate provides the inspection and
//! local-wrapper implementation. A generic core build keeps the public types
//! and reports the capability unavailable instead of compiling the crate.

use crate::prelude::{AppError, Path, PathBuf};

#[cfg(feature = "special-k")]
pub(crate) use sa_mod_manager_special_k::{
    SpecialKGameLogs, SpecialKInstanceStatus, SpecialKLogFile, SpecialKStatus,
    SteamInstanceNames,
};

#[cfg(not(feature = "special-k"))]
mod unavailable
{
    use super::{AppError, Path, PathBuf};
    use crate::prelude::Serialize;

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
        pub(crate) profile: Option<String>,
        pub(crate) crash_log: Option<String>,
        pub(crate) blacklist_matches: Vec<String>,
        pub(crate) whitelist_matches: Vec<String>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct SpecialKGameLogs
    {
        pub(crate) instance_id: String,
        pub(crate) profile: String,
        pub(crate) log_folder: String,
        pub(crate) files: Vec<SpecialKLogFile>,
        pub(crate) crash_tail: Vec<String>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct SpecialKLogFile
    {
        pub(crate) name: String,
        pub(crate) bytes: u64,
        pub(crate) modified_unix: u64,
    }

    pub(crate) struct SteamInstanceNames
    {
        pub(crate) instance_id: String,
        pub(crate) root: PathBuf,
        pub(crate) manifest_name: Option<String>,
        pub(crate) common_folder: Option<String>,
    }

    fn unavailable_error() -> AppError
    {
        return AppError::Usage("Special K support is not available in this build".to_string());
    }

    pub(crate) fn default_special_k_roots() -> Vec<PathBuf>
    {
        return Vec::new();
    }

    pub(crate) fn collect_special_k_status(
        _special_k_root: &Path,
        _instances: &[SteamInstanceNames],
    ) -> Result<SpecialKStatus, AppError>
    {
        return Err(unavailable_error());
    }

    pub(crate) fn collect_special_k_logs(
        _special_k_root: &Path,
        _instances: &[SteamInstanceNames],
    ) -> Result<Vec<SpecialKGameLogs>, AppError>
    {
        return Err(unavailable_error());
    }

    pub(crate) fn render_special_k_status(_status: &SpecialKStatus) -> String
    {
        return "Special K support is not available in this build".to_string();
    }

    pub(crate) fn render_special_k_logs(_games: &[SpecialKGameLogs]) -> String
    {
        return "Special K support is not available in this build".to_string();
    }

    pub(crate) fn special_k_session_note(_game_root: &Path, _launched_unix: u64) -> Option<String>
    {
        return None;
    }
}

#[cfg(not(feature = "special-k"))]
pub(crate) use self::unavailable::{
    SpecialKGameLogs, SpecialKInstanceStatus, SpecialKLogFile, SpecialKStatus,
    SteamInstanceNames, collect_special_k_logs, collect_special_k_status,
    default_special_k_roots, render_special_k_logs, render_special_k_status,
    special_k_session_note,
};

#[cfg(feature = "special-k")]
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

#[cfg(feature = "special-k")]
fn ensure_special_k() -> Result<(), AppError>
{
    if !crate::capabilities::compiled_special_k_declared()
    {
        return Err(AppError::Usage(
            "no loaded package enables the compiled Special K support".to_string(),
        ));
    }
    return Ok(());
}

#[cfg(feature = "special-k")]
pub(crate) fn default_special_k_roots() -> Vec<PathBuf>
{
    if !crate::capabilities::compiled_special_k_declared()
    {
        return Vec::new();
    }
    return sa_mod_manager_special_k::default_special_k_roots();
}

#[cfg(feature = "special-k")]
pub(crate) fn collect_special_k_status(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<SpecialKStatus, AppError>
{
    ensure_special_k()?;
    return sa_mod_manager_special_k::collect_special_k_status(special_k_root, instances)
        .map_err(map_error);
}

#[cfg(feature = "special-k")]
pub(crate) fn collect_special_k_logs(
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<Vec<SpecialKGameLogs>, AppError>
{
    ensure_special_k()?;
    return sa_mod_manager_special_k::collect_special_k_logs(special_k_root, instances)
        .map_err(map_error);
}

#[cfg(feature = "special-k")]
pub(crate) fn render_special_k_status(status: &SpecialKStatus) -> String
{
    return sa_mod_manager_special_k::render_special_k_status(status);
}

#[cfg(feature = "special-k")]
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
#[cfg(feature = "special-k")]
pub(crate) fn special_k_session_note(game_root: &Path, launched_unix: u64) -> Option<String>
{
    if !crate::capabilities::compiled_special_k_declared()
    {
        return None;
    }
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
#[cfg(all(test, feature = "special-k"))]
mod text_report
{
    pub(crate) use sa_mod_manager_special_k::special_k_status_line;
}

/// Preserves the module path the session-injection test names.
#[cfg(all(test, feature = "special-k"))]
mod session_injection
{
    pub(crate) use sa_mod_manager_special_k::injected_log;
}

#[cfg(test)]
mod tests;
