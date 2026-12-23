//! Resolving the effective settings from environment, config file and compiled-in defaults.

use super::{SettingsFile, EnvironmentOverrides, Settings, PathBuf, resolved_default_game_root, component_rule_from_file, context_rule_from_file, DEFAULT_README_AUTO_CONFIDENCE, DEFAULT_README_REVIEW_CONFIDENCE, DEFAULT_PENDING_RUN_WATCH_SECS, DEFAULT_MODLOADER_ORDER_PREFIX, SaveBackupMode, DEFAULT_SAVE_RETENTION, UPDATE_CHECK_MAX_INTERVAL_MINUTES, DEFAULT_STATE_BACKUP_KEEP, MAX_STATE_BACKUP_KEEP, MAX_ENVIRONMENT_TRASH_KEEP, safe_name, SavePolicyDefaults, UpdateCheckDefaults};
use crate::prelude::{Component, ComponentRule, ContextRule};

/// Component recognition rules declared by loaded packages' `components.toml`,
/// converted to the host's built-in component families. Empty when no package
/// root is available; the compiled defaults are the fallback.
pub(super) fn component_rules_from_packages(
    packages: &crate::capabilities::package_store::PackageSet,
) -> Vec<ComponentRule>
{
    let mut rules = Vec::new();
    for record in packages.records()
    {
        let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if package.discovery.is_some()
        {
            continue;
        }
        let Some(components) = &package.components else
        {
            continue;
        };
        for rule in &components.rules
        {
            let Some(component) = Component::from_key(rule.id.as_str()) else
            {
                continue;
            };
            if rules.iter().any(|existing: &ComponentRule| return existing.component == component)
            {
                continue;
            }
            rules.push(ComponentRule {
                component,
                contains: rule.contains.clone(),
                prefixes: rule.prefixes.clone(),
                suffixes: rule.suffixes.clone(),
                strategy: rule.strategy.clone(),
                route: rule.route,
                top_root: rule.top_root,
                root_only: rule.root_only,
                role: rule.role.clone(),
                note: rule.note.clone(),
            });
        }
    }
    return rules;
}

/// Context hints declared by loaded packages' `context-rules.toml`. Empty
/// when no package supplies them; the compiled table is test-only parity data.
pub(super) fn context_rules_from_packages(
    packages: &crate::capabilities::package_store::PackageSet,
) -> Vec<ContextRule>
{
    let mut rules = Vec::new();
    for record in packages.records()
    {
        let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let Some(context_rules) = &package.context_rules else
        {
            continue;
        };
        for rule in &context_rules.rules
        {
            rules.push(ContextRule {
                aliases: rule.aliases.clone(),
                hint: rule.hint.clone(),
            });
        }
    }
    return rules;
}

fn package_rules() -> (Vec<ComponentRule>, Vec<ContextRule>)
{
    let Ok(roots) = crate::capabilities::platform_package_roots() else
    {
        return (Vec::new(), Vec::new());
    };
    let Ok(packages) = crate::capabilities::load_packages(&roots) else
    {
        return (Vec::new(), Vec::new());
    };
    return (
        component_rules_from_packages(&packages),
        context_rules_from_packages(&packages),
    );
}

pub(super) fn resolve_settings(file: SettingsFile, env: EnvironmentOverrides) -> Settings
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
    let package_roots = env
        .package_roots
        .or_else(|| {
            file.package_roots
                .as_ref()
                .map(|roots| roots.iter().map(PathBuf::from).collect())
        })
        .unwrap_or_default();
    let seven_zip = env
        .seven_zip
        .or_else(|| file.seven_zip.as_deref().map(PathBuf::from));

    let (mut component_rules, mut context_rules) = package_rules();
    component_rules.extend(
        file.component_rules
            .into_iter()
            .filter_map(component_rule_from_file),
    );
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
        package_roots,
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
