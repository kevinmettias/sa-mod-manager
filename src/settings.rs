use crate::prelude::*;

mod compiled_defaults;
mod command_line_overrides;
mod game_root_detection;
mod import_options;
mod launch_options;
mod update_check;
mod save_and_backup_policy;
mod detection_rules;
mod config_file;
mod config_schema;
mod example_config;
mod environment_overrides;
mod startup_warnings;
mod resolution;
mod config_summary;

use self::compiled_defaults::{
    DEFAULT_README_AUTO_CONFIDENCE, DEFAULT_README_REVIEW_CONFIDENCE, DEFAULT_PENDING_RUN_WATCH_SECS,
    DEFAULT_MODLOADER_ORDER_PREFIX, DEFAULT_SAVE_RETENTION, DEFAULT_STATE_BACKUP_MODE,
    DEFAULT_STATE_BACKUP_KEEP, UPDATE_CHECK_MAX_INTERVAL_MINUTES, MAX_STATE_BACKUP_KEEP,
    MAX_ENVIRONMENT_TRASH_KEEP,
};
use self::command_line_overrides::{CLI_CONFIG_PATH, CLI_SEVEN_ZIP};
pub(crate) use self::command_line_overrides::{
    set_cli_game_root, set_cli_variant, selected_variant, set_cli_launcher, selected_launcher,
    set_cli_config_path, set_cli_seven_zip, set_cli_mod_roots, default_game_root, default_mod_roots,
    default_game_root_source, configured_seven_zip, configured_package_roots,
};
use self::game_root_detection::resolved_default_game_root;
pub(crate) use self::import_options::{
    readme_auto_confidence, readme_review_confidence, is_hosted_metadata_on_import, ReadmeThresholds,
    modloader_folder_name,
};
pub(crate) use self::launch_options::{
    pending_run_watch_interval, vfs_provider_sha256, default_launch_args, default_launch_environment,
};
pub(crate) use self::update_check::{
    update_check_scope, is_update_check_on_start, is_update_stop_on_error, update_check_interval,
};
pub(crate) use self::save_and_backup_policy::{
    is_save_auto_recover, state_backup_mode, state_backup_keep, is_cloud_saves_allowed,
    environment_trash_keep, configured_save_policy,
};
pub(crate) use self::detection_rules::{
    archive_extensions, content_category_rule, content_category_rules, context_rules, copy_only_extensions,
    component_rules, configured_compat_rules, configured_dependency_catalog,
    extra_infrastructure_checks, linkable_extensions, package_shape_content_extensions,
    package_shape_rule, package_shape_rules, loader_state_folders, streamed_asset_extensions,
    vortex_game_aliases,
};
use self::detection_rules::{component_rule_from_file, context_rule_from_file};
pub(crate) use self::config_file::{manager_config_directory, config_file_path, update_user_config};
use self::config_file::read_config_file;
use self::config_schema::{
    SettingsFile, SaveDefaultsFile, UpdateDefaultsFile, InfrastructureCheckFile, ComponentRuleFile,
    ContextRuleFile,
};
pub(crate) use self::example_config::write_example_config;
use self::environment_overrides::{EnvironmentOverrides, environment_overrides, environment_variable_nonempty};
pub(crate) use self::environment_overrides::environment_package_roots;
use self::startup_warnings::{
    warn_if_configured_game_root_invalid, warn_if_configured_mod_roots_missing,
    warn_if_configured_seven_zip_missing,
};
use self::resolution::resolve_settings;
pub(crate) use self::config_summary::config_summary;

use std::sync::OnceLock;

