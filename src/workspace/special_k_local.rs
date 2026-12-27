//! Special K as a local wrapper: installing the proxy and its settings into a
//! profile's environment, recording it and restoring it at launch. Which proxy
//! and which settings a game needs is in its package (`special-k.toml`).

use crate::capabilities::package_store::SpecialKSpec;
use crate::prelude::*;
use sa_mod_manager_file_system::{write_bytes_atomic, write_text_atomic};

/// The manifest owner marker for both files.
pub(crate) const LOCAL_OWNER: &str = "special-k-local";
/// The byte-order mark every local Special K config starts with.
pub(crate) const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
/// One UTF-16 code unit is two bytes.
#[cfg(test)]
pub(crate) const UTF16_CODE_UNIT_BYTES: usize = 2;

/// Special K's own settings file. A wrapper does not read it, so an environment
/// that has one from an earlier version of the manager loses it.
const GLOBAL_CONFIG: &str = "SpecialK.ini";

#[derive(Clone, Copy)]
enum ConfigPolicy
{
    KeepExisting,
    Replace,
}

impl ConfigPolicy
{
    fn is_replacing(self) -> bool
    {
        return matches!(self, ConfigPolicy::Replace);
    }
}

/// Package files have either line end; Special K writes and expects this one.
fn with_windows_line_ends(text: &str) -> String
{
    return text.lines().flat_map(|line| return [line, "\r\n"]).collect();
}

