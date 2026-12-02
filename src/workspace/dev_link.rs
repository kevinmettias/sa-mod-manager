use crate::prelude::{
    AppError, add_mod_to_profile_json, collect_files_recursive, normalize_path, safe_name,
    state_directory, unix_now, write_text_atomic,
};
use crate::workspace::compose::relative_target_path;
use serde::Serialize;
use std::fs;
use std::path::Path;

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

fn relative_source_subpath(value: &str) -> Result<String, AppError>
{
    let normalized = normalize_path(value);
    if normalized.is_empty()
    {
        return Ok(".".to_string());
    }
    if normalized.split('/').any(|part| part == "..")
    {
        return Err(AppError::Usage(format!(
            "dev source subpath `{value}` escapes the working folder"
        )));
    }
    return Ok(normalized);
}

/// Register a working folder as an in-place local package and add it to a
/// profile: the manager copies from it on every run, so edits are picked up
/// without re-importing and nothing is duplicated into the library.
pub(crate) fn link_dev_folder(request: DevLinkRequest<'_>) -> Result<DevLinkReport, AppError>
{
    if !request.source.is_dir()
    {
        return Err(AppError::Usage(format!(
            "dev source {} is not a folder",
            request.source.display()
        )));
    }
    relative_target_path(request.target)?;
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
    let mut suffix = 2;
    while taken(&id)
    {
        id = format!("{base}_{suffix}");
        suffix += 1;
    }
    let files = collect_files_recursive(request.source)?
        .iter()
        .filter(|file| file.is_file())
        .count();
    let bytes: u64 = collect_files_recursive(request.source)?
        .iter()
        .filter_map(|file| fs::metadata(file).ok())
        .map(|metadata| metadata.len())
        .sum();
    let manifest_dir = state.join("local-packages").join(&id);
    fs::create_dir_all(&manifest_dir)?;
    let manifest = serde_json::json!({
        "version": 1,
        "id": id,
        "name": name,
        "source": request.source.display().to_string(),
        "target": normalize_path(request.target),
        "kind": "dev",
        "files": files,
        "bytes": bytes,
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
        "package": request.source.display().to_string(),
        "source_root": request.source.display().to_string(),
        "enabled": true,
        "shape": "mixed",
        "review": "auto",
        "install_roots": [{
            "source": source_subpath,
            "target": normalize_path(request.target),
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
        source: request.source.display().to_string(),
        target: normalize_path(request.target),
        files,
        bytes,
        config: config_path.display().to_string(),
        manifest: manifest_path.display().to_string(),
    });
}
