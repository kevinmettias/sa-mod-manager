//! Manager-owned overlay files written into or removed from a built environment, with their manifest entries.

use crate::model::CowEntryKind;
use super::{Path, CowEntry, AppError, path_from_package_root, usage_error, acquire_run_lock, environment_root, fs, write_bytes_atomic, relative_string, unix_now, sha256_file, entry_key, read_manifest, ErrorContext, finalize_stats, recipe_digest, write_manifest_file};

/// Write or replace one manager-owned file in an existing environment and
/// record its identity in the manifest, so verification accepts it and a later
/// launch checks its hash. Used for compatibility wrappers the manager owns.
pub(crate) struct EnvironmentOverlay<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile_name: &'a str,
    pub(crate) relative_path: &'a str,
    pub(crate) bytes: &'a [u8],
    pub(crate) mod_id: &'a str,
}

pub(crate) fn write_environment_overlay(
    overlay: EnvironmentOverlay<'_>,
) -> Result<CowEntry, AppError>
{
    let relative = path_from_package_root(overlay.relative_path)?;
    if relative.as_os_str().is_empty()
    {
        return Err(usage_error("an overlay file needs a path"));
    }
    let _lock = acquire_run_lock(overlay.game_root)?;
    let root = environment_root(overlay.game_root, overlay.profile_name);
    if !root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "environment for `{}` is not built",
            overlay.profile_name
        )));
    }
    let destination = root.join(&relative);
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)?;
    }
    write_bytes_atomic(&destination, overlay.bytes)?;
    let entry = CowEntry {
        path: relative_string(&relative),
        kind: CowEntryKind::Overlay,
        bytes: overlay.bytes.len() as u64,
        modified_unix: unix_now(),
        nlink: None,
        sha256: Some(sha256_file(&destination)?),
        mod_id: Some(overlay.mod_id.to_string()),
    };
    if let Err(err) = record_overlay_entry(overlay.game_root, overlay.profile_name, &entry)
    {
        let _ = fs::remove_file(&destination);
        return Err(err);
    }
    return Ok(entry);
}

/// Remove one manager-owned overlay file and its manifest entry. Returns false
/// when the environment has no such entry, so a repeated remove is harmless.
pub(crate) fn remove_environment_overlay(
    game_root: &Path,
    profile_name: &str,
    relative_path: &str,
    mod_id: &str,
) -> Result<bool, AppError>
{
    let relative = path_from_package_root(relative_path)?;
    let key = entry_key(&relative_string(&relative));
    let _lock = acquire_run_lock(game_root)?;
    let Some(mut manifest) = read_manifest(game_root, profile_name)? else {
        return Ok(false);
    };
    let owns_entry = manifest.overlay.iter().any(|entry| {
        entry_key(&entry.path) == key && entry.mod_id.as_deref() == Some(mod_id)
    });
    if !owns_entry
    {
        return Ok(false);
    }
    let root = environment_root(game_root, profile_name);
    let destination = root.join(&relative);
    if destination.is_file()
    {
        fs::remove_file(&destination)
            .with_context(|| format!("remove {}", destination.display()))?;
    }
    manifest
        .overlay
        .retain(|entry| entry_key(&entry.path) != key);
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(true);
}

/// The manifest entry for one environment path, for status reporting.
pub(crate) fn environment_overlay_entry(
    game_root: &Path,
    profile_name: &str,
    relative_path: &str,
) -> Option<CowEntry>
{
    let relative = path_from_package_root(relative_path).ok()?;
    let key = entry_key(&relative_string(&relative));
    let manifest = read_manifest(game_root, profile_name).ok()??;
    return manifest
        .overlay
        .into_iter()
        .find(|entry| entry_key(&entry.path) == key);
}

pub(super) fn record_overlay_entry(
    game_root: &Path,
    profile_name: &str,
    entry: &CowEntry,
) -> Result<(), AppError>
{
    let mut manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "environment manifest is missing for `{profile_name}`"
        ))
    })?;
    manifest
        .overlay
        .retain(|existing| entry_key(&existing.path) != entry_key(&entry.path));
    manifest.overlay.push(entry.clone());
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(());
}
