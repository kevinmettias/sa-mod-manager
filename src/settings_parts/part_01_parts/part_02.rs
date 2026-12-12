
/// The effective configuration a user would want to inspect: resolved paths,
/// precedence source, save policy, launcher, and dependency catalog.
pub(crate) fn config_summary() -> serde_json::Value
{
    let settings = settings();
    return serde_json::json!({
        "config_path": config_file_path().map(|path| path.display().to_string()),
        "game_root": default_game_root().display().to_string(),
        "game_root_source": default_game_root_source(),
        "last_used_instance": crate::workspace::last_used_instance_root()
            .map(|path| path.display().to_string()),
        "mod_roots": settings.mod_roots.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
        "seven_zip": settings.seven_zip.as_ref().map(|path| path.display().to_string()),
        "launcher": settings.launcher,
        "dependency_catalog": settings.dependency_catalog.as_ref().map(|path| path.display().to_string()),
        "compatibility_rules": settings.compatibility_rules.as_ref().map(|path| path.display().to_string()),
        "default_profile": settings.default_profile,
        "readme_auto_confidence": settings.readme_auto_confidence,
        "readme_review_confidence": settings.readme_review_confidence,
        "pending_run_watch_secs": settings.pending_run_watch_secs,
        "modloader_order_prefix": settings.modloader_order_prefix,
        "update_check_scope": settings.update.scope,
        "update_check_on_start": settings.update.on_start,
        "update_check_interval_minutes": settings.update.interval_minutes,
        "update_stop_on_error": settings.update.stop_on_error,
        "save_auto_recover": settings.save.auto_recover,
        "state_backup_mode": settings.state_backup_mode,
        "state_backup_keep": settings.state_backup_keep,
        "allow_cloud_saves": settings.allow_cloud_saves,
        "hosted_metadata_on_import": settings.hosted_metadata_on_import,
        "environment_trash_keep": settings.environment_trash_keep,
        "vfs_provider_sha256": settings.vfs_provider_sha256,
        "save_policy": {
            "mode": settings.save.backup_mode.label(),
            "save_root": settings.save.root.as_ref().map(|path| path.display().to_string()),
            "backup_dir": settings.save.backup_dir.as_ref().map(|path| path.display().to_string()),
            "retention": settings.save.retention,
        },
    });
}

/// Launch arguments to use when a profile declares none of its own.
pub(crate) fn default_launch_args() -> &'static [String]
{
    return &settings().default_launch_args;
}

/// Launch environment applied as a base under each profile's own launch env.
pub(crate) fn default_launch_environment() -> &'static BTreeMap<String, String>
{
    return &settings().default_launch_environment;
}

/// The configured console log level, used when no `-v`/`-q` flag is present.
pub(crate) fn configured_log_level() -> crate::logging::Level
{
    return settings().log_level;
}

/// The profile to fall back to when no active profile has been selected.
pub(crate) fn configured_default_profile() -> String
{
    return settings().default_profile.clone();
}

pub(crate) fn configured_seven_zip() -> Option<PathBuf>
{
    if let Some(cli) = CLI_SEVEN_ZIP.get()
    {
        return Some(cli.clone());
    }
    return settings().seven_zip.clone();
}

pub(crate) fn component_rules() -> &'static [ComponentRule]
{
    return &settings().component_rules;
}

pub(crate) fn context_rules() -> &'static [ContextRule]
{
    return &settings().context_rules;
}

