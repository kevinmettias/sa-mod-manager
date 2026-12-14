use crate::prelude::*;

/// Seconds per minute for the update interval.
const SECONDS_PER_MINUTE: u64 = 60;
use std::sync::OnceLock;

/// User-overridable settings, resolved once per process from (in precedence
/// order) environment variables, a JSON config file, then compiled-in defaults.
/// Detection rules from the config file *extend* the built-in rule set.
pub(crate) struct Settings
{
    game_root: PathBuf,
    mod_roots: Vec<PathBuf>,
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

/// Confidence at or above which a readme copy instruction is auto-selected.
const DEFAULT_README_AUTO_CONFIDENCE: f32 = 0.85;
/// Confidence at or above which a readme instruction is surfaced for review.
const DEFAULT_README_REVIEW_CONFIDENCE: f32 = 0.60;
/// How often the UI re-checks pending ephemeral runs for cleanup.
const DEFAULT_PENDING_RUN_WATCH_SECS: u64 = 2;
/// Load-order number prefixed to a mod's Mod Loader folder (`<prefix>_<mod>`).
const DEFAULT_MODLOADER_ORDER_PREFIX: u32 = 100;
/// How many timestamped save snapshots to retain by default.
const DEFAULT_SAVE_RETENTION: usize = 10;
/// Default automatic control-state snapshot cadence.
const DEFAULT_STATE_BACKUP_MODE: &str = "every-write";
/// Default number of control-state snapshots retained per scope.
const DEFAULT_STATE_BACKUP_KEEP: usize = 40;
/// A configured value is bounded to one week and a sane snapshot/trash count.
const UPDATE_CHECK_MAX_INTERVAL_MINUTES: u64 = 7 * 24 * 60;
const MAX_STATE_BACKUP_KEEP: usize = 500;
const MAX_ENVIRONMENT_TRASH_KEEP: usize = 20;

// scope: allow: settings load once at startup and are immutable afterwards; the OnceLock holds the process's one copy
static SETTINGS: OnceLock<Settings> = OnceLock::new();
/// A `--config <path>` supplied on the command line. Set once at startup, before
/// any settings are read, so it wins over the env var and the per-user default.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
static CLI_CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();
/// A `--7z <path>` supplied on the command line; wins over env and config.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
static CLI_SEVEN_ZIP: OnceLock<PathBuf> = OnceLock::new();
/// `--mod-roots <a;b>` supplied on the command line; wins over env and config.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
static CLI_MOD_ROOTS: OnceLock<Vec<PathBuf>> = OnceLock::new();
/// `--install <id|path>` supplied on the command line; wins over every other
/// game-root source so one invocation can target a registered instance.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
static CLI_GAME_ROOT: OnceLock<PathBuf> = OnceLock::new();
/// `--variant <id>` supplied on the command line; selects the executable launch
/// target inside the install (for example `iv-ce` vs `eflc`).
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
static CLI_VARIANT: OnceLock<String> = OnceLock::new();
/// `--launcher <exe>` supplied on the command line; wins over profile/config.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
static CLI_LAUNCHER: OnceLock<String> = OnceLock::new();

/// Record an `--install` path chosen on the command line; wins over env and config.
pub(crate) fn set_cli_game_root(path: PathBuf)
{
    if CLI_GAME_ROOT.set(path).is_err()
    {
        log_warn!("ignored duplicate CLI install path");
    }
}

/// Record an `--variant` chosen on the command line.
pub(crate) fn set_cli_variant(variant: String)
{
    if CLI_VARIANT.set(variant).is_err()
    {
        log_warn!("ignored duplicate CLI variant");
    }
}

/// The variant selected for this invocation, if any.
pub(crate) fn selected_variant() -> Option<&'static str>
{
    return CLI_VARIANT.get().map(String::as_str);
}

pub(crate) fn set_cli_launcher(launcher: String)
{
    if CLI_LAUNCHER.set(launcher).is_err()
    {
        log_warn!("ignored duplicate CLI launcher");
    }
}

/// The launcher this invocation should prefer: CLI, then config/env.
pub(crate) fn selected_launcher() -> Option<&'static str>
{
    return CLI_LAUNCHER
        .get()
        .map(String::as_str)
        .or_else(configured_launcher);
}

fn configured_launcher() -> Option<&'static str>
{
    return settings().launcher.as_deref();
}

/// Record a `--config` path chosen on the command line. Must be called before the
/// first settings access; a later call is ignored (settings resolve only once).
pub(crate) fn set_cli_config_path(path: PathBuf)
{
    if CLI_CONFIG_PATH.set(path).is_err()
    {
        log_warn!("ignored duplicate CLI config path");
    }
}

/// Record a `--7z` path chosen on the command line; wins over env and config.
pub(crate) fn set_cli_seven_zip(path: PathBuf)
{
    if CLI_SEVEN_ZIP.set(path).is_err()
    {
        log_warn!("ignored duplicate CLI 7-Zip path");
    }
}

/// Record `--mod-roots` scan folders chosen on the command line; wins over env
/// and config. An empty list is ignored so the flag cannot blank the roots.
pub(crate) fn set_cli_mod_roots(roots: Vec<PathBuf>)
{
    if !roots.is_empty()
    {
        if CLI_MOD_ROOTS.set(roots).is_err()
        {
            log_warn!("ignored duplicate CLI mod roots");
        }
    }
}

/// Confidence at/above which a readme copy is applied automatically on import.
pub(crate) fn readme_auto_confidence() -> f32
{
    return settings().readme_auto_confidence;
}

/// Confidence at/above which a readme instruction is shown for human review.
pub(crate) fn readme_review_confidence() -> f32
{
    return settings().readme_review_confidence;
}

/// How often the UI polls pending ephemeral runs for cleanup.
pub(crate) fn pending_run_watch_interval() -> Duration
{
    return Duration::from_secs(settings().pending_run_watch_secs);
}

/// `library` (default) or `profile`: which mods an update check queries.
pub(crate) fn update_check_scope() -> &'static str
{
    return settings().update.scope.as_str();
}

pub(crate) fn is_update_check_on_start() -> bool
{
    return settings().update.on_start;
}

pub(crate) fn is_update_stop_on_error() -> bool
{
    return settings().update.stop_on_error;
}

/// Whether the UI recovers an interrupted managed save session on startup.
pub(crate) fn is_save_auto_recover() -> bool
{
    return settings().save.auto_recover;
}

pub(crate) fn state_backup_mode() -> &'static str
{
    return settings().state_backup_mode.as_str();
}

pub(crate) fn state_backup_keep() -> usize
{
    return settings().state_backup_keep;
}

pub(crate) fn is_cloud_saves_allowed() -> bool
{
    return settings().allow_cloud_saves;
}

/// Whether an import should enrich a confirmed hosted source with its name,
/// description and picture. `SA_MOD_MANAGER_NO_METADATA_FETCH=1` disables it
/// for tests and offline use.
pub(crate) fn is_hosted_metadata_on_import() -> bool
{
    return settings().hosted_metadata_on_import
        && std::env::var_os("SA_MOD_MANAGER_NO_METADATA_FETCH").is_none();
}

/// How many previous copy-on-write environments remain restorable in trash.
pub(crate) fn environment_trash_keep() -> usize
{
    return settings().environment_trash_keep;
}

/// The pinned SHA-256 of the VFS provider DLL, normalized as `sha256:<hex>`.
pub(crate) fn vfs_provider_sha256() -> Option<&'static str>
{
    return settings().vfs_provider_sha256.as_deref();
}

/// The automatic check interval; `None` means checks are on demand only.
pub(crate) fn update_check_interval() -> Option<Duration>
{
    let minutes = settings().update.interval_minutes;
    if minutes == 0
    {
        return None;
    }
    return Some(Duration::from_secs(minutes.saturating_mul(SECONDS_PER_MINUTE)));
}

/// The pair of readme-confidence thresholds, resolved together so plan-building
/// and UI classification can be driven by explicit values. This gives callers an
/// injection seam: production resolves `from_settings`, while tests pass explicit
/// thresholds and stay independent of the machine's config file.
#[derive(Clone, Copy)]
pub(crate) struct ReadmeThresholds
{
    pub(crate) auto: f32,
    pub(crate) review: f32,
}

impl ReadmeThresholds
{
    pub(crate) fn from_settings() -> Self
    {
        return Self {
            auto: readme_auto_confidence(),
            review: readme_review_confidence(),
        };
    }
}

impl Default for ReadmeThresholds
{
    fn default() -> Self
    {
        return Self {
            auto: DEFAULT_README_AUTO_CONFIDENCE,
            review: DEFAULT_README_REVIEW_CONFIDENCE,
        };
    }
}

/// The Mod Loader folder name for a mod: `<order-prefix>_<package-id>`.
pub(crate) fn modloader_folder_name(package_id: &str) -> String
{
    return format!("{}_{package_id}", settings().modloader_order_prefix);
}

/// User-configured `(label, relative-path)` infrastructure checks that extend the
/// built-in status-panel checks.
pub(crate) fn extra_infrastructure_checks() -> &'static [(String, String)]
{
    return &settings().infrastructure_checks;
}

/// The configured default save policy. Profiles and CLI flags override fields;
/// this is the fallback layer.
pub(crate) fn configured_save_policy() -> SavePolicy
{
    let settings = settings();
    return SavePolicy {
        mode: settings.save.backup_mode,
        save_root: settings.save.root.clone(),
        backup_dir: settings.save.backup_dir.clone(),
        retention: Some(settings.save.retention),
    };
}

pub(crate) fn configured_dependency_catalog() -> Option<PathBuf>
{
    return settings().dependency_catalog.clone();
}

pub(crate) fn configured_compat_rules() -> Option<PathBuf>
{
    return settings().compatibility_rules.clone();
}

struct DefaultGameRoot
{
    path: PathBuf,
    source: &'static str,
}

/// The fallback game root when nothing was explicitly configured: the last
/// registered game instance, then the install found by walking up from our own
/// executable/working directory, then the working directory. Running the manager
/// from inside the game folder is no longer required.
fn resolved_default_game_root() -> DefaultGameRoot
{
    if let Some(root) = crate::workspace::last_used_instance_root()
    {
        return DefaultGameRoot { path: root, source: "instance" };
    }
    if let Some(root) = detect_game_root()
    {
        return DefaultGameRoot { path: root, source: "detected" };
    }
    return DefaultGameRoot {
        path: env::current_dir().unwrap_or_default(),
        source: "cwd",
    };
}

fn detect_game_root() -> Option<PathBuf>
{
    let mut starts = Vec::new();
    if let Ok(exe) = env::current_exe()
    {
        starts.push(exe);
    }
    if let Ok(cwd) = env::current_dir()
    {
        starts.push(cwd);
    }
    return starts.iter().find_map(|start| game_root_at_or_above(start));
}

/// Nearest ancestor of `start` (inclusive) that holds a GTA San Andreas
/// executable, or `None` if none of them do.
fn game_root_at_or_above(start: &Path) -> Option<PathBuf>
{
    let mut dir = Some(start);
    while let Some(candidate) = dir
    {
        if game_executable_path(candidate).is_some()
        {
            return Some(candidate.to_path_buf());
        }
        dir = candidate.parent();
    }
    return None;
}

pub(crate) fn default_game_root() -> PathBuf
{
    // A configured, environment or detected root may name a wrapper folder
    // (Steam's GTA IV CE); use the folder the game actually runs from.
    let root = CLI_GAME_ROOT
        .get()
        .cloned()
        .unwrap_or_else(|| settings().game_root.clone());
    return crate::game::install_root_for(&root);
}

/// The per-user manager configuration directory (`%APPDATA%\sa-mod-manager`),
/// where cross-install data such as the game instance registry lives.
pub(crate) fn manager_config_directory() -> Option<PathBuf>
{
    return config_file_path().and_then(|path| path.parent().map(Path::to_path_buf));
}

pub(crate) fn default_mod_roots() -> Vec<PathBuf>
{
    if let Some(cli) = CLI_MOD_ROOTS.get()
    {
        return cli.clone();
    }
    return settings().mod_roots.clone();
}

/// Where the effective game root came from, for `config show`.
pub(crate) fn default_game_root_source() -> &'static str
{
    if CLI_GAME_ROOT.get().is_some()
    {
        return "cli-install";
    }
    return settings().game_root_source.as_str();
}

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

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the config under judgment is what these name.
    const SAMPLE_INTERVAL_MINUTES: u64 = 90;
    const SAMPLE_STATE_BACKUP_KEEP: usize = 12;
    const SAMPLE_OUT_OF_RANGE_INTERVAL: u64 = 999_999;
    const SAMPLE_AUTO_CONFIDENCE: f32 = 0.9;
    const SAMPLE_REVIEW_CONFIDENCE: f32 = 0.5;
    const SAMPLE_WATCH_SECS: u64 = 5;
    const SAMPLE_ORDER_PREFIX: u32 = 200;
    const SAMPLE_RETENTION: usize = 7;
    const SAMPLE_METADATA_INTERVAL: u64 = 120;
    const SAMPLE_CLAMP_HIGH: f32 = 9.0;
    const SAMPLE_INVERTED_AUTO: f32 = 0.4;

