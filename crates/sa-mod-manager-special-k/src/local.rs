//! The manager-owned local Special K wrapper: installing the proxy and tuned
//! config into a profile's environment, recording it and restoring it at launch.

use crate::local_config::{
    ConfigPolicy, LOCAL_CONFIG, LOCAL_OWNER, LOCAL_PROXY, SPECIAL_K_32, SPECIAL_K_SA_INI,
    utf16le_with_bom,
};
use crate::default_special_k_roots;
use crate::SpecialKError;
use sa_mod_manager_content_identity::{safe_name, sha256_file};
use sa_mod_manager_file_system::{write_bytes_atomic, write_text_atomic};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// The environment overlay facts the local wrapper needs from the host.
#[derive(Clone, Debug)]
pub struct OverlayEntryInfo
{
    pub path: String,
    pub sha256: Option<String>,
    pub mod_id: Option<String>,
}

/// Host operations the local wrapper needs: the profile's environment root,
/// overlay manifest entries/read/write/remove and the manager state folder.
pub trait LocalEnvironmentHost
{
    fn ensure_environment_profile(&self, game_root: &Path, profile_name: &str) -> Result<(), String>;
    fn environment_root(&self, game_root: &Path, profile_name: &str) -> PathBuf;
    fn state_directory(&self, game_root: &Path) -> PathBuf;
    fn overlay_entry(
        &self,
        game_root: &Path,
        profile_name: &str,
        relative_path: &str,
    ) -> Option<OverlayEntryInfo>;
    fn write_overlay(
        &self,
        game_root: &Path,
        profile_name: &str,
        relative_path: &str,
        bytes: &[u8],
        mod_id: &str,
    ) -> Result<(), String>;
    fn remove_overlay(
        &self,
        game_root: &Path,
        profile_name: &str,
        relative_path: &str,
        mod_id: &str,
    ) -> Result<(), String>;
}

#[derive(Clone, Debug, Serialize)]
pub struct SpecialKLocalStatus
{
    pub profile: String,
    pub enabled: bool,
    pub environment_root: Option<String>,
    pub source: Option<String>,
    pub proxy: Option<String>,
    pub config: Option<String>,
    pub installed: bool,
}

