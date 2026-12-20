use crate::prelude::*;

mod overlay_install;
mod enable_marker;
mod tuned_config;

use self::overlay_install::{install_overlays, resolve_special_k_root};
use self::enable_marker::{is_local_enabled, set_local_marker, LocalMarker};
use self::tuned_config::{SPECIAL_K_SA_INI, ConfigPolicy, utf16le_with_bom};
#[cfg(test)]
use self::tuned_config::{UTF16_CODE_UNIT_BYTES, UTF16_LE_BOM};

use sa_mod_manager_special_k::{LOCAL_CONFIG, LOCAL_OWNER, LOCAL_PROXY, SPECIAL_K_32};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SpecialKLocalStatus
{
    pub(crate) profile: String,
    pub(crate) enabled: bool,
    pub(crate) environment_root: Option<String>,
    pub(crate) source: Option<String>,
    pub(crate) proxy: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) installed: bool,
}

/// Turn the local wrapper on for a profile: install the proxy and config, then
/// remember the choice so a rebuild or launch reinstalls it.
pub(crate) fn install_special_k_local(
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, AppError>
{
    let mut status = install_overlays(
        game_root,
        profile_name,
        special_k_root,
        ConfigPolicy::Replace,
    )?;
    set_local_marker(game_root, profile_name, LocalMarker::Present)?;
    status.enabled = true;
    return Ok(status);
}

/// Turn the local wrapper off and remove the files the manager installed.
pub(crate) fn remove_special_k_local(
    game_root: &Path,
    profile_name: &str,
) -> Result<SpecialKLocalStatus, AppError>
{
    super::cow::remove_environment_overlay(game_root, profile_name, LOCAL_PROXY, LOCAL_OWNER)?;
    // Older builds wrote the config as SpecialK.ini; remove that manager-owned
    // entry when it is present.
    super::cow::remove_environment_overlay(game_root, profile_name, "SpecialK.ini", LOCAL_OWNER)?;
    let config_path = super::cow::environment_root(game_root, profile_name).join(LOCAL_CONFIG);
    if config_path.is_file()
    {
        fs::remove_file(&config_path)
            .with_context(|| format!("remove {}", config_path.display()))?;
    }
    set_local_marker(game_root, profile_name, LocalMarker::Absent)?;
    return special_k_local_status(game_root, profile_name, None);
}

/// The status shown by `sk local status`.
pub(crate) fn special_k_local_status(
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, AppError>
{
    let environment_root = super::cow::environment_root(game_root, profile_name);
    let environment_root = if environment_root.is_dir()
    {
        Some(environment_root.display().to_string())
    }
    else
    {
        None
    };
    let source = resolve_special_k_root(special_k_root)
        .ok()
        .map(|root| root.join(SPECIAL_K_32))
        .filter(|path| path.is_file())
        .map(|path| path.display().to_string());
    let proxy = super::cow::environment_overlay_entry(game_root, profile_name, LOCAL_PROXY)
        .map(|entry| entry.path);
    // The config is deliberately not a manifest entry: Special K rewrites it
    // with hook caches, and verification treats a non-executable file as a
    // non-blocking unexpected file.
    let config = super::cow::environment_root(game_root, profile_name)
        .join(LOCAL_CONFIG)
        .is_file()
        .then(|| LOCAL_CONFIG.to_string());
    let installed = proxy.is_some() && config.is_some();
    return Ok(SpecialKLocalStatus {
        profile: profile_name.to_string(),
        enabled: is_local_enabled(game_root, profile_name),
        environment_root,
        source,
        proxy,
        config,
        installed,
    });
}

/// Called before an environment launch. An enabled profile whose environment
/// was rebuilt (a new, empty manifest) gets the wrapper restored before the
/// launch check runs.
pub(crate) fn ensure_for_launch(
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    if !is_local_enabled(game_root, profile_name)
    {
        return Ok(());
    }
    install_overlays(game_root, profile_name, None, ConfigPolicy::KeepExisting)?;
    return Ok(());
}

#[cfg(test)]
mod tests;