    #[test]
    fn environment_beats_config_beats_default_for_game_root()
    {
        // default: with nothing configured, the game root is auto-detected (or the
        // working directory), i.e. exactly what `resolved_default_game_root` returns.
        let s = resolve_settings(SettingsFile::default(), empty_environment());
        assert_eq!(s.game_root, resolved_default_game_root().path);

        // config overrides default
        let file = SettingsFile {
            game_root: Some(r"D:\Games\GTA SA".to_string()),
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());
        assert_eq!(s.game_root, PathBuf::from(r"D:\Games\GTA SA"));

        // env overrides config
        let file = SettingsFile {
            game_root: Some(r"D:\Games\GTA SA".to_string()),
            ..Default::default()
        };
        let env = EnvironmentOverrides {
            game_root: Some(PathBuf::from(r"E:\GTA")),
            ..empty_environment()
        };
        let s = resolve_settings(file, env);
        assert_eq!(s.game_root, PathBuf::from(r"E:\GTA"));
    }

    #[test]
    fn config_mod_roots_override_defaults()
    {
        let file = SettingsFile {
            mod_roots: Some(vec!["A".to_string(), "B".to_string()]),
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());
        assert_eq!(s.mod_roots, vec![PathBuf::from("A"), PathBuf::from("B")]);
    }