/// Turn the local wrapper on for a profile: install the proxy and config, then
/// remember the choice so a rebuild or launch reinstalls it.
pub fn install_special_k_local(
    host: &dyn LocalEnvironmentHost,
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, SpecialKError>
{
    let mut status = install_overlays(host, game_root, profile_name, special_k_root, ConfigPolicy::Replace)?;
    set_local_marker(host, game_root, profile_name, LocalMarker::Present)?;
    status.enabled = true;
    return Ok(status);
}

/// Turn the local wrapper off and remove the files the manager installed.
pub fn remove_special_k_local(
    host: &dyn LocalEnvironmentHost,
    game_root: &Path,
    profile_name: &str,
) -> Result<SpecialKLocalStatus, SpecialKError>
{
    host.remove_overlay(game_root, profile_name, LOCAL_PROXY, LOCAL_OWNER)
        .map_err(SpecialKError::usage)?;
    // Older builds wrote the config as SpecialK.ini; remove that manager-owned
    // entry when it is present.
    host.remove_overlay(game_root, profile_name, "SpecialK.ini", LOCAL_OWNER)
        .map_err(SpecialKError::usage)?;
    let config_path = host.environment_root(game_root, profile_name).join(LOCAL_CONFIG);
    if config_path.is_file()
    {
        fs::remove_file(&config_path)
            .map_err(|error| SpecialKError::usage(format!("remove {}: {error}", config_path.display())))?;
    }
    set_local_marker(host, game_root, profile_name, LocalMarker::Absent)?;
    return special_k_local_status(host, game_root, profile_name, None);
}

/// The status shown by `sk local status`.
pub fn special_k_local_status(
    host: &dyn LocalEnvironmentHost,
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, SpecialKError>
{
    let environment_root = host.environment_root(game_root, profile_name);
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
    let proxy = host
        .overlay_entry(game_root, profile_name, LOCAL_PROXY)
        .map(|entry| entry.path);
    // The config is deliberately not a manifest entry: Special K rewrites it
    // with hook caches, and verification treats a non-executable file as a
    // non-blocking unexpected file.
    let config = host
        .environment_root(game_root, profile_name)
        .join(LOCAL_CONFIG)
        .is_file()
        .then(|| LOCAL_CONFIG.to_string());
    let installed = proxy.is_some() && config.is_some();
    return Ok(SpecialKLocalStatus {
        profile: profile_name.to_string(),
        enabled: is_local_enabled(host, game_root, profile_name),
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
pub fn ensure_for_launch(
    host: &dyn LocalEnvironmentHost,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), SpecialKError>
{
    if !is_local_enabled(host, game_root, profile_name)
    {
        return Ok(());
    }
    install_overlays(host, game_root, profile_name, None, ConfigPolicy::KeepExisting)?;
    return Ok(());
}

fn install_overlays(
    host: &dyn LocalEnvironmentHost,
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
    policy: ConfigPolicy,
) -> Result<SpecialKLocalStatus, SpecialKError>
{
    host.ensure_environment_profile(game_root, profile_name)
        .map_err(SpecialKError::usage)?;
    let environment_root = host.environment_root(game_root, profile_name);
    if !environment_root.is_dir()
    {
        return Err(SpecialKError::usage(format!(
            "environment for `{profile_name}` is not built; run `environment build {profile_name}` first"
        )));
    }
    let special_k_root = resolve_special_k_root(special_k_root)?;
    let source = special_k_root.join(SPECIAL_K_32);
    if !source.is_file()
    {
        return Err(SpecialKError::usage(format!(
            "Special K's 32-bit payload is missing: {}",
            source.display()
        )));
    }
    let source_hash = sha256_file(&source).map_err(|error| {
        SpecialKError::usage(format!("hash {}: {error}", source.display()))
    })?;
    let existing_proxy = host.overlay_entry(game_root, profile_name, LOCAL_PROXY);
    refuse_foreign_overlay(&environment_root, LOCAL_PROXY, existing_proxy.as_ref())?;
    let proxy_ready = existing_proxy.as_ref().is_some_and(|entry| {
        entry.mod_id.as_deref() == Some(LOCAL_OWNER)
            && entry.sha256.as_deref() == Some(source_hash.as_str())
            && environment_root.join(LOCAL_PROXY).is_file()
    });
    if !proxy_ready
    {
        let bytes = fs::read(&source)
            .map_err(|error| SpecialKError::usage(format!("read {}: {error}", source.display())))?;
        host.write_overlay(game_root, profile_name, LOCAL_PROXY, &bytes, LOCAL_OWNER)
            .map_err(SpecialKError::usage)?;
    }
    // Older builds installed the config under SpecialK.ini, which a local
    // install never reads. Remove that manager-owned overlay and file.
    host.remove_overlay(game_root, profile_name, "SpecialK.ini", LOCAL_OWNER)
        .map_err(SpecialKError::usage)?;
    let legacy_config = environment_root.join("SpecialK.ini");
    if legacy_config.is_file()
    {
        fs::remove_file(&legacy_config)
            .map_err(|error| SpecialKError::usage(format!("remove {}: {error}", legacy_config.display())))?;
    }
    // The local config is <DLL-name>.ini. It is not a manifest entry because
    // Special K rewrites it; an explicit install replaces it with the tuned
    // defaults, while a later launch leaves SK's updated copy alone.
    let config_path = environment_root.join(LOCAL_CONFIG);
    if policy.is_replacing() || !config_path.is_file()
    {
        write_bytes_atomic(&config_path, &utf16le_with_bom(SPECIAL_K_SA_INI))
            .map_err(|error| SpecialKError::usage(format!("write {}: {error}", config_path.display())))?;
    }
    return special_k_local_status(host, game_root, profile_name, Some(&special_k_root));
}

/// Do not overwrite a file the environment already has unless the manager
/// recorded it as its own. An ENB/ReShade `d3d9.dll` or a hand-written
/// `SpecialK.ini` is the user's, not the wrapper's.
fn refuse_foreign_overlay(
    environment_root: &Path,
    relative_path: &str,
    existing: Option<&OverlayEntryInfo>,
) -> Result<(), SpecialKError>
{
    if existing.is_some_and(|entry| entry.mod_id.as_deref() == Some(LOCAL_OWNER))
    {
        return Ok(());
    }
    if environment_root.join(relative_path).exists()
    {
        return Err(SpecialKError::usage(format!(
            "the environment already has {relative_path}; remove it (or the mod providing it) before installing the Special K local wrapper"
        )));
    }
    return Ok(());
}

fn resolve_special_k_root(special_k_root: Option<&Path>) -> Result<PathBuf, SpecialKError>
{
    if let Some(root) = special_k_root
    {
        if root.is_dir()
        {
            return Ok(root.to_path_buf());
        }
        return Err(SpecialKError::usage(format!(
            "Special K folder not found: {}",
            root.display()
        )));
    }
    return default_special_k_roots()
        .into_iter()
        .find(|path| path.is_dir())
        .ok_or_else(|| {
            SpecialKError::usage("Special K was not found; install it or pass `--root <folder>`")
        });
}

const LOCAL_MARKER_VERSION: u32 = 1;

fn local_marker_path(host: &dyn LocalEnvironmentHost, game_root: &Path, profile_name: &str) -> PathBuf
{
    return host
        .state_directory(game_root)
        .join("special-k")
        .join(format!("{}.json", safe_name(profile_name)));
}

fn is_local_enabled(host: &dyn LocalEnvironmentHost, game_root: &Path, profile_name: &str) -> bool
{
    return local_marker_path(host, game_root, profile_name).is_file();
}

#[derive(Clone, Copy)]
enum LocalMarker
{
    Present,
    Absent,
}

fn set_local_marker(
    host: &dyn LocalEnvironmentHost,
    game_root: &Path,
    profile_name: &str,
    state: LocalMarker,
) -> Result<(), SpecialKError>
{
    let path = local_marker_path(host, game_root, profile_name);
    if matches!(state, LocalMarker::Absent)
    {
        if path.is_file()
        {
            fs::remove_file(&path)
                .map_err(|error| SpecialKError::usage(format!("remove {}: {error}", path.display())))?;
        }
        return Ok(());
    }
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)
            .map_err(|error| SpecialKError::usage(format!("create {}: {error}", parent.display())))?;
    }
    let document = serde_json::json!({
        "version": LOCAL_MARKER_VERSION,
        "proxy": LOCAL_PROXY,
        "config": LOCAL_CONFIG,
    });
    let text = serde_json::to_string_pretty(&document)
        .map_err(|error| SpecialKError::usage(format!("serialize Special K marker: {error}")))?;
    return write_text_atomic(&path, &format!("{text}\n"))
        .map_err(|error| SpecialKError::usage(format!("write {}: {error}", path.display())));
}
