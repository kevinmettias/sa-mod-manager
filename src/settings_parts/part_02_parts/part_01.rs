fn environment_overrides() -> EnvironmentOverrides
{
    return EnvironmentOverrides {
        game_root: environment_variable_nonempty("SA_MOD_MANAGER_GAME_ROOT").map(PathBuf::from),
        mod_roots: environment_mod_roots(),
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

fn environment_variable_nonempty(key: &str) -> Option<String>
{
    return match env::var(key)
    {
        Ok(value) if !value.trim().is_empty() => Some(value),
        _ => None,
    };
}

fn environment_mod_roots() -> Option<Vec<PathBuf>>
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

fn resolve_settings(file: SettingsFile, env: EnvironmentOverrides) -> Settings
{
    let (game_root, game_root_source) = if let Some(root) = env.game_root
    {
        (root, "env".to_string())
    }
    else if let Some(root) = file.game_root.as_deref().filter(|root| !root.trim().is_empty())
    {
        (PathBuf::from(root), "config".to_string())
    }
    else
    {
        let resolved = resolved_default_game_root();
        (resolved.path, resolved.source.to_string())
    };
    // No universal default scan location exists, so an unconfigured mod-roots list
    // is empty rather than a personal path; `scan` asks for one when it is.
    let mod_roots = env
        .mod_roots
        .or_else(|| {
            file.mod_roots
                .as_ref()
                .map(|roots| roots.iter().map(PathBuf::from).collect())
        })
        .unwrap_or_default();
    let seven_zip = env
        .seven_zip
        .or_else(|| file.seven_zip.as_deref().map(PathBuf::from));

    let mut component_rules = builtin_component_rules();
    component_rules.extend(
        file.component_rules
            .into_iter()
            .filter_map(component_rule_from_file),
    );
    let mut context_rules = builtin_context_rules();
    context_rules.extend(file.context_rules.into_iter().map(context_rule_from_file));

    // Behavioral tunables: clamp confidences into [0,1] and require a positive
    // watch interval, so a malformed config degrades to something sane.
    let readme_auto_confidence = file
        .readme_auto_confidence
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(DEFAULT_README_AUTO_CONFIDENCE);
    // The review threshold must not exceed the auto threshold, or an inverted
    // config (auto below review) would make the "needs review" band unreachable.
    let readme_review_confidence = file
        .readme_review_confidence
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(DEFAULT_README_REVIEW_CONFIDENCE)
        .min(readme_auto_confidence);
    let pending_run_watch_secs = file
        .pending_run_watch_secs
        .filter(|&secs| secs > 0)
        .unwrap_or(DEFAULT_PENDING_RUN_WATCH_SECS);
    let modloader_order_prefix = file
        .modloader_order_prefix
        .unwrap_or(DEFAULT_MODLOADER_ORDER_PREFIX);
    let infrastructure_checks = file
        .infrastructure_checks
        .into_iter()
        .filter(|check| !check.label.trim().is_empty() && !check.path.trim().is_empty())
        .map(|check| (check.label, check.path))
        .collect();
    let save_root = env
        .save
        .root
        .or_else(|| file.save.root.as_deref().map(PathBuf::from));
    let save_backup_mode = env
        .save
        .backup_mode
        .or_else(|| {
            file.save
                .backup_mode
                .as_deref()
                .and_then(SaveBackupMode::from_name)
        })
        .unwrap_or_default();
    let save_backup_dir = env
        .save
        .backup_dir
        .or_else(|| file.save.backup_dir.as_deref().map(PathBuf::from));
    let save_retention = env
        .save
        .retention
        .or(file.save.retention)
        .filter(|count| *count > 0)
        .unwrap_or(DEFAULT_SAVE_RETENTION);
    let dependency_catalog = env
        .dependency_catalog
        .or_else(|| file.dependency_catalog.as_deref().map(PathBuf::from));
    let compatibility_rules = env
        .compatibility_rules
        .or_else(|| file.compatibility_rules.as_deref().map(PathBuf::from));
    let launcher = env.launcher.or(file.launcher);
    let update_check_scope = if file
        .update
        .scope
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
        == Some("profile")
    {
        "profile".to_string()
    }
    else
    {
        "library".to_string()
    };
    let update_check_on_start = file.update.on_start.unwrap_or(false);
    // A week is the practical ceiling; zero disables automatic checks.
    let update_check_interval_minutes = file
        .update
        .interval_minutes
        .unwrap_or(0)
        .min(UPDATE_CHECK_MAX_INTERVAL_MINUTES);
    let update_stop_on_error = file.update.stop_on_error.unwrap_or(false);
    let save_auto_recover = file.save.auto_recover.unwrap_or(false);
    let state_backup_mode = file
        .state_backup_mode
        .map(|mode| mode.trim().to_ascii_lowercase())
        .filter(|mode| matches!(mode.as_str(), "every-write" | "destructive-only" | "off"))
        .unwrap_or_else(|| "every-write".to_string());
    let state_backup_keep = file
        .state_backup_keep
        .unwrap_or(DEFAULT_STATE_BACKUP_KEEP)
        .clamp(1, MAX_STATE_BACKUP_KEEP);
    let allow_cloud_saves = file.allow_cloud_saves.unwrap_or(false);
    let hosted_metadata_on_import = file.hosted_metadata_on_import.unwrap_or(true);
    let environment_trash_keep = file
        .environment_trash_keep
        .unwrap_or(1)
        .min(MAX_ENVIRONMENT_TRASH_KEEP);
    let vfs_provider_sha256 = file
        .vfs_provider_sha256
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            let hex = value
                .strip_prefix("sha256:")
                .unwrap_or(value)
                .to_ascii_lowercase();
            format!("sha256:{hex}")
        });

    return Settings {
        game_root,
        mod_roots,
        seven_zip,
        component_rules,
        context_rules,
        readme_auto_confidence,
        readme_review_confidence,
        pending_run_watch_secs,
        modloader_order_prefix,
        infrastructure_checks,
        default_launch_args: file.default_launch_args,
        default_launch_environment: file.default_launch_environment,
        // An unrecognized log level falls back to Info rather than failing.
        log_level: file
            .log_level
            .as_deref()
            .and_then(crate::logging::Level::from_name)
            .unwrap_or(crate::logging::Level::Info),
        // A blank default profile name resolves to the built-in "default".
        default_profile: file
            .default_profile
            .map(|name| safe_name(&name))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "default".to_string()),
        save: SavePolicyDefaults {
            root: save_root,
            backup_mode: save_backup_mode,
            backup_dir: save_backup_dir,
            retention: save_retention,
            auto_recover: save_auto_recover,
        },
        update: UpdateCheckDefaults {
            scope: update_check_scope,
            on_start: update_check_on_start,
            interval_minutes: update_check_interval_minutes,
            stop_on_error: update_stop_on_error,
        },
        state_backup_mode,
        state_backup_keep,
        allow_cloud_saves,
        hosted_metadata_on_import,
        environment_trash_keep,
        vfs_provider_sha256,
        dependency_catalog,
        compatibility_rules,
        launcher,
        game_root_source,
    };
}