    #[test]
    fn unconfigured_mod_roots_default_to_empty()
    {
        // No personal path is baked in: an unconfigured scan list is empty, and
        // the CLI turns that into a prompt rather than scanning someone's drive.
        let s = resolve_settings(SettingsFile::default(), empty_environment());
        assert!(s.mod_roots.is_empty());
    }

    #[test]
    fn detect_game_root_walks_up_to_the_install_folder()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-detect-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let install = base.join("Grand Theft Auto San Andreas");
        let nested = install.join("sa-mod-manager").join("target").join("debug");
        fs::create_dir_all(&nested).fixture("the test fixture is created before this assertion reads it");
        fs::write(install.join("gta_sa.exe"), b"").fixture("the test fixture is created before this assertion reads it");

        // Walking up from a deeply nested start finds the folder with the exe;
        // a start with no GTA install above it yields nothing.
        assert_eq!(game_root_at_or_above(&nested), Some(install.clone()));
        assert_eq!(game_root_at_or_above(base.parent().fixture("the test fixture is created before this assertion reads it")), None);
        fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn config_rules_extend_builtins_and_classify_custom_patterns()
    {
        let builtin_components = builtin_component_rules().len();
        let file = SettingsFile {
            component_rules: vec![ComponentRuleFile {
                component: "cleo".to_string(),
                contains: Vec::new(),
                prefixes: Vec::new(),
                suffixes: vec![".cs4".to_string()],
            }],
            context_rules: vec![ContextRuleFile {
                aliases: vec!["myenb".to_string()],
                hint: "custom".to_string(),
            }],
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());

        assert_eq!(s.component_rules.len(), builtin_components + 1);
        // The appended rule classifies a pattern the built-ins would miss.
        let custom = s.component_rules.last().fixture("the test fixture is created before this assertion reads it");
        assert_eq!(custom.component, Component::Cleo);
        assert!(custom.suffixes.iter().any(|suffix| suffix == ".cs4"));
        assert!(s.context_rules.iter().any(|rule| rule.hint == "custom"));
    }

