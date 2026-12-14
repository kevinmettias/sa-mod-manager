//! The manager-wide state files a global snapshot covers: settings, instance registry and Steam records.

use super::{PathBuf, Path, env, fs, safe_name};

pub(super) fn global_paths() -> Vec<(String, PathBuf)>
{
    let mut paths = Vec::new();
    if let Some(path) = crate::settings::config_file_path()
    {
        paths.push(("config.json".to_string(), path));
    }
    if let Some(path) = super::super::instances::instance_registry_path()
    {
        paths.push(("instances.json".to_string(), path));
    }
    if let Some(base) = global_state_base()
    {
        for name in [
            "steam-launch-options.json",
            "ui-state.json",
            "executables.json",
        ]
        {
            paths.push((name.to_string(), base.join(name)));
        }
        // One Steam launch-option record per account, beside the shared one.
        push_steam_account_records(&base, &mut paths);
    }
    return paths;
}

/// The folder holding the manager's global state files.
pub(super) fn global_state_base() -> Option<PathBuf>
{
    return crate::settings::config_file_path()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .or_else(|| {
            env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|base| base.join("sa-mod-manager"))
        });
}

/// Add each per-account Steam launch-option record beside the shared one.
pub(super) fn push_steam_account_records(base: &Path, paths: &mut Vec<(String, PathBuf)>)
{
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if is_steam_account_record_name(&name)
        {
            paths.push((name, entry.path()));
        }
    }
}

/// A per-account Steam launch-option record's file name. A snapshot of one
/// is restorable even after the account's current record is gone.
pub(super) fn is_steam_account_record_name(name: &str) -> bool
{
    return name
        .strip_prefix(super::super::steam_intercept::STEAM_RECORD_PREFIX)
        .and_then(|rest| rest.strip_suffix(".json"))
        .is_some_and(|account| !account.is_empty() && account == safe_name(account));
}
