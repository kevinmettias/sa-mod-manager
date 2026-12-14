use crate::prelude::*;

mod app_discovery;
mod wrapper_command;
mod option_record;
mod running_steam;
mod wrapper_rewrite;
mod account_paths;
mod active_account;
mod localconfig_file;
mod vdf_tokens;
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
use self::active_account::active_steam_account;
pub(crate) use self::localconfig_file::restore_steam_intercept_backup;
use self::localconfig_file::{backup_localconfig, read_localconfig};
use self::vdf_tokens::{VdfToken, VdfTokenKind, tokenize_vdf};
pub(crate) use self::launch_option_location::current_launch_option;
use self::launch_option_location::locate_launch_option;
use self::launch_option_edits::{apply_edits, launch_option_edit, launch_option_removal_edit};

use std::path::Path;

/// One supported Steam install that the launch prompt can wrap.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamInterceptApp
{
    pub(crate) app_id: String,
    pub(crate) game_root: String,
    pub(crate) display_name: String,
}

/// One app's launch-option state before and after installation.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamInterceptTarget
{
    pub(crate) app_id: String,
    pub(crate) game_root: String,
    pub(crate) display_name: String,
    pub(crate) current: String,
    pub(crate) proposed: String,
}

/// Result shared by `steam intercept install|status|remove`.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamInterceptReport
{
    pub(crate) localconfig: String,
    pub(crate) account: String,
    pub(crate) steam_root: String,
    pub(crate) shim: String,
    pub(crate) manager: String,
    pub(crate) steam_running: bool,
    pub(crate) dry_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup: Option<String>,
    pub(crate) changed: usize,
    pub(crate) targets: Vec<SteamInterceptTarget>,
}

/// Inputs for installing or removing the launch-option wrapper.
pub(crate) struct SteamInterceptRequest<'a>
{
    pub(crate) game_roots: &'a [PathBuf],
    pub(crate) shim: &'a Path,
    pub(crate) manager: &'a Path,
    pub(crate) account: Option<&'a str>,
    pub(crate) steam_root: Option<&'a Path>,
    pub(crate) localconfig: Option<&'a Path>,
    pub(crate) replace: bool,
    pub(crate) dry_run: bool,
}

/// Install the wrapper for every discovered supported app.
pub(crate) fn install_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    return run_steam_intercept(request, InterceptAction::Install);
}

/// Remove the wrapper, restoring each app's recorded previous value.
pub(crate) fn remove_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    return run_steam_intercept(request, InterceptAction::Remove);
}

/// Read the current state without writing anything.
pub(crate) fn status_steam_intercept(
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
