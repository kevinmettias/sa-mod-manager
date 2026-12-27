//! Where the Steam client is installed: the folders Windows records, then Steam's defaults.

use std::env;
use crate::prelude::PathBuf;
use super::is_same_path;
#[cfg(windows)]
use super::windows_registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, registry_string};

/// Every place a Steam client can be installed, most likely first: the
/// folders Windows records for it, then Steam's default locations. Every
/// caller that looks for the client (its library list, its config, its
/// cloud saves) asks here.
pub(crate) fn steam_client_roots() -> Vec<PathBuf>
{
    return steam_client_roots_from(registry_steam_roots());
}

/// `reported` first (the folders Windows records), then Steam's defaults.
pub(super) fn steam_client_roots_from(reported: Vec<PathBuf>) -> Vec<PathBuf>
{
    let mut roots: Vec<PathBuf> = Vec::new();
    let defaults = ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|base| PathBuf::from(base).join("Steam"));
    for root in reported.into_iter().chain(defaults)
    {
        if !roots.iter().any(|known| is_same_path(known, &root))
        {
            roots.push(root);
        }
    }
    return roots;
}

/// Where Windows records the Steam client: the user's `SteamPath`, then the
/// machine-wide `InstallPath` the installer writes.
#[cfg(windows)]
pub(super) fn registry_steam_roots() -> Vec<PathBuf>
{
    return [
        (HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath"),
    ]
    .into_iter()
    .filter_map(|(hive, key, value)| registry_string(hive, key, value))
    .filter(|path| !path.trim().is_empty())
    .map(|path| {
        let backslashed = path.replace('/', "\\");
        return PathBuf::from(backslashed);
    })
    .collect();
}

#[cfg(not(windows))]
pub(super) fn registry_steam_roots() -> Vec<PathBuf>
{
    return Vec::new();
}
