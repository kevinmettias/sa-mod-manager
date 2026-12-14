use crate::prelude::*;

/// The proxy name Special K's local install uses for a DirectX 9 game.
const LOCAL_PROXY: &str = "d3d9.dll";
/// The per-DLL configuration Special K reads for a local install. It is named
/// after the proxy DLL, not `SpecialK.ini` (which belongs to the global mode).
const LOCAL_CONFIG: &str = "d3d9.ini";
/// The manifest owner marker for both files.
const LOCAL_OWNER: &str = "special-k-local";
/// The 32-bit Special K payload; GTA San Andreas is a 32-bit game.
const SPECIAL_K_32: &str = "SpecialK32.dll";
/// The marker recording that this profile asked for the local wrapper.
const LOCAL_MARKER_VERSION: u32 = 1;

/// A tuned local-install configuration for GTA San Andreas. The stock SKIF
/// profile has `d3d9=false` (the game's API) while hooking D3D11/DDraw, and its
/// D3D11 hook engine reported corrupted hooks before the crash. This config
/// hooks only D3D9, leaves the unrelated APIs alone, and keeps SK's Steam
/// enhancements off the non-Steam executable.
const SPECIAL_K_SA_INI: &str = "\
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

fn install_overlays(
    game_root: &Path,
    profile_name: &str,
    special_k_root: Option<&Path>,
    policy: ConfigPolicy,
) -> Result<SpecialKLocalStatus, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    if profile_deployment(&profile) != DeploymentMode::Environment
    {
        return Err(usage_error(
            "the local Special K wrapper is installed into an environment; set this profile to environment mode first",
        ));
    }
    let environment_root = super::cow::environment_root(game_root, profile_name);
    if !environment_root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is not built; run `environment build {profile_name}` first"
        )));
    }
    let special_k_root = resolve_special_k_root(special_k_root)?;
    let source = special_k_root.join(SPECIAL_K_32);
    if !source.is_file()
    {
        return Err(AppError::Usage(format!(
            "Special K's 32-bit payload is missing: {}",
            source.display()
        )));
    }
    let source_hash = sha256_file(&source)?;
    let existing_proxy = super::cow::environment_overlay_entry(game_root, profile_name, LOCAL_PROXY);
    refuse_foreign_overlay(
        &environment_root,
        LOCAL_PROXY,
        existing_proxy.as_ref(),
    )?;
    let proxy_ready = existing_proxy.as_ref().is_some_and(|entry| {
        entry.mod_id.as_deref() == Some(LOCAL_OWNER)
            && entry.sha256.as_deref() == Some(source_hash.as_str())
            && environment_root.join(LOCAL_PROXY).is_file()
    });
    if !proxy_ready
    {
        let bytes = fs::read(&source)
            .with_context(|| format!("read {}", source.display()))?;
        super::cow::write_environment_overlay(super::cow::EnvironmentOverlay {
            game_root,
            profile_name,
            relative_path: LOCAL_PROXY,
            bytes: &bytes,
            mod_id: LOCAL_OWNER,
        })?;
    }
    // Older builds installed the config under SpecialK.ini, which a local
    // install never reads. Remove that manager-owned overlay and file.
    super::cow::remove_environment_overlay(game_root, profile_name, "SpecialK.ini", LOCAL_OWNER)?;
    let legacy_config = environment_root.join("SpecialK.ini");
    if legacy_config.is_file()
    {
        fs::remove_file(&legacy_config)
            .with_context(|| format!("remove {}", legacy_config.display()))?;
    }
    // The local config is <DLL-name>.ini. It is not a manifest entry because
    // Special K rewrites it; an explicit install replaces it with the tuned
    // defaults, while a later launch leaves SK's updated copy alone.
    let config_path = environment_root.join(LOCAL_CONFIG);
    if policy.is_replacing() || !config_path.is_file()
    {
        write_bytes_atomic(&config_path, &utf16le_with_bom(SPECIAL_K_SA_INI))?;
    }
    return special_k_local_status(game_root, profile_name, Some(&special_k_root));
}

