
struct EnvironmentOverrides
{
    game_root: Option<PathBuf>,
    mod_roots: Option<Vec<PathBuf>>,
    seven_zip: Option<PathBuf>,
    save: EnvironmentSaveDefaults,
    dependency_catalog: Option<PathBuf>,
    compatibility_rules: Option<PathBuf>,
    launcher: Option<String>,
}

/// Save-policy overrides read from `SA_MOD_MANAGER_SAVE_*` environment variables.
struct EnvironmentSaveDefaults
{
    root: Option<PathBuf>,
    backup_mode: Option<SaveBackupMode>,
    backup_dir: Option<PathBuf>,
    retention: Option<usize>,
}