fn read_config_file() -> SettingsFile
{
    let Some(path) = config_file_path() else {
        return SettingsFile::default();
    };
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
        return SettingsFile::default();
    };
    return match serde_json::from_str(&text)
    {
        Ok(file) => file,
        Err(err) => {
            log_warn!("ignoring invalid config {}: {err}", path.display());
            SettingsFile::default()
        }
    };
}

fn component_rule_from_file(rule: ComponentRuleFile) -> Option<ComponentRule>
{
    let component = component_from_key(&rule.component)?;
    return Some(ComponentRule {
        component,
        contains: rule.contains,
        prefixes: rule.prefixes,
        suffixes: rule.suffixes,
    });
}

fn component_from_key(key: &str) -> Option<Component>
{
    return match key.trim().to_ascii_lowercase().as_str()
    {
        "modloader" => Some(Component::ModLoader),
        "modloader_content" | "modloader-content" => Some(Component::ModLoaderContent),
        "cleo" => Some(Component::Cleo),
        "cleo_text" | "cleo-text" => Some(Component::CleoText),
        "cleo_plugin" | "cleo-plugin" | "cleo_plugins" => Some(Component::CleoPlugin),
        "cleo_module" | "cleo-module" | "cleo_modules" => Some(Component::CleoModules),
        "cleo_save" | "cleo-save" | "cleo_saves" => Some(Component::CleoSaves),
        "asi" => Some(Component::Asi),
        "scripts" | "script" => Some(Component::Scripts),
        "img" | "img_replacement" | "img-replacement" => Some(Component::ImgReplacement),
        "script_data" | "script-data" => Some(Component::ScriptData),
        "data" => Some(Component::Data),
        "models" => Some(Component::Models),
        "text" => Some(Component::Text),
        "anim" => Some(Component::Anim),
        "audio" => Some(Component::Audio),
        _ => None,
    };
}

fn context_rule_from_file(rule: ContextRuleFile) -> ContextRule
{
    return ContextRule {
        aliases: rule.aliases,
        hint: rule.hint,
    };
}
