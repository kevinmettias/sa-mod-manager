//! Detecting a running Steam client and refusing `localconfig.vdf` writes while it runs.

use super::{InterceptAction, SteamInterceptRequest, AppError, Command};

/// Why writing `localconfig.vdf` for `action` is refused now, if it is. Steam
/// keeps the file in memory and rewrites it on exit, so a write while it runs
/// is undone; a removal also drops the record of the owner's own options, and
/// the next removal would clear them. A dry run writes nothing, and a file
/// named outright is not Steam's live one.
/// Whether Steam holds `localconfig.vdf` in memory right now.
#[derive(Clone, Copy)]
pub(super) enum SteamRunState
{
    Running,
    Stopped,
}

impl SteamRunState
{
    pub(super) fn is_running(self) -> bool
    {
        return matches!(self, SteamRunState::Running);
    }
}

pub(super) fn steam_config_write_refusal(
    action: InterceptAction,
    steam: SteamRunState,
    request: &SteamInterceptRequest<'_>,
) -> Option<AppError>
{
    // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
    if !steam.is_running() || request.localconfig.is_some() || request.dry_run
    {
        return None;
    }
    let what = if action.is_install()
               {
        "installing"
               }
    else
               {
        "removing"
               };
    return Some(AppError::Usage(format!(
        "Steam is running; close Steam completely before {what} the launch prompt (Steam \
         rewrites localconfig.vdf on exit)"
    )));
}

pub(super) fn is_steam_process_running() -> bool
{
    #[cfg(windows)]
    {
        let Ok(output) = Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .output()
        else {
            return false;
        };
        return String::from_utf8_lossy(&output.stdout)
            .to_ascii_lowercase()
            .contains("\"steam.exe\"");
    }
    #[cfg(not(windows))]
    return {
        return false;
    };
}
