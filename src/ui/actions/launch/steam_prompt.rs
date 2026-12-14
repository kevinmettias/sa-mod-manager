//! Installing, removing and checking the Steam launch prompt that intercepts the game's Steam launch.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{SteamInterceptRequest, install_steam_intercept, remove_steam_intercept, status_steam_intercept, PathBuf, AppError};

impl SanAndreasModUi
{
    pub(in crate::ui) fn install_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: false,
        };
        match install_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "Steam prompt installed for {} supported app(s); {} changed{}",
                    report.targets.len(),
                    report.changed,
                    report
                        .backup
                        .as_deref()
                        .map(|backup| format!("; backup {backup}"))
                        .unwrap_or_default()
                ));
                self.status =
                    "Steam launch prompt installed for all supported Steam games".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui) fn remove_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: false,
        };
        match remove_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "Steam prompt removed for {} supported app(s); {} restored",
                    report.targets.len(),
                    report.changed
                ));
                self.status = "Steam launch prompt removed".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui) fn check_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: true,
        };
        match status_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "{} supported app(s); Steam {}; {} already wrapped",
                    report.targets.len(),
                    if report.steam_running { "is running" } else { "is closed" },
                    report
                        .targets
                        .iter()
                        .filter(|target| target.current.contains("sa-mod-manager-shim"))
                        .count()
                ));
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui::actions) fn steam_intercept_request() -> Result<(PathBuf, PathBuf), AppError>
    {
        let manager = std::env::current_exe()?;
        let shim = manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"));
        return Ok((manager, shim));
    }

}
