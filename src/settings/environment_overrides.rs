//! Settings overrides read from `SA_MOD_MANAGER_*` environment variables.

use super::{PathBuf, SaveBackupMode, env};

pub(super) struct EnvironmentOverrides
{
    pub(super) game_root: Option<PathBuf>,
    pub(super) mod_roots: Option<Vec<PathBuf>>,
    pub(super) package_roots: Option<Vec<PathBuf>>,
    pub(super) seven_zip: Option<PathBuf>,
    pub(super) save: EnvironmentSaveDefaults,
    pub(super) dependency_catalog: Option<PathBuf>,
    pub(super) compatibility_rules: Option<PathBuf>,
    pub(super) launcher: Option<String>,
}

/// Save-policy overrides read from `SA_MOD_MANAGER_SAVE_*` environment variables.
pub(super) struct EnvironmentSaveDefaults
{
    pub(super) root: Option<PathBuf>,
    pub(super) backup_mode: Option<SaveBackupMode>,
    pub(super) backup_dir: Option<PathBuf>,
    pub(super) retention: Option<usize>,
}

pub(super) fn environment_overrides() -> EnvironmentOverrides
{
    return EnvironmentOverrides {
        game_root: environment_variable_nonempty("SA_MOD_MANAGER_GAME_ROOT").map(PathBuf::from),
        mod_roots: environment_mod_roots(),
        package_roots: environment_package_roots(),
        seven_zip: environment_variable_nonempty("SA_MOD_MANAGER_7Z").map(PathBuf::from),
        save: EnvironmentSaveDefaults {
            root: environment_variable_nonempty("SA_MOD_MANAGER_SAVE_ROOT")
                .map(PathBuf::from),
            backup_mode: environment_variable_nonempty("SA_MOD_MANAGER_SAVE_BACKUP")
                .and_then(|value| SaveBackupMode::from_name(&value)),
            backup_dir: environment_variable_nonempty("SA_MOD_MANAGER_SAVE_BACKUP_DIR")
                .map(PathBuf::from),
            retention: environment_variable_nonempty("SA_MOD_MANAGER_SAVE_RETENTION")
                .and_then(|value| value.parse::<usize>().ok()),
        },
        dependency_catalog: environment_variable_nonempty("SA_MOD_MANAGER_DEPENDENCIES")
            .map(PathBuf::from),
        compatibility_rules: environment_variable_nonempty("SA_MOD_MANAGER_COMPAT_RULES")
            .map(PathBuf::from),
        launcher: environment_variable_nonempty("SA_MOD_MANAGER_LAUNCHER"),
    };
}

pub(super) fn environment_variable_nonempty(key: &str) -> Option<String>
{
    return match env::var(key)
    {
        Ok(value) if !value.trim().is_empty() => Some(value),
        _ => None,
    };
}

pub(super) fn environment_mod_roots() -> Option<Vec<PathBuf>>
{
    let value = env::var_os("SA_MOD_MANAGER_MOD_ROOTS")?;
    let roots: Vec<PathBuf> = env::split_paths(&value)
        .filter(|path| !path.as_os_str().is_empty())
        .collect();
    if roots.is_empty()
    {
        return None;
    }
    return Some(roots);
}

pub(crate) fn environment_package_roots() -> Option<Vec<PathBuf>>
{
    let value = env::var_os("SA_MOD_MANAGER_PACKAGE_ROOTS")?;
    let roots: Vec<PathBuf> = env::split_paths(&value)
        .filter(|path| !path.as_os_str().is_empty())
        .collect();
    if roots.is_empty()
    {
        return None;
    }
    return Some(roots);
}
