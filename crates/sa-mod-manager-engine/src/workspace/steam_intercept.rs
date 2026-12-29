use crate::prelude::*;

mod app_discovery;
mod wrapper_command;
mod option_record;
mod running_steam;
mod wrapper_rewrite;
mod account_paths;
mod active_account;
mod localconfig_file;
mod launch_option_location;
mod launch_option_edits;

pub(crate) use self::app_discovery::discover_steam_intercept_apps;
pub(crate) use self::wrapper_command::compose_steam_launch_option;
use self::wrapper_command::forward_path;
use self::option_record::{
    InstalledWrapper, SteamInterceptRecord, SteamInterceptRecordApp, read_account_record,
    read_steam_intercept_record, record_installed_wrapper, write_steam_intercept_record,
};
use self::running_steam::{SteamRunState, is_steam_process_running, steam_config_write_refusal};
use self::wrapper_rewrite::{InterceptAction, run_steam_intercept};
pub(crate) use self::account_paths::STEAM_RECORD_PREFIX;
use self::account_paths::{SteamPaths, resolve_steam_paths};
pub(crate) use self::active_account::active_steam_account;
pub use self::localconfig_file::restore_steam_intercept_backup;
use self::localconfig_file::{backup_localconfig, read_localconfig};
use sa_mod_manager_steam::vdf_tokens::{VdfToken, VdfTokenKind, tokenize_vdf};
pub(crate) use self::launch_option_location::current_launch_option;
use self::launch_option_location::locate_launch_option;
use self::launch_option_edits::{apply_edits, launch_option_edit, launch_option_removal_edit};

use std::path::Path;

/// One supported Steam install that the launch prompt can wrap.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamInterceptApp
{
    pub app_id: String,
    pub game_root: String,
    pub display_name: String,
}

/// One app's launch-option state before and after installation.
#[derive(Clone, Debug, Serialize)]
pub struct SteamInterceptTarget
{
    pub app_id: String,
    pub game_root: String,
    pub display_name: String,
    pub current: String,
    pub proposed: String,
    /// It has launch options that the manager did not set, and they were left alone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keeps_own: bool,
}

/// Result shared by `steam intercept install|status|remove`.
#[derive(Clone, Debug, Serialize)]
pub struct SteamInterceptReport
{
    pub localconfig: String,
    pub account: String,
    pub steam_root: String,
    pub shim: String,
    pub manager: String,
    pub steam_running: bool,
    pub dry_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    pub changed: usize,
    pub targets: Vec<SteamInterceptTarget>,
}

/// Inputs for installing or removing the launch-option wrapper.
pub struct SteamInterceptRequest<'a>
{
    pub game_roots: &'a [PathBuf],
    pub shim: &'a Path,
    pub manager: &'a Path,
    pub account: Option<&'a str>,
    pub steam_root: Option<&'a Path>,
    pub localconfig: Option<&'a Path>,
    pub replace: bool,
    /// Pass over a game with launch options of its own instead of stopping at it.
    pub keep_own: bool,
    pub dry_run: bool,
}

/// Install the wrapper for every discovered supported app.
pub fn install_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    return run_steam_intercept(request, InterceptAction::Install);
}

/// Remove the wrapper, restoring each app's recorded previous value.
pub fn remove_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    return run_steam_intercept(request, InterceptAction::Remove);
}

/// Read the current state without writing anything.
pub fn status_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    let paths = resolve_steam_paths(request)?;
    let text = read_localconfig(&paths.localconfig)?;
    let apps = discover_steam_intercept_apps(request.game_roots);
    if apps.is_empty()
    {
        return Err(AppError::Usage(
            "no supported Steam installs found; pass --game <root> or register an install"
                .to_string(),
        ));
    }
    let targets = apps
        .into_iter()
        .map(|app| {
            let current = current_launch_option(&text, &app.app_id).unwrap_or_default();
            return SteamInterceptTarget {
                app_id: app.app_id,
                game_root: app.game_root,
                display_name: app.display_name,
                proposed: String::new(),
                current,
                keeps_own: false,
            };
        })
        .collect();
    return Ok(SteamInterceptReport {
        localconfig: paths.localconfig.display().to_string(),
        account: paths.account,
        steam_root: paths.steam_root.display().to_string(),
        shim: request.shim.display().to_string(),
        manager: request.manager.display().to_string(),
        steam_running: is_steam_process_running(),
        dry_run: request.dry_run,
        backup: None,
        changed: 0,
        targets,
    });
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod restore_tests;

#[cfg(test)]
mod key_case_tests;
