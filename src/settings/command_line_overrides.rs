//! Values the command line can override (`--config`, `--7z`, `--mod-roots`, `--install`, `--variant`, `--launcher`) and the accessors that prefer them.

use std::sync::OnceLock;
use super::{log_warn, PathBuf, settings};

/// A `--config <path>` supplied on the command line. Set once at startup, before
/// any settings are read, so it wins over the env var and the per-user default.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
pub(super) static CLI_CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// A `--7z <path>` supplied on the command line; wins over env and config.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
pub(super) static CLI_SEVEN_ZIP: OnceLock<PathBuf> = OnceLock::new();

/// `--mod-roots <a;b>` supplied on the command line; wins over env and config.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
pub(super) static CLI_MOD_ROOTS: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// `--install <id|path>` supplied on the command line; wins over every other
/// game-root source so one invocation can target a registered instance.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
pub(super) static CLI_GAME_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// `--variant <id>` supplied on the command line; selects the executable launch
/// target inside the install (for example `iv-ce` vs `eflc`).
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
pub(super) static CLI_VARIANT: OnceLock<String> = OnceLock::new();

/// `--launcher <exe>` supplied on the command line; wins over profile/config.
// scope: allow: a command-line value is recorded once at startup and read afterwards as immutable configuration
pub(super) static CLI_LAUNCHER: OnceLock<String> = OnceLock::new();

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

pub(super) fn configured_launcher() -> Option<&'static str>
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

/// Package folders configured for this invocation, searched before installed
/// and bundled package roots.
pub(crate) fn configured_package_roots() -> Vec<PathBuf>
{
    return settings().package_roots.clone();
}

pub(crate) fn configured_seven_zip() -> Option<PathBuf>
{
    if let Some(cli) = CLI_SEVEN_ZIP.get()
    {
        return Some(cli.clone());
    }
    return settings().seven_zip.clone();
}
