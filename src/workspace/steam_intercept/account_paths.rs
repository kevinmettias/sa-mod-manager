//! Where one Steam account's `localconfig.vdf`, launch-option record and backups live.

use std::path::Path;
use super::{PathBuf, SteamInterceptRequest, AppError, active_steam_account, env, fs, safe_name, read_steam_intercept_record};

pub(super) struct SteamPaths
{
    pub(super) steam_root: PathBuf,
    pub(super) account: String,
    pub(super) localconfig: PathBuf,
    pub(super) record_path: PathBuf,
    pub(super) backup_dir: PathBuf,
    /// The record and backups from before they were kept per account, when
    /// that shared record names this account's localconfig. Read, never
    /// written.
    pub(super) legacy: Option<LegacySteamState>,
}

pub(super) struct LegacySteamState
{
    pub(super) record_path: PathBuf,
    pub(super) backup_dir: PathBuf,
}

pub(super) fn find_steam_client_root() -> Option<PathBuf>
{
    return super::super::steam::steam_client_roots()
        .into_iter()
        .find(|root| root.join("userdata").is_dir());
}

pub(super) fn resolve_steam_paths(request: &SteamInterceptRequest<'_>) -> Result<SteamPaths, AppError>
{
    if let Some(localconfig) = request.localconfig
    {
        let account = request.account.unwrap_or("local").to_string();
        let root = request
            .steam_root
            .map(Path::to_path_buf)
            .or_else(|| localconfig.parent().and_then(Path::parent).map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let parent = localconfig
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        return Ok(SteamPaths {
            steam_root: root,
            account,
            localconfig: localconfig.to_path_buf(),
            record_path: parent.join("steam-launch-options.json"),
            backup_dir: parent.join("steam-backups"),
            legacy: None,
        });
    }
    let steam_root = request
        .steam_root
        .map(Path::to_path_buf)
        .or_else(find_steam_client_root)
        .ok_or_else(|| AppError::Usage("Steam client folder not found".to_string()))?;
    let account = match request.account
    {
        Some(account) => account.to_string(),
        None => active_steam_account(&steam_root).ok_or_else(|| {
            AppError::Usage(format!(
                "no Steam userdata account found under {}",
                steam_root.display()
            ))
        })?,
    };
    let localconfig = steam_root
        .join("userdata")
        .join(&account)
        .join("config")
        .join("localconfig.vdf");
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("sa-mod-manager");
    fs::create_dir_all(&base)?;
    return Ok(account_steam_paths(steam_root, account, localconfig, &base));
}

/// Per-account launch-option records are named `<prefix><account>.json`.
pub(crate) const STEAM_RECORD_PREFIX: &str = "steam-launch-options-";

/// Where one Steam account's launch-option record and localconfig backups
/// live, under the manager's own folder `base`. Each account has its own
/// localconfig.vdf, so the options recorded for it and the copy a restore puts
/// back must be its own: shared, a restore for one account copied another
/// account's newer localconfig over it.
pub(super) fn account_steam_paths(steam_root: PathBuf, account: String, localconfig: PathBuf, base: &Path) -> SteamPaths
{
    let account_key = safe_name(&account);
    // The record and backups kept before they were per account stay usable
    // for the one account that shared record names.
    let legacy_record = base.join("steam-launch-options.json");
    let legacy = read_steam_intercept_record(&legacy_record)
        .ok()
        .filter(|record| is_same_localconfig(&record.localconfig, &localconfig))
        .map(|_| LegacySteamState {
            record_path: legacy_record,
            backup_dir: base.join("steam-backups"),
        });
    return SteamPaths {
        steam_root,
        account,
        localconfig,
        // Beside the shared record's old name, so global state snapshots
        // keep covering it (see `state_backup::global_paths`).
        record_path: base.join(format!("{STEAM_RECORD_PREFIX}{account_key}.json")),
        backup_dir: base.join("steam-backups").join(account_key),
        legacy,
    };
}

pub(super) fn is_same_localconfig(recorded: &str, localconfig: &Path) -> bool
{
    let normalize = |text: &str| text.replace('\\', "/").to_ascii_lowercase();
    return !recorded.trim().is_empty() && normalize(recorded) == normalize(&localconfig.display().to_string());
}
