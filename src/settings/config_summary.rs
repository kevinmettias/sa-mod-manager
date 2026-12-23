//! The effective configuration summary shown by `config show`.

use super::{settings, config_file_path, default_game_root, default_game_root_source};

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
        "package_roots": settings.package_roots.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
        "seven_zip": settings.seven_zip.as_ref().map(|path| path.display().to_string()),
        "launcher": settings.launcher,
        "dependency_catalog": settings.dependency_catalog.as_ref().map(|path| path.display().to_string()),
        "compatibility_rules": settings.compatibility_rules.as_ref().map(|path| path.display().to_string()),
        "default_profile": settings.default_profile,
        "readme_auto_confidence": settings.readme_auto_confidence,
        "readme_review_confidence": settings.readme_review_confidence,
        "pending_run_watch_secs": settings.pending_run_watch_secs,
        // domain-vocabulary: allow: configuration schema field key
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