    #[test]
    fn log_level_and_default_profile_default_and_normalize()
    {
        // Unset → Info level and the built-in "default" profile.
        let s = resolve_settings(SettingsFile::default(), empty_environment());
        assert_eq!(s.log_level, crate::logging::Level::Info);
        assert_eq!(s.default_profile, "default");

        // An unrecognized log level falls back to Info; the profile name is
        // normalized via safe_name.
        let file = SettingsFile {
            log_level: Some("nonsense".to_string()),
            default_profile: Some("My Profile!".to_string()),
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());
        assert_eq!(s.log_level, crate::logging::Level::Info);
        assert_eq!(s.default_profile, safe_name("My Profile!"));
    }

    #[test]
    fn update_check_settings_default_and_normalize()
    {
        let s = resolve_settings(SettingsFile::default(), empty_environment());
        assert_eq!(s.update.scope, "library");
        assert!(!s.update.on_start);
        assert_eq!(s.update.interval_minutes, 0);
        assert!(!s.update.stop_on_error);

        assert!(!s.save.auto_recover);
        let file = SettingsFile {
            update: UpdateDefaultsFile {
                scope: Some("PROFILE".to_string()),
                on_start: Some(true),
                interval_minutes: Some(SAMPLE_INTERVAL_MINUTES),
                stop_on_error: Some(true),
            },
            save: SaveDefaultsFile {
                auto_recover: Some(true),
                ..Default::default()
            },
            state_backup_mode: Some("destructive-only".to_string()),
            state_backup_keep: Some(SAMPLE_STATE_BACKUP_KEEP),
            allow_cloud_saves: Some(true),
            vfs_provider_sha256: Some("ABC123".to_string()),
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());
        assert_eq!(s.update.scope, "profile");
        assert!(s.update.on_start);
        assert_eq!(s.update.interval_minutes, SAMPLE_INTERVAL_MINUTES);
        assert!(s.update.stop_on_error);
        assert!(s.save.auto_recover);
        assert_eq!(
            s.vfs_provider_sha256.as_deref(),
            Some("sha256:abc123")
        );

        let file = SettingsFile {
            update: UpdateDefaultsFile {
                scope: Some("nonsense".to_string()),
                interval_minutes: Some(SAMPLE_OUT_OF_RANGE_INTERVAL),
                ..Default::default()
            },
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());
        assert_eq!(s.update.scope, "library");
        assert_eq!(s.update.interval_minutes, UPDATE_CHECK_MAX_INTERVAL_MINUTES);
    }

