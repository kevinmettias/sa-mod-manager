mod source_validation;
mod package_status;
mod folder_fingerprints;
mod baseline_refresh;
mod unlink;

use self::source_validation::{refuse_game_as_dev_source, relative_source_subpath};
use self::folder_fingerprints::{
    LocalPackageDrift, fingerprint_drift, folder_file_totals, folder_fingerprints,
};
pub(crate) use self::package_status::collect_local_packages;
pub(crate) use self::baseline_refresh::refresh_local_package;
pub(crate) use self::unlink::unlink_dev_package;

use crate::prelude::{
    AppError, add_mod_to_profile_json, collect_files_recursive, safe_name, state_directory,
    unix_now, write_text_atomic,
};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// A clashing linked-folder name is first suffixed with this number.
const FIRST_SUFFIX: usize = 2;

#[derive(Clone, Debug)]
pub(crate) struct DevLinkRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    /// The working folder developers edit in place.
    pub(crate) source: &'a Path,
    /// Game-relative destination for the folder's contents.
    pub(crate) target: &'a str,
    /// Optional package id; the folder name is used otherwise.
    pub(crate) id: Option<&'a str>,
    /// Optional subfolder of `source` that becomes the install root (`.` by
    /// default).
    pub(crate) source_subpath: Option<&'a str>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DevLinkReport
{
    pub(crate) id: String,
    pub(crate) profile: String,
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) config: String,
    pub(crate) manifest: String,
}

/// Register a working folder as an in-place local package and add it to a
/// profile: the manager copies from it on every run, so edits are picked up
/// without re-importing and nothing is duplicated into the library.
pub(crate) fn link_dev_folder(request: DevLinkRequest<'_>) -> Result<DevLinkReport, AppError>
{
    // Linking writes a mod config and a profile entry: never under a live run.
    // Held here, so every caller (the command line and the UI alike) waits.
    let _run_lock = crate::planning::acquire_run_lock(request.game_root)?;
    // Recorded absolute: a relative path would resolve against the current
    // folder of whatever process deploys the link later (the UI, the shim).
    let source_path = std::path::absolute(request.source).map_err(|err| {
        AppError::Usage(format!("resolve dev source {}: {err}", request.source.display()))
    })?;
    let source_path = source_path.as_path();
    if !source_path.is_dir()
    {
        return Err(AppError::Usage(format!(
            "dev source {} is not a folder",
            source_path.display()
        )));
    }
    refuse_game_as_dev_source(source_path, request.game_root)?;
    let target = super::profiles::deployable_root_target(request.game_root, request.target)?;
    let source_subpath = relative_source_subpath(request.source_subpath.unwrap_or("."))?;
    let name = request
        .id
        .map(str::to_string)
        .or_else(|| {
            request
                .source
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "dev".to_string());
    let state = state_directory(request.game_root);
    let base = safe_name(&name);
    let taken = |candidate: &str| {
        state.join("mods").join(candidate).exists()
            || state.join("local-packages").join(candidate).exists()
    };
    let mut id = base.clone();
    let mut suffix = FIRST_SUFFIX;
    while taken(&id)
    {
        id = format!("{base}_{suffix}");
        suffix = suffix.saturating_add(1);
    }
    let files = collect_files_recursive(source_path)?
        .iter()
        .filter(|file| file.is_file())
        .count();
    let bytes: u64 = collect_files_recursive(source_path)?
        .iter()
        .filter_map(|file| fs::metadata(file).ok())
        .map(|metadata| metadata.len())
        .sum();
    let manifest_dir = state.join("local-packages").join(&id);
    fs::create_dir_all(&manifest_dir)?;
    let fingerprints = folder_fingerprints(source_path);
    let manifest = serde_json::json!({
        "version": 1,
        "id": id,
        "name": name,
        "source": source_path.display().to_string(),
        "target": target.clone(),
        "kind": "dev",
        "files": files,
        "bytes": bytes,
        "fingerprints": fingerprints,
        "created_unix": unix_now(),
    });
    let manifest_path = manifest_dir.join("manifest.json");
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize dev manifest: {err}")))?;
    write_text_atomic(&manifest_path, &format!("{text}\n"))?;
    let config_dir = state.join("mods").join(&id);
    fs::create_dir_all(&config_dir)?;
    let config = serde_json::json!({
        "version": 1,
        "id": id,
        "name": name,
        "package": source_path.display().to_string(),
        "source_root": source_path.display().to_string(),
        "enabled": true,
        "shape": "mixed",
        "review": "auto",
        "install_roots": [{
            "source": source_subpath,
            "target": target.clone(),
            "kind": "direct_managed",
            "enabled": true,
            "optional": false,
        }],
    });
    let config_path = config_dir.join("mod.json");
    let text = serde_json::to_string_pretty(&config)
        .map_err(|err| AppError::Tool(format!("serialize dev config: {err}")))?;
    write_text_atomic(&config_path, &format!("{text}\n"))?;
    add_mod_to_profile_json(request.game_root, request.profile, &config_path)?;
    return Ok(DevLinkReport {
        id,
        profile: request.profile.to_string(),
        source: source_path.display().to_string(),
        target: target.clone(),
        files,
        bytes,
        config: config_path.display().to_string(),
        manifest: manifest_path.display().to_string(),
    });
}

#[cfg(test)]
mod tests;
