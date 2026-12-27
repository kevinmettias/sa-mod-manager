//! Writing a documented example config that round-trips with the reader.

use super::{PathBuf, AppError, config_file_path, before_global_state_write, StateWriteKind, fs, SettingsFile, default_game_root, DEFAULT_README_AUTO_CONFIDENCE, DEFAULT_README_REVIEW_CONFIDENCE, DEFAULT_PENDING_RUN_WATCH_SECS, DEFAULT_MODLOADER_ORDER_PREFIX, ComponentRuleFile, ContextRuleFile, InfrastructureCheckFile, BTreeMap, SaveDefaultsFile, SaveBackupMode, DEFAULT_SAVE_RETENTION, UpdateDefaultsFile, DEFAULT_STATE_BACKUP_MODE, DEFAULT_STATE_BACKUP_KEEP, write_text_atomic, default_mod_roots};

/// Write a documented example config to the resolved path, via serde so the file
/// round-trips exactly with the reader. Returns the path written.
pub(crate) fn write_example_config(force: bool) -> Result<PathBuf, AppError>
{
    let path = config_file_path()
        .ok_or_else(|| AppError::Usage("could not determine a config file location".to_string()))?;
    if path.exists() && !force
    {
        return Err(AppError::Usage(format!(
            "config already exists at {}; re-run with --force to replace it",
            path.display()
        )));
    }
    before_global_state_write("config-init", StateWriteKind::Destructive)?;
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let example = SettingsFile {
        game_root: Some(default_game_root().display().to_string()),
        mod_roots: Some(example_mod_roots()),
        package_roots: None,
        seven_zip: None,
        readme_auto_confidence: Some(DEFAULT_README_AUTO_CONFIDENCE),
        readme_review_confidence: Some(DEFAULT_README_REVIEW_CONFIDENCE),
        pending_run_watch_secs: Some(DEFAULT_PENDING_RUN_WATCH_SECS),
        modloader_order_prefix: Some(DEFAULT_MODLOADER_ORDER_PREFIX),
        component_rules: vec![ComponentRuleFile {
            component: "example-script".to_string(),
            contains: vec!["example".to_string()],
            prefixes: Vec::new(),
            suffixes: vec![".example".to_string()],
        }],
        context_rules: vec![ContextRuleFile {
            aliases: vec!["my preset".to_string()],
            hint: "A graphics preset; keep a copy of the files it replaces".to_string(),
        }],
        infrastructure_checks: vec![InfrastructureCheckFile {
            label: "Example loader".to_string(),
            path: "example-loader.dll".to_string(),
        }],
        default_launch_args: vec!["-nointro".to_string()],
        default_launch_environment: BTreeMap::from([("EXAMPLE_VARIABLE".to_string(), "1".to_string())]),
        log_level: Some("info".to_string()),
        default_profile: Some("default".to_string()),
        save: SaveDefaultsFile {
            root: None,
            backup_mode: Some(SaveBackupMode::Snapshot.label().to_string()),
            backup_dir: None,
            retention: Some(DEFAULT_SAVE_RETENTION),
            auto_recover: Some(false),
        },
        dependency_catalog: None,
        compatibility_rules: None,
        launcher: None,
        update: UpdateDefaultsFile {
            scope: Some("library".to_string()),
            on_start: Some(false),
            interval_minutes: Some(0),
            stop_on_error: Some(false),
        },
        state_backup_mode: Some(DEFAULT_STATE_BACKUP_MODE.to_string()),
        state_backup_keep: Some(DEFAULT_STATE_BACKUP_KEEP),
        allow_cloud_saves: Some(false),
        hosted_metadata_on_import: Some(true),
        environment_trash_keep: Some(1),
        vfs_provider_sha256: None,
    };
    let text = serde_json::to_string_pretty(&example)
        .map_err(|err| AppError::Tool(format!("failed to serialize config: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

/// Mod-scan roots to show in the generated example config: the resolved defaults
/// if any are configured, otherwise a single illustrative placeholder so the user
/// has something concrete to edit rather than an empty list.
pub(super) fn example_mod_roots() -> Vec<String>
{
    let configured = default_mod_roots();
    if configured.is_empty()
    {
        return vec!["C:\\Mods\\Example Game".to_string()];
    }
    return configured
        .iter()
        .map(|root| root.display().to_string())
        .collect();
}
