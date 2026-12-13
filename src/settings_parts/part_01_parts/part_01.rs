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