/// The config file path: `--config` if supplied, else `SA_MOD_MANAGER_CONFIG`,
/// else a per-user location under the platform config directory.
pub(crate) fn config_file_path() -> Option<PathBuf>
{
    if let Some(cli) = CLI_CONFIG_PATH.get()
    {
        return Some(cli.clone());
    }
    if let Some(explicit) = environment_variable_nonempty("SA_MOD_MANAGER_CONFIG")
    {
        return Some(PathBuf::from(explicit));
    }
    let base = environment_variable_nonempty("APPDATA")
        .map(PathBuf::from)
        .or_else(|| environment_variable_nonempty("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| environment_variable_nonempty("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| {
            environment_variable_nonempty("USERPROFILE").map(|home| PathBuf::from(home).join(".config"))
        })?;
    return Some(base.join("sa-mod-manager").join("config.json"));
}

/// Merge top-level keys into the user config file, preserving keys this build
/// does not model. Settings resolve once per process, so schedule/scope changes
/// take effect on the next start.
pub(crate) fn update_user_config(
    updates: serde_json::Value,
) -> Result<PathBuf, AppError>
{
    before_global_state_write("user-config", StateWriteKind::Routine)?;
    let path = config_file_path().ok_or_else(|| {
        AppError::Usage("no user config path is available".to_string())
    })?;
    let mut root = if path.is_file()
    {
        // Read as the settings are read: a byte-order mark is no reason to
        // refuse a config every other reader takes.
        let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
            .with_context(|| format!("read config {}", path.display()))?;
        serde_json::from_str::<serde_json::Value>(&text).map_err(|err| {
            AppError::Usage(format!("invalid config {}: {err}", path.display()))
        })?
    }
    else
    {
        serde_json::json!({})
    };
    let Some(object) = root.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "config {} is not a JSON object",
            path.display()
        )));
    };
    merge_config_object(object, &updates);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&root)
        .map_err(|err| AppError::Tool(format!("serialize config: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

/// Merge known top-level keys into a parsed config object, leaving keys this
/// build does not model untouched.
fn merge_config_object(
    object: &mut serde_json::Map<String, serde_json::Value>,
    updates: &serde_json::Value,
)
{
    if let Some(values) = updates.as_object()
    {
        for (key, value) in values
        {
            object.insert(key.clone(), value.clone());
        }
    }
}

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
        seven_zip: None,
        readme_auto_confidence: Some(DEFAULT_README_AUTO_CONFIDENCE),
        readme_review_confidence: Some(DEFAULT_README_REVIEW_CONFIDENCE),
        pending_run_watch_secs: Some(DEFAULT_PENDING_RUN_WATCH_SECS),
        modloader_order_prefix: Some(DEFAULT_MODLOADER_ORDER_PREFIX),
        component_rules: vec![ComponentRuleFile {
            component: "cleo".to_string(),
            contains: vec!["cleoplus".to_string()],
            prefixes: Vec::new(),
            suffixes: vec![".cs4".to_string()],
        }],
        context_rules: vec![ContextRuleFile {
            aliases: vec!["myenb".to_string()],
            hint: "Custom ENB preset; back up your existing enbseries".to_string(),
        }],
        infrastructure_checks: vec![InfrastructureCheckFile {
            label: "ASI loader (dinput8)".to_string(),
            path: "dinput8.dll".to_string(),
        }],
        default_launch_args: vec!["-nointro".to_string()],
        default_launch_environment: BTreeMap::from([("SA_EXAMPLE".to_string(), "1".to_string())]),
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
fn example_mod_roots() -> Vec<String>
{
    let configured = default_mod_roots();
    if configured.is_empty()
    {
        return vec!["C:\\Mods\\GTA San Andreas".to_string()];
    }
    return configured
        .iter()
        .map(|root| root.display().to_string())
        .collect();
}

fn settings() -> &'static Settings
{
    return SETTINGS.get_or_init(|| {
        let env = environment_overrides();
        let file = read_config_file();
        // Only an *explicitly* configured (env/config) game root is validated here:
        // a wrong path is worth flagging early, while an auto-detected or fallback
        // root is a best guess that later `ensure_gta_install` checks will catch.
        let explicit_game_root = env
            .game_root
            .clone()
            .or_else(|| file.game_root.as_deref().map(PathBuf::from));
        warn_if_configured_game_root_invalid(explicit_game_root.as_deref());
        let explicit_mod_roots = env.mod_roots.clone().or_else(|| {
            file.mod_roots
                .as_ref()
                .map(|roots| roots.iter().map(PathBuf::from).collect())
        });
        warn_if_configured_mod_roots_missing(explicit_mod_roots.as_deref());
        // Same precedence as `configured_seven_zip`: an explicit path that points
        // nowhere is flagged now, rather than only failing at first .7z/.rar use.
        let explicit_seven_zip = CLI_SEVEN_ZIP
            .get()
            .cloned()
            .or_else(|| env.seven_zip.clone())
            .or_else(|| file.seven_zip.as_deref().map(PathBuf::from));
        warn_if_configured_seven_zip_missing(explicit_seven_zip.as_deref());
        resolve_settings(file, env)
    });
}

fn warn_if_configured_game_root_invalid(game_root: Option<&Path>)
{
    let Some(root) = game_root else {
        return;
    };
    if game_executable_path(root).is_none()
    {
        log_warn!(
            "configured game root `{}` has no gta_sa.exe/gta-sa.exe; fix SA_MOD_MANAGER_GAME_ROOT or game_root in the config, or clear it to auto-detect",
            root.display()
        );
    }
}

/// Warn about any *explicitly* configured scan root that does not exist, so a
/// typo in `mod_roots` surfaces at startup instead of silently scanning nothing.
fn warn_if_configured_mod_roots_missing(mod_roots: Option<&[PathBuf]>)
{
    let Some(roots) = mod_roots else {
        return;
    };
    for root in roots
    {
        if !root.exists()
        {
            log_warn!(
                "configured mod root `{}` does not exist; fix mod_roots in the config or SA_MOD_MANAGER_MOD_ROOTS",
                root.display()
            );
        }
    }
}

/// Warn about an *explicitly* configured 7-Zip path that points nowhere, so a
/// stale `--7z`/`SA_MOD_MANAGER_7Z`/config path surfaces at startup instead of
/// only at first `.7z`/`.rar` use. A bare command name (no path separator) is
/// left alone — it is resolved on `PATH` later.
fn warn_if_configured_seven_zip_missing(seven_zip: Option<&Path>)
{
    let Some(path) = seven_zip else {
        return;
    };
    let is_bare_name = path
        .parent()
        .map(|parent| parent.as_os_str().is_empty())
        .unwrap_or(true);
    if is_bare_name
    {
        return;
    }
    if !path.is_file()
    {
        log_warn!(
            "configured 7-Zip `{}` does not exist; fix --7z, SA_MOD_MANAGER_7Z, or seven_zip in the config",
            path.display()
        );
    }
}

#[derive(Serialize, Deserialize, Default)]
struct SettingsFile
{
    #[serde(skip_serializing_if = "Option::is_none")]
    game_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mod_roots: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seven_zip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    readme_auto_confidence: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    readme_review_confidence: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending_run_watch_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    modloader_order_prefix: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    component_rules: Vec<ComponentRuleFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    context_rules: Vec<ContextRuleFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    infrastructure_checks: Vec<InfrastructureCheckFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    default_launch_args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    default_launch_environment: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    log_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_profile: Option<String>,
    #[serde(flatten)]
    save: SaveDefaultsFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dependency_catalog: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    compatibility_rules: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    launcher: Option<String>,
    #[serde(flatten)]
    update: UpdateDefaultsFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    state_backup_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    state_backup_keep: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allow_cloud_saves: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hosted_metadata_on_import: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    environment_trash_keep: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vfs_provider_sha256: Option<String>,
}

/// The save-policy keys of the config file. `flatten` keeps the on-disk shape
/// (`save_root`, `save_backup_mode`, ...) while the Rust type groups them.
#[derive(Serialize, Deserialize, Default)]
struct SaveDefaultsFile
{
    #[serde(default, rename = "save_root", skip_serializing_if = "Option::is_none")]
    root: Option<String>,
    #[serde(default, rename = "save_backup_mode", skip_serializing_if = "Option::is_none")]
    backup_mode: Option<String>,
    #[serde(default, rename = "save_backup_dir", skip_serializing_if = "Option::is_none")]
    backup_dir: Option<String>,
    #[serde(default, rename = "save_retention", skip_serializing_if = "Option::is_none")]
    retention: Option<usize>,
    #[serde(default, rename = "save_auto_recover", skip_serializing_if = "Option::is_none")]
    auto_recover: Option<bool>,
}

/// The update-check keys of the config file, flattened to keep the on-disk shape.
#[derive(Serialize, Deserialize, Default)]
struct UpdateDefaultsFile
{
    #[serde(default, rename = "update_check_scope", skip_serializing_if = "Option::is_none")]
    scope: Option<String>,
    #[serde(default, rename = "update_check_on_start", skip_serializing_if = "Option::is_none")]
    on_start: Option<bool>,
    #[serde(default, rename = "update_check_interval_minutes", skip_serializing_if = "Option::is_none")]
    interval_minutes: Option<u64>,
    #[serde(default, rename = "update_stop_on_error", skip_serializing_if = "Option::is_none")]
    stop_on_error: Option<bool>,
}

#[derive(Serialize, Deserialize)]
struct InfrastructureCheckFile
{
    label: String,
    path: String,
}

#[derive(Serialize, Deserialize)]
struct ComponentRuleFile
{
    component: String,
    #[serde(default)]
    contains: Vec<String>,
    #[serde(default)]
    prefixes: Vec<String>,
    #[serde(default)]
    suffixes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct ContextRuleFile
{
    #[serde(default)]
    aliases: Vec<String>,
    hint: String,
}