fn utf16le_with_bom(text: &str) -> Vec<u8>
{
    let mut bytes = UTF16_LE_BOM.to_vec();
    for unit in text.encode_utf16()
    {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    return bytes;
}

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

#[derive(Clone, Debug)]
struct OverlayEntryInfo
{
    path: String,
    sha256: Option<String>,
    mod_id: Option<String>,
}

fn usage(message: impl Into<String>) -> AppError
{
    return AppError::Usage(message.into());
}

struct CoreHost;

impl CoreHost
{
    fn ensure_environment_profile(&self, game_root: &Path, profile_name: &str) -> Result<(), String>
    {
        let profile = load_profile_for_edit(game_root, profile_name)
            .map_err(|error| error.to_string())?;
        if profile_deployment(&profile) != DeploymentMode::Environment
        {
            return Err(
                "the local Special K wrapper is installed into an environment; set this profile to environment mode first"
                    .to_string(),
            );
        }
        return Ok(());
    }

    fn environment_root(&self, game_root: &Path, profile_name: &str) -> PathBuf
    {
        return super::cow::environment_root(game_root, profile_name);
    }

    fn state_directory(&self, game_root: &Path) -> PathBuf
    {
        return state_directory(game_root);
    }

    fn overlay_entry(
        &self,
        game_root: &Path,
        profile_name: &str,
        relative_path: &str,
    ) -> Option<OverlayEntryInfo>
    {
        return super::cow::environment_overlay_entry(game_root, profile_name, relative_path)
            .map(|entry| OverlayEntryInfo {
                path: entry.path,
                sha256: entry.sha256,
                mod_id: entry.mod_id,
            });
    }

    fn write_overlay(
        &self,
        game_root: &Path,
        profile_name: &str,
        relative_path: &str,
        bytes: &[u8],
        mod_id: &str,
    ) -> Result<(), String>
    {
        return super::cow::write_environment_overlay(super::cow::EnvironmentOverlay {
            game_root,
            profile_name,
            relative_path,
            bytes,
            mod_id,
        })
        .map(|_entry| ())
        .map_err(|error| error.to_string());
    }

    fn remove_overlay(
        &self,
        game_root: &Path,
        profile_name: &str,
        relative_path: &str,
        mod_id: &str,
    ) -> Result<(), String>
    {
        return super::cow::remove_environment_overlay(game_root, profile_name, relative_path, mod_id)
            .map(|_removed| ())
            .map_err(|error| error.to_string());
    }
}

/// What the package of the game says about its wrapper.
fn declared_wrapper(game_root: &Path) -> Result<SpecialKSpec, AppError>
{
    return crate::game::GameContext::resolve(game_root).special_k().ok_or_else(|| {
        return usage(format!(
            "no loaded package says how Special K is installed beside the game in {}",
            game_root.display()
        ));
    });
}

pub(crate) fn install_special_k_local(
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, AppError>
{
    let wrapper = declared_wrapper(game_root)?;
    let host = CoreHost;
    let chosen = special_k_root
        .map(|root| return crate::reporting::absolute_path(root.to_path_buf()))
        .or_else(|| return recorded_special_k_root(&host, game_root, profile_name));
    let mut status =
        install_overlays(&host, &wrapper, game_root, profile_name, chosen.as_deref(), ConfigPolicy::Replace)?;
    set_local_marker(
        &host,
        game_root,
        profile_name,
        LocalMarker::Present { wrapper: &wrapper, special_k_root: chosen.as_deref() },
    )?;
    status.enabled = true;
    return Ok(status);
}

pub(crate) fn remove_special_k_local(
    game_root: &Path,
    profile_name: &str,
) -> Result<SpecialKLocalStatus, AppError>
{
    let wrapper = declared_wrapper(game_root)?;
    let host = CoreHost;
    host.remove_overlay(game_root, profile_name, &wrapper.proxy, LOCAL_OWNER)
        .map_err(usage)?;
    host.remove_overlay(game_root, profile_name, GLOBAL_CONFIG, LOCAL_OWNER)
        .map_err(usage)?;
    let config_path = host.environment_root(game_root, profile_name).join(&wrapper.config);
    if fs::metadata(&config_path).is_ok()
    {
        fs::remove_file(&config_path)
            .map_err(|error| usage(format!("remove {}: {error}", config_path.display())))?;
    }
    set_local_marker(&host, game_root, profile_name, LocalMarker::Absent)?;
    return special_k_local_status_with(&host, &wrapper, game_root, profile_name, None);
}

pub(crate) fn special_k_local_status(
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, AppError>
{
    let wrapper = declared_wrapper(game_root)?;
    let host = CoreHost;
    let recorded = recorded_special_k_root(&host, game_root, profile_name);
    return special_k_local_status_with(&host, &wrapper, game_root, profile_name, special_k_root.or(recorded.as_deref()));
}

fn special_k_local_status_with(
    host: &CoreHost,
    wrapper: &SpecialKSpec,
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, AppError>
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
        .map(|root| root.join(&wrapper.payload))
        .filter(|path| path.is_file())
        .map(|path| path.display().to_string());
    let proxy = host
        .overlay_entry(game_root, profile_name, &wrapper.proxy)
        .map(|entry| entry.path);
    let config = host
        .environment_root(game_root, profile_name)
        .join(&wrapper.config)
        .is_file()
        .then(|| return wrapper.config.clone());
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

/// Put the wrapper back when the profile has one. A profile without one asks
/// nothing of any package.
pub(crate) fn ensure_for_launch(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    let host = CoreHost;
    if !is_local_enabled(&host, game_root, profile_name)
    {
        return Ok(());
    }
    let recorded = recorded_special_k_root(&host, game_root, profile_name);
    let wrapper = declared_wrapper(game_root)?;
    install_overlays(&host, &wrapper, game_root, profile_name, recorded.as_deref(), ConfigPolicy::KeepExisting)?;
    return Ok(());
}

fn install_overlays(
    host: &CoreHost,
    wrapper: &SpecialKSpec,
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
    policy: ConfigPolicy,
) -> Result<SpecialKLocalStatus, AppError>
{
    host.ensure_environment_profile(game_root, profile_name)
        .map_err(usage)?;
    let environment_root = host.environment_root(game_root, profile_name);
    if !environment_root.is_dir()
    {
        return Err(usage(format!(
            "environment for `{profile_name}` is not built; run `environment build {profile_name}` first"
        )));
    }
    let special_k_root = resolve_special_k_root(special_k_root)?;
    let source = special_k_root.join(&wrapper.payload);
    if !source.is_file()
    {
        return Err(usage(format!(
            "the Special K file for this game is missing: {}",
            source.display()
        )));
    }
    let source_hash = sha256_file(&source)
        .map_err(|error| usage(format!("hash {}: {error}", source.display())))?;
    let existing_proxy = host.overlay_entry(game_root, profile_name, &wrapper.proxy);
    refuse_foreign_overlay(&environment_root, &wrapper.proxy, existing_proxy.as_ref())?;
    let proxy_ready = existing_proxy.as_ref().is_some_and(|entry| {
        entry.mod_id.as_deref() == Some(LOCAL_OWNER)
            && entry.sha256.as_deref() == Some(source_hash.as_str())
            && environment_root.join(&wrapper.proxy).is_file()
    });
    if !proxy_ready
    {
        let bytes = fs::read(&source)
            .map_err(|error| usage(format!("read {}: {error}", source.display())))?;
        host.write_overlay(game_root, profile_name, &wrapper.proxy, &bytes, LOCAL_OWNER)
            .map_err(usage)?;
    }
    host.remove_overlay(game_root, profile_name, GLOBAL_CONFIG, LOCAL_OWNER)
        .map_err(usage)?;
    let legacy_config = environment_root.join(GLOBAL_CONFIG);
    if legacy_config.is_file()
    {
        fs::remove_file(&legacy_config)
            .map_err(|error| usage(format!("remove {}: {error}", legacy_config.display())))?;
    }
    let config_path = environment_root.join(&wrapper.config);
    if policy.is_replacing() || !config_path.is_file()
    {
        write_bytes_atomic(&config_path, &utf16le_with_bom(&with_windows_line_ends(&wrapper.settings)))
            .map_err(|error| usage(format!("write {}: {error}", config_path.display())))?;
    }
    return special_k_local_status_with(host, wrapper, game_root, profile_name, Some(&special_k_root));
}

fn refuse_foreign_overlay(
    environment_root: &Path,
    relative_path: &str,
    existing: Option<&OverlayEntryInfo>,
) -> Result<(), AppError>
{
    if existing.is_some_and(|entry| entry.mod_id.as_deref() == Some(LOCAL_OWNER))
    {
        return Ok(());
    }
    if environment_root.join(relative_path).exists()
    {
        return Err(usage(format!(
            "the environment already has {relative_path}; remove it (or the mod providing it) before installing the Special K local wrapper"
        )));
    }
    return Ok(());
}

fn resolve_special_k_root(special_k_root: Option<&Path>) -> Result<PathBuf, AppError>
{
    if let Some(root) = special_k_root
    {
        if root.is_dir()
        {
            return Ok(root.to_path_buf());
        }
        return Err(usage(format!(
            "Special K folder not found: {}",
            root.display()
        )));
    }
    return super::special_k::default_special_k_roots()
        .into_iter()
        .find(|path| path.is_dir())
        .ok_or_else(|| return usage("Special K was not found; install it or pass `--root <folder>`"));
}

const LOCAL_MARKER_VERSION: u32 = 1;
/// The marker's field for the Special K folder named at install.
const MARKER_SPECIAL_K_ROOT: &str = "special_k_root";

fn local_marker_path(host: &CoreHost, game_root: &Path, profile_name: &str) -> PathBuf
{
    return host
        .state_directory(game_root)
        .join("special-k")
        .join(format!("{}.json", safe_name(profile_name)));
}

fn is_local_enabled(host: &CoreHost, game_root: &Path, profile_name: &str) -> bool
{
    return local_marker_path(host, game_root, profile_name).is_file();
}

/// The Special K folder the wrapper was installed from, when one was named and
/// it is still there. Without it the standard folders are searched.
fn recorded_special_k_root(host: &CoreHost, game_root: &Path, profile_name: &str) -> Option<PathBuf>
{
    let text = read_capped(&local_marker_path(host, game_root, profile_name), MAX_CONTROL_FILE_BYTES).ok()?;
    let marker: serde_json::Value = serde_json::from_str(&text).ok()?;
    let root = PathBuf::from(marker.get(MARKER_SPECIAL_K_ROOT)?.as_str()?);
    return root.is_dir().then_some(root);
}

#[derive(Clone, Copy)]
enum LocalMarker<'install>
{
    /// Installed, from the folder the person named if they named one.
    Present { wrapper: &'install SpecialKSpec, special_k_root: Option<&'install Path> },
    Absent,
}

fn set_local_marker(
    host: &CoreHost,
    game_root: &Path,
    profile_name: &str,
    state: LocalMarker<'_>,
) -> Result<(), AppError>
{
    let path = local_marker_path(host, game_root, profile_name);
    let LocalMarker::Present { wrapper, special_k_root } = state else
    {
        if path.is_file()
        {
            fs::remove_file(&path)
                .map_err(|error| usage(format!("remove {}: {error}", path.display())))?;
        }
        return Ok(());
    };
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)
            .map_err(|error| usage(format!("create {}: {error}", parent.display())))?;
    }
    let document = serde_json::json!({
        "version": LOCAL_MARKER_VERSION,
        "proxy": &wrapper.proxy,
        "config": &wrapper.config,
        MARKER_SPECIAL_K_ROOT: special_k_root.map(|root| return root.display().to_string()),
    });
    let text = serde_json::to_string_pretty(&document)
        .map_err(|error| usage(format!("serialize Special K marker: {error}")))?;
    return write_text_atomic(&path, &format!("{text}\n"))
        .map_err(|error| usage(format!("write {}: {error}", path.display())));
}

#[cfg(test)]
mod tests;
