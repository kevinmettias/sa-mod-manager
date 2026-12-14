//! Installing the Special K proxy and config into a profile's environment, refusing files the manager does not own.

use super::{Path, ConfigPolicy, SpecialKLocalStatus, AppError, load_profile_for_edit, profile_deployment, DeploymentMode, usage_error, SPECIAL_K_32, sha256_file, LOCAL_PROXY, LOCAL_OWNER, ErrorContext, fs, LOCAL_CONFIG, write_bytes_atomic, utf16le_with_bom, SPECIAL_K_SA_INI, special_k_local_status, PathBuf, default_special_k_roots};

pub(super) fn install_overlays(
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
    let environment_root = super::super::cow::environment_root(game_root, profile_name);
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
    let existing_proxy = super::super::cow::environment_overlay_entry(game_root, profile_name, LOCAL_PROXY);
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
        super::super::cow::write_environment_overlay(super::super::cow::EnvironmentOverlay {
            game_root,
            profile_name,
            relative_path: LOCAL_PROXY,
            bytes: &bytes,
            mod_id: LOCAL_OWNER,
        })?;
    }
    // Older builds installed the config under SpecialK.ini, which a local
    // install never reads. Remove that manager-owned overlay and file.
    super::super::cow::remove_environment_overlay(game_root, profile_name, "SpecialK.ini", LOCAL_OWNER)?;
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
pub(super) fn refuse_foreign_overlay(
    environment_root: &Path,
    relative_path: &str,
    existing: Option<&super::super::cow::CowEntry>,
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

pub(super) fn resolve_special_k_root(special_k_root: Option<&Path>) -> Result<PathBuf, AppError>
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