/// User-overridable settings, resolved once per process from (in precedence
/// order) environment variables, a JSON config file, then compiled-in defaults.
/// Detection rules from the config file *extend* the built-in rule set.
pub(crate) struct Settings
{
    game_root: PathBuf,
    mod_roots: Vec<PathBuf>,
    package_roots: Vec<PathBuf>,
    seven_zip: Option<PathBuf>,
    component_rules: Vec<ComponentRule>,
    context_rules: Vec<ContextRule>,
    readme_auto_confidence: f32,
    readme_review_confidence: f32,
    pending_run_watch_secs: u64,
    modloader_order_prefix: u32,
    /// Extra `(label, relative-path)` infrastructure checks from the config,
    /// appended to the built-in set so alternate loaders (e.g. `dinput8.dll`) can
    /// be recognized in the status panel.
    infrastructure_checks: Vec<(String, String)>,
    /// Launch arguments applied to any profile that sets none of its own.
    default_launch_args: Vec<String>,
    /// Launch environment applied under each profile's own env on launch.
    default_launch_environment: BTreeMap<String, String>,
    /// Console log level when no `-v`/`-q` flag is given.
    log_level: crate::logging::Level,
    /// Profile used when no active profile has been selected yet.
    default_profile: String,
    /// Default save policy; a profile or CLI flag can override each field.
    save: SavePolicyDefaults,
    /// Automatic update checks; CLI flags can override individual fields.
    update: UpdateCheckDefaults,
    /// When automatic control-state snapshots are taken: `every-write`
    /// (default), `destructive-only`, or `off`.
    state_backup_mode: String,
    /// How many control-state snapshots to retain per scope.
    state_backup_keep: usize,
    /// Allow managed launches whose save root appears cloud-synced.
    allow_cloud_saves: bool,
    /// Fetch hosted names, descriptions and pictures on import for sources the
    /// owner has already confirmed.
    hosted_metadata_on_import: bool,
    /// How many previous copy-on-write environments to retain in trash after a
    /// rebuild verifies. One keeps the immediately previous environment
    /// restorable without accumulating every redeploy.
    environment_trash_keep: usize,
    /// Expected SHA-256 of the optional VFS provider DLL. When set, the manager
    /// refuses to load a provider whose hash differs.
    vfs_provider_sha256: Option<String>,
    /// Optional user dependency catalog that supplements the built-in detection
    /// rules and supplies source URLs/hashes for explicit fetches.
    dependency_catalog: Option<PathBuf>,
    /// Optional user compatibility-rule catalog (replaces bundled rules by id).
    compatibility_rules: Option<PathBuf>,
    /// Preferred launcher executable under the install root (e.g. PlayGTAIV.exe).
    launcher: Option<String>,
    /// Where the resolved game root came from (`config`, `env`, `instance`,
    /// `detected`, `cwd`); surfaced by `config show`.
    game_root_source: String,
}

/// The fallback save policy: where saves live, how they are backed up, and how
/// many snapshots to keep. Each field can be overridden per profile or by a CLI
/// flag.
struct SavePolicyDefaults
{
    root: Option<PathBuf>,
    backup_mode: SaveBackupMode,
    backup_dir: Option<PathBuf>,
    retention: usize,
    /// Recover an interrupted managed save session when the UI starts. Off by
    /// default because it rewrites live saves (after capturing progress).
    auto_recover: bool,
}

/// Automatic update-check behavior: which mods to query, when to check, and how
/// a batch reacts to a failure.
struct UpdateCheckDefaults
{
    /// `library` checks every imported mod; `profile` checks the active profile's
    /// members only.
    scope: String,
    /// Whether the manager checks confirmed update sources when it starts.
    on_start: bool,
    /// Minutes between automatic checks; 0 means checks are on demand only.
    interval_minutes: u64,
    /// Whether `update all` stops at the first failed mod instead of trying the
    /// rest. A CLI `--stop-on-error`/`--continue-on-error` overrides this.
    stop_on_error: bool,
}

// scope: allow: settings load once at startup and are immutable afterwards; the OnceLock holds the process's one copy
static SETTINGS: OnceLock<Settings> = OnceLock::new();

/// Whether settings have been initialized. Callers reachable from settings
/// initialization (startup warnings) use this to avoid re-entering the
/// `OnceLock` through `settings()`.
pub(crate) fn settings_initialized() -> bool
{
    return SETTINGS.get().is_some();
}

/// Resolve settings now, so later package lookups (such as `--install` selector
/// resolution) see configured package roots. Must not be called from settings
/// initialization itself.
pub(crate) fn ensure_initialized()
{
    let _ = settings();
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

fn settings() -> &'static Settings
{
    return SETTINGS.get_or_init(|| {
        let env = environment_overrides();
        let file = read_config_file();
        // Only an *explicitly* configured (env/config) game root is validated here:
        // a wrong path is worth flagging early, while an auto-detected or fallback
        // root is a best guess that later `ensure_supported_install` checks will catch.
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

#[cfg(test)]
mod tests;