    #[test]
    fn unknown_component_key_is_dropped()
    {
        let file = SettingsFile {
            component_rules: vec![ComponentRuleFile {
                component: "not-a-component".to_string(),
                contains: vec!["x".to_string()],
                prefixes: Vec::new(),
                suffixes: Vec::new(),
            }],
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());
        assert_eq!(s.component_rules.len(), builtin_component_rules().len());
    }

    #[test]
    fn config_merge_preserves_unmodeled_keys()
    {
        let mut root = serde_json::json!({
            "game_root": "G",
            "custom_extension": {"keep": true},
        });
        let object = root.as_object_mut().fixture("object");
        merge_config_object(
            object,
            &serde_json::json!({
                "update_check_scope": "profile",
                "update_stop_on_error": true,
            }),
        );
        assert_eq!(root["update_check_scope"], "profile");
        assert_eq!(root["update_stop_on_error"], true);
        assert_eq!(root["game_root"], "G");
        assert_eq!(root["custom_extension"]["keep"], true);
    }

    #[test]
    fn example_config_round_trips_through_serde()
    {
        let example = SettingsFile {
            game_root: Some("G".to_string()),
            mod_roots: Some(vec!["M".to_string()]),
            seven_zip: None,
            readme_auto_confidence: Some(SAMPLE_AUTO_CONFIDENCE),
            readme_review_confidence: Some(SAMPLE_REVIEW_CONFIDENCE),
            pending_run_watch_secs: Some(SAMPLE_WATCH_SECS),
            modloader_order_prefix: Some(SAMPLE_ORDER_PREFIX),
            component_rules: vec![ComponentRuleFile {
                component: "asi".to_string(),
                contains: Vec::new(),
                prefixes: Vec::new(),
                suffixes: vec![".asi2".to_string()],
            }],
            context_rules: Vec::new(),
            infrastructure_checks: vec![InfrastructureCheckFile {
                label: "ASI loader (dinput8)".to_string(),
                path: "dinput8.dll".to_string(),
            }],
            default_launch_args: vec!["-nointro".to_string()],
            default_launch_environment: BTreeMap::from([("K".to_string(), "V".to_string())]),
            log_level: Some("debug".to_string()),
            default_profile: Some("racing".to_string()),
            save: SaveDefaultsFile {
                root: Some("S".to_string()),
                backup_mode: Some("snapshot".to_string()),
                backup_dir: Some("B".to_string()),
                retention: Some(SAMPLE_RETENTION),
                auto_recover: Some(true),
            },
            dependency_catalog: Some("D".to_string()),
            compatibility_rules: None,
            launcher: Some("PlayGTAIV.exe".to_string()),
            update: UpdateDefaultsFile {
                scope: Some("profile".to_string()),
                on_start: Some(true),
                interval_minutes: Some(SAMPLE_METADATA_INTERVAL),
                stop_on_error: Some(true),
            },
            state_backup_mode: Some("destructive-only".to_string()),
            state_backup_keep: Some(SAMPLE_STATE_BACKUP_KEEP),
            allow_cloud_saves: Some(true),
            hosted_metadata_on_import: Some(true),
            environment_trash_keep: Some(1),
            vfs_provider_sha256: Some("ABC123".to_string()),
        };
        let text = serde_json::to_string_pretty(&example).fixture("the test fixture is created before this assertion reads it");
        let parsed: SettingsFile = serde_json::from_str(&text).fixture("the test fixture is created before this assertion reads it");
        let resolved = resolve_settings(parsed, empty_environment());
        assert_eq!(resolved.game_root, PathBuf::from("G"));
        assert_eq!(resolved.mod_roots, vec![PathBuf::from("M")]);
        assert_eq!(
            resolved.component_rules.len(),
            builtin_component_rules().len() + 1
        );
        // Behavioral tunables round-trip through the config too.
        assert!((resolved.readme_auto_confidence - SAMPLE_AUTO_CONFIDENCE).abs() < f32::EPSILON);
        assert!((resolved.readme_review_confidence - SAMPLE_REVIEW_CONFIDENCE).abs() < f32::EPSILON);
        assert_eq!(resolved.pending_run_watch_secs, SAMPLE_WATCH_SECS);
        assert_eq!(resolved.modloader_order_prefix, SAMPLE_ORDER_PREFIX);
        // Configured infrastructure checks round-trip and drop blank entries.
        assert_eq!(
            resolved.infrastructure_checks,
            vec![(
                "ASI loader (dinput8)".to_string(),
                "dinput8.dll".to_string()
            )]
        );
        // Default launch args/env round-trip through the config too.
        assert_eq!(resolved.default_launch_args, vec!["-nointro".to_string()]);
        assert_eq!(
            resolved.default_launch_environment.get("K").map(String::as_str),
            Some("V")
        );
        // Log level and default profile round-trip and normalize.
        assert_eq!(resolved.log_level, crate::logging::Level::Debug);
        assert_eq!(resolved.default_profile, "racing");
        assert!(resolved.update.stop_on_error);
    }

