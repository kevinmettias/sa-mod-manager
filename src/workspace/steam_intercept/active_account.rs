//! Choosing the Steam account whose `localconfig.vdf` is edited, from `loginusers.vdf` or the newest userdata folder.

use std::path::Path;
use super::{fs, SystemTime};

/// A Steam id is 17 digits; ten localconfig backups are retained.
pub(super) const STEAM_ID_CHARS: usize = 17;

pub(super) fn active_steam_account(steam_root: &Path) -> Option<String>
{
    let userdata = steam_root.join("userdata");
    let loginusers = steam_root.join("config").join("loginusers.vdf");
    if let Ok(text) = fs::read_to_string(&loginusers)
        && let Some(account) = most_recent_account_from_loginusers(&text)
        && userdata.join(&account).is_dir()
    {
        return Some(account);
    }
    let mut newest: Option<(SystemTime, String)> = None;
    let entries = fs::read_dir(&userdata).ok()?;
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.chars().all(|character| character.is_ascii_digit())
        {
            continue;
        }
        let config = entry.path().join("config").join("localconfig.vdf");
        let Ok(metadata) = fs::metadata(&config) else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        if newest
            .as_ref()
            .map(|(time, _)| modified > *time)
            .unwrap_or(true)
        {
            newest = Some((modified, name));
        }
    }
    return newest.map(|(_, name)| name);
}

pub(super) const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

pub(super) fn most_recent_account_from_loginusers(text: &str) -> Option<String>
{
    let mut candidate: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(steam_id) = quoted_key(trimmed)
            && steam_id.chars().all(|character| character.is_ascii_digit())
            && steam_id.len() >= STEAM_ID_CHARS
        {
            candidate = Some(steam_id.to_string());
        }
        if trimmed.starts_with("\"MostRecent\"")
            && trimmed.contains("\"1\"")
            && let Some(steam_id) = candidate.as_deref()
        {
            let numeric: u64 = steam_id.parse().ok()?;
            if let Some(account_id) = numeric.checked_sub(STEAM_ID64_BASE).filter(|account_id| *account_id > 0)
            {
                return Some(account_id.to_string());
            }
        }
    }
    return None;
}

pub(super) fn quoted_key(line: &str) -> Option<&str>
{
    let rest = line.strip_prefix('"')?;
    let end = rest.find('"')?;
    return Some(&rest[..end]);
}