/// Do not overwrite a file the environment already has unless the manager
/// recorded it as its own. An ENB/ReShade `d3d9.dll` or a hand-written
/// `SpecialK.ini` is the user's, not the wrapper's.
fn refuse_foreign_overlay(
    environment_root: &Path,
    relative_path: &str,
    existing: Option<&super::cow::CowEntry>,
) -> Result<(), AppError>
{
    if existing.is_some_and(|entry| entry.mod_id.as_deref() == Some(LOCAL_OWNER))
    {
        return Ok(());
    }
    if environment_root.join(relative_path).exists()
    {
        return Err(AppError::Usage(format!(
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
        return Err(usage_error(&format!(
            "Special K folder not found: {}",
            root.display()
        )));
    }
    return default_special_k_roots()
        .into_iter()
        .find(|path| path.is_dir())
        .ok_or_else(|| {
            AppError::Usage(
                "Special K was not found; install it or pass `--root <folder>`"
                    .to_string(),
            )
        });
}

fn local_marker_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("special-k")
        .join(format!("{}.json", safe_name(profile_name)));
}

fn is_local_enabled(game_root: &Path, profile_name: &str) -> bool
{
    return local_marker_path(game_root, profile_name).is_file();
}

fn set_local_marker(
    game_root: &Path,
    profile_name: &str,
    state: LocalMarker,
) -> Result<(), AppError>
{
    let path = local_marker_path(game_root, profile_name);
    if state.is_absent()
    {
        if path.is_file()
        {
            fs::remove_file(&path)
                .with_context(|| format!("remove {}", path.display()))?;
        }
        return Ok(());
    }
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let document = serde_json::json!({
        "version": LOCAL_MARKER_VERSION,
        "proxy": LOCAL_PROXY,
        "config": LOCAL_CONFIG,
    });
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize Special K marker: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

/// The byte-order mark every local Special K config starts with.
const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
/// One UTF-16 code unit is two bytes.
#[cfg(test)]
const UTF16_CODE_UNIT_BYTES: usize = 2;

/// Whether an install replaces an existing local config.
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

/// Whether the local marker file is being created or removed.
#[derive(Clone, Copy)]
enum LocalMarker
{
    Present,
    Absent,
}

impl LocalMarker
{
    fn is_absent(self) -> bool
    {
        return matches!(self, LocalMarker::Absent);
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
#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    use std::env;

    #[test]
    fn a_local_wrapper_is_installed_recorded_and_removed()
    {
        let root = fixture_root("install");
        let profile = "save-july-2026";
        write_environment_fixture(&root, profile);
        let special_k = root.join("SpecialK");
        fs::create_dir_all(&special_k).fixture("create Special K");
        fs::write(special_k.join(SPECIAL_K_32), b"fake-special-k-32")
            .fixture("write Special K payload");

        let status = install_special_k_local(&root, profile, Some(&special_k))
            .fixture("install local wrapper");
        assert!(status.enabled);
        assert!(status.installed);
        assert_eq!(status.proxy.as_deref(), Some(LOCAL_PROXY));
        assert_eq!(status.config.as_deref(), Some(LOCAL_CONFIG));

        let environment = super::super::cow::environment_root(&root, profile);
        assert_eq!(
            fs::read(environment.join(LOCAL_PROXY)).fixture("read proxy"),
            b"fake-special-k-32"
        );
        let config = fs::read(environment.join(LOCAL_CONFIG)).fixture("read config");
        assert_eq!(
            &config[..UTF16_CODE_UNIT_BYTES],
            &UTF16_LE_BOM
        );
        let config_text = String::from_utf16_lossy(
            &config[UTF16_CODE_UNIT_BYTES..]
                .as_chunks::<UTF16_CODE_UNIT_BYTES>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect::<Vec<u16>>(),
        );
        assert!(config_text.contains("d3d9=true"), "{config_text}");
        assert!(config_text.contains("d3d11=false"), "{config_text}");
        assert!(config_text.contains("AutoInjectSteamAPI=false"), "{config_text}");

        let manifest = super::super::cow::environment_overlay_entry(
            &root,
            profile,
            LOCAL_PROXY,
        )
        .fixture("proxy manifest entry");
        assert_eq!(manifest.mod_id.as_deref(), Some(LOCAL_OWNER));
        // The config is SK-owned after launch, so it is not a manifest entry;
        // the proxy is the manager-owned, verified file.
        assert!(
            super::super::cow::environment_overlay_entry(&root, profile, LOCAL_CONFIG).is_none()
        );
        assert!(!environment.join("SpecialK.ini").exists());

        let status = remove_special_k_local(&root, profile).fixture("remove local wrapper");
        assert!(!status.enabled);
        assert!(!status.installed);
        assert!(!environment.join(LOCAL_PROXY).exists());
        assert!(!environment.join(LOCAL_CONFIG).exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_enabled_wrapper_is_restored_for_a_rebuilt_environment()
    {
        let root = fixture_root("rebuild");
        let profile = "save-july-2026";
        write_environment_fixture(&root, profile);
        let special_k = root.join("SpecialK");
        fs::create_dir_all(&special_k).fixture("create Special K");
        fs::write(special_k.join(SPECIAL_K_32), b"fake-special-k-32")
            .fixture("write Special K payload");
        install_special_k_local(&root, profile, Some(&special_k))
            .fixture("install local wrapper");

        // A rebuild produces a fresh environment and manifest with no overlays.
        let environment = super::super::cow::environment_root(&root, profile);
        fs::remove_dir_all(&environment).fixture("remove environment");
        write_environment_fixture(&root, profile);
        ensure_for_launch(&root, profile).fixture("restore wrapper");
        assert!(environment.join(LOCAL_PROXY).is_file());
        assert!(environment.join(LOCAL_CONFIG).is_file());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-special-k-local-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture root");
        return root;
    }

    fn write_environment_fixture(root: &Path, profile: &str)
    {
        let state = state_directory(root);
        fs::create_dir_all(state.join("profiles")).fixture("create profiles");
        fs::create_dir_all(state.join("deployments").join(profile).join("root"))
            .fixture("create environment root");
        let profile_document = serde_json::json!({
            "version": 1,
            "name": profile,
            "game_root": root.display().to_string(),
            "deployment": "environment",
            "mods": [],
        });
        fs::write(
            state.join("profiles").join(format!("{profile}.json")),
            serde_json::to_string_pretty(&profile_document).fixture("serialize profile"),
        )
        .fixture("write profile");
        let manifest = serde_json::json!({
            "version": 1,
            "profile": profile,
            "install_root": root.display().to_string(),
            "environment_root": state
                .join("deployments")
                .join(profile)
                .join("root")
                .display()
                .to_string(),
            "created_unix": unix_now(),
            "write_isolated": true,
            "base": [],
            "overlay": [],
            "stats": {},
        });
        fs::write(
            state.join("deployments").join(profile).join("environment.json"),
            serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
        )
        .fixture("write manifest");
    }
}