    #[test]
    fn behavioral_tunables_default_and_clamp()
    {
        // Defaults when unset.
        let s = resolve_settings(SettingsFile::default(), empty_environment());
        assert!((s.readme_auto_confidence - DEFAULT_README_AUTO_CONFIDENCE).abs() < f32::EPSILON);
        assert_eq!(s.pending_run_watch_secs, DEFAULT_PENDING_RUN_WATCH_SECS);
        assert_eq!(s.modloader_order_prefix, DEFAULT_MODLOADER_ORDER_PREFIX);

        // Out-of-range confidence is clamped; a zero interval falls back to default.
        let file = SettingsFile {
            readme_auto_confidence: Some(SAMPLE_CLAMP_HIGH),
            readme_review_confidence: Some(-1.0),
            pending_run_watch_secs: Some(0),
            ..Default::default()
        };
        let s = resolve_settings(file, empty_environment());
        assert!((s.readme_auto_confidence - 1.0).abs() < f32::EPSILON);
        assert!((s.readme_review_confidence - 0.0).abs() < f32::EPSILON);
        assert_eq!(s.pending_run_watch_secs, DEFAULT_PENDING_RUN_WATCH_SECS);

        // An inverted config (review above auto) is pulled down to auto so the
        // needs-review band never becomes unreachable.
        let inverted = SettingsFile {
            readme_auto_confidence: Some(SAMPLE_INVERTED_AUTO),
            readme_review_confidence: Some(SAMPLE_AUTO_CONFIDENCE),
            ..Default::default()
        };
        let s = resolve_settings(inverted, empty_environment());
        assert!(s.readme_review_confidence <= s.readme_auto_confidence);
        assert!((s.readme_review_confidence - SAMPLE_INVERTED_AUTO).abs() < f32::EPSILON);
    }

    fn empty_environment() -> EnvironmentOverrides
    {
        return EnvironmentOverrides {
            game_root: None,
            mod_roots: None,
            seven_zip: None,
            save: EnvironmentSaveDefaults {
                root: None,
                backup_mode: None,
                backup_dir: None,
                retention: None,
            },
            dependency_catalog: None,
            compatibility_rules: None,
            launcher: None,
        };
    }
}
