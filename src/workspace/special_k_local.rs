//! Host adapter for the GTA San Andreas Special K local wrapper: installing the
//! proxy and tuned config into a profile's environment, recording it and
//! restoring it at launch.

use crate::prelude::*;
use sa_mod_manager_file_system::{write_bytes_atomic, write_text_atomic};

/// The proxy name Special K's local install uses for a DirectX 9 game.
pub(crate) const LOCAL_PROXY: &str = "d3d9.dll";
/// The per-DLL configuration Special K reads for a local install.
pub(crate) const LOCAL_CONFIG: &str = "d3d9.ini";
/// The manifest owner marker for both files.
pub(crate) const LOCAL_OWNER: &str = "special-k-local";
/// The 32-bit Special K payload; GTA San Andreas is a 32-bit game.
pub(crate) const SPECIAL_K_32: &str = "SpecialK32.dll";
/// The byte-order mark every local Special K config starts with.
pub(crate) const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
/// One UTF-16 code unit is two bytes.
#[cfg(test)]
pub(crate) const UTF16_CODE_UNIT_BYTES: usize = 2;

/// A tuned local-install configuration for GTA San Andreas.
pub(crate) const SPECIAL_K_SA_INI: &str = "\
[Compatibility.General]\r
AsyncInit=false\r
RehookLoadLibrary=false\r
\r
[SpecialK.System]\r
Silent=false\r
UseCrashHandler=true\r
EnableCrashSuppression=false\r
\r
[API.Hook]\r
ddraw=false\r
d3d8=false\r
d3d9=true\r
d3d9ex=false\r
d3d11=false\r
d3d12=false\r
\r
[Textures.D3D11]\r
Cache=false\r
\r
[D3D11.Hooks]\r
EnableGlobalCache=false\r
EnableLocalCache=false\r
\r
[DXGI.Hooks]\r
EnableGlobalCache=false\r
EnableLocalCache=false\r
\r
[Steam.System]\r
AutoInjectSteamAPI=false\r
ForceLoadSteamAPI=false\r
PreLoadSteamClient=false\r
PreLoadSteamOverlay=false\r
\r
[Steam.Log]\r
Silent=true\r
";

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

fn ensure_special_k_local(game_root: &Path) -> Result<(), AppError>
{
    super::special_k::special_k_plugin(Some(game_root))?;
    return Ok(());
}

pub(crate) fn install_special_k_local(
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, AppError>
{
    ensure_special_k_local(game_root)?;
    let host = CoreHost;
    let chosen = special_k_root
        .map(|root| return crate::reporting::absolute_path(root.to_path_buf()))
        .or_else(|| return recorded_special_k_root(&host, game_root, profile_name));
    let mut status =
        install_overlays(&host, game_root, profile_name, chosen.as_deref(), ConfigPolicy::Replace)?;
    set_local_marker(
        &host,
        game_root,
        profile_name,
        LocalMarker::Present { special_k_root: chosen.as_deref() },
    )?;
    status.enabled = true;
    return Ok(status);
}

pub(crate) fn remove_special_k_local(
    game_root: &Path,
    profile_name: &str,
) -> Result<SpecialKLocalStatus, AppError>
{
    ensure_special_k_local(game_root)?;
    let host = CoreHost;
    host.remove_overlay(game_root, profile_name, LOCAL_PROXY, LOCAL_OWNER)
        .map_err(usage)?;
    host.remove_overlay(game_root, profile_name, "SpecialK.ini", LOCAL_OWNER)
        .map_err(usage)?;
    let config_path = host.environment_root(game_root, profile_name).join(LOCAL_CONFIG);
    if fs::metadata(&config_path).is_ok()
    {
        fs::remove_file(&config_path)
            .map_err(|error| usage(format!("remove {}: {error}", config_path.display())))?;
    }
    set_local_marker(&host, game_root, profile_name, LocalMarker::Absent)?;
    return special_k_local_status_with(&host, game_root, profile_name, None);
}

pub(crate) fn special_k_local_status(
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
) -> Result<SpecialKLocalStatus, AppError>
{
    ensure_special_k_local(game_root)?;
    let host = CoreHost;
    let recorded = recorded_special_k_root(&host, game_root, profile_name);
    return special_k_local_status_with(&host, game_root, profile_name, special_k_root.or(recorded.as_deref()));
}

fn special_k_local_status_with(
    host: &CoreHost,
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
        .map(|root| root.join(SPECIAL_K_32))
        .filter(|path| path.is_file())
        .map(|path| path.display().to_string());
    let proxy = host
        .overlay_entry(game_root, profile_name, LOCAL_PROXY)
        .map(|entry| entry.path);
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

pub(crate) fn ensure_for_launch(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    ensure_special_k_local(game_root)?;
    let host = CoreHost;
    if !is_local_enabled(&host, game_root, profile_name)
    {
        return Ok(());
    }
    let recorded = recorded_special_k_root(&host, game_root, profile_name);
    install_overlays(&host, game_root, profile_name, recorded.as_deref(), ConfigPolicy::KeepExisting)?;
    return Ok(());
}

fn install_overlays(
    host: &CoreHost,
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
    let source = special_k_root.join(SPECIAL_K_32);
    if !source.is_file()
    {
        return Err(usage(format!(
            "Special K's 32-bit payload is missing: {}",
            source.display()
        )));
    }
    let source_hash = sha256_file(&source)
        .map_err(|error| usage(format!("hash {}: {error}", source.display())))?;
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
            .map_err(|error| usage(format!("read {}: {error}", source.display())))?;
        host.write_overlay(game_root, profile_name, LOCAL_PROXY, &bytes, LOCAL_OWNER)
            .map_err(usage)?;
    }
    host.remove_overlay(game_root, profile_name, "SpecialK.ini", LOCAL_OWNER)
        .map_err(usage)?;
    let legacy_config = environment_root.join("SpecialK.ini");
    if legacy_config.is_file()
    {
        fs::remove_file(&legacy_config)
            .map_err(|error| usage(format!("remove {}: {error}", legacy_config.display())))?;
    }
    let config_path = environment_root.join(LOCAL_CONFIG);
    if policy.is_replacing() || !config_path.is_file()
    {
        write_bytes_atomic(&config_path, &utf16le_with_bom(SPECIAL_K_SA_INI))
            .map_err(|error| usage(format!("write {}: {error}", config_path.display())))?;
    }
    return special_k_local_status_with(host, game_root, profile_name, Some(&special_k_root));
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
    Present { special_k_root: Option<&'install Path> },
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
    let LocalMarker::Present { special_k_root } = state else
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
        "proxy": LOCAL_PROXY,
        "config": LOCAL_CONFIG,
        MARKER_SPECIAL_K_ROOT: special_k_root.map(|root| return root.display().to_string()),
    });
    let text = serde_json::to_string_pretty(&document)
        .map_err(|error| usage(format!("serialize Special K marker: {error}")))?;
    return write_text_atomic(&path, &format!("{text}\n"))
        .map_err(|error| usage(format!("write {}: {error}", path.display())));
}

#[cfg(test)]
mod tests;
