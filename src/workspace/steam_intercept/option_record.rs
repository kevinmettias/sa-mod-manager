//! The per-account JSON record of the launch options the wrapper replaced.

use std::collections::BTreeMap;
use std::path::Path;
use super::{Serialize, Deserialize, AppError, before_global_state_write, StateWriteKind, write_text_atomic, SteamPaths, fs};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct SteamInterceptRecord
{
    #[serde(default)]
    pub(super) version: u32,
    #[serde(default)]
    pub(super) localconfig: String,
    #[serde(default)]
    pub(super) apps: BTreeMap<String, SteamInterceptRecordApp>,
}

/// What one installed wrapper records about the options it replaced.
pub(super) struct InstalledWrapper
{
    pub(super) manager_owned: bool,
    pub(super) current: String,
    pub(super) had_value: bool,
    pub(super) proposed: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct SteamInterceptRecordApp
{
    #[serde(default)]
    pub(super) previous: String,
    #[serde(default)]
    pub(super) installed: String,
    /// Whether the app had a `LaunchOptions` key before installation. An
    /// originally absent key must be removed, not left as an empty string.
    #[serde(default)]
    pub(super) had_value: bool,
}

/// Record `update` on an app that already has an entry. The owner replacing
/// the wrapper since it was recorded makes their options the ones a removal
/// gives back.
pub(super) fn record_installed_wrapper(entry: &mut SteamInterceptRecordApp, update: InstalledWrapper)
{
    if !update.manager_owned
    {
        entry.previous = update.current;
        entry.had_value = update.had_value;
    }
    entry.installed = update.proposed;
}

pub(super) fn write_steam_intercept_record(
    path: &Path,
    record: &SteamInterceptRecord,
) -> Result<(), AppError>
{
    before_global_state_write("steam-launch-options", StateWriteKind::Routine)?;
    let text = serde_json::to_string_pretty(record)
        .map_err(|err| AppError::Tool(format!("serialize Steam launch-option record: {err}")))?;
    write_text_atomic(path, &text)?;
    return Ok(());
}

/// The account's launch-option record, or the shared one from before records
/// were kept per account when it names this account.
pub(super) fn read_account_record(paths: &SteamPaths) -> Result<SteamInterceptRecord, AppError>
{
    if !paths.record_path.exists()
        && let Some(legacy) = &paths.legacy
    {
        return read_steam_intercept_record(&legacy.record_path);
    }
    return read_steam_intercept_record(&paths.record_path);
}

pub(super) fn read_steam_intercept_record(path: &Path) -> Result<SteamInterceptRecord, AppError>
{
    let Ok(text) = fs::read_to_string(path) else {
        return Ok(SteamInterceptRecord::default());
    };
    return serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!(
            "invalid Steam launch-option record {}: {err}",
            path.display()
        ))
    });
}
