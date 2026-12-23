//! Restoring a trash batch: the preflight checks and putting each entry back where it came from.

use super::{Path, ForceMode, AppError, trash_root, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, TrashManifest, fs, sha256_file, PathBuf, state_directory};

/// Restore every entry in a batch. Refuses before moving anything if an
/// original path already exists and `force` is false.
pub(crate) fn restore_trash(
    game_root: &Path,
    batch_name: &str,
    force: ForceMode,
) -> Result<usize, AppError>
{
    let batch = trash_root(game_root).join(batch_name);
    let manifest_path = batch.join("manifest.json");
    let text = read_capped(&manifest_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read trash manifest {}", manifest_path.display()))?;
    let manifest: TrashManifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid trash manifest: {err}")))?;
    preflight_trash_restore(game_root, &batch, &manifest, force)?;
    let originals: Vec<String> = manifest
        .entries
        .iter()
        .map(|entry| entry.original.clone())
        .collect();
    validate_trash_restore(game_root, batch_name, force, &originals)?;
    let mut restored = 0usize;
    for entry in &manifest.entries
    {
        let source = batch.join(&entry.trashed);
        if !source.exists()
        {
            continue;
        }
        let destination = restore_destination(game_root, &entry.original);
        if destination.exists()
        {
            // --force: the trashed copy wins. Move the live file into a
            // tracked trash batch instead of leaving an untracked sibling.
            crate::workspace::trash::move_paths_to_trash(
                game_root,
                "trash-replaced",
                std::slice::from_ref(&destination),
            )?;
        }
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&source, &destination)
            .with_context(|| format!("restore {}", destination.display()))?;
        restored = restored.saturating_add(1);
    }
    fs::remove_dir_all(&batch)
        .with_context(|| format!("remove restored trash batch {}", batch.display()))?;
    return Ok(restored);
}

/// Let package-declared executable plugins validate restoring a trash batch
/// before any trashed file is moved back or replaced.
fn validate_trash_restore(
    game_root: &Path,
    batch_name: &str,
    force: ForceMode,
    originals: &[String],
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_trash_restore_with_plugins(
        &spec.plugins,
        game_root,
        batch_name,
        force,
        originals,
    );
}

pub(super) fn validate_trash_restore_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    batch_name: &str,
    force: ForceMode,
    originals: &[String],
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateTrashRestore))
    {
        return Ok(());
    }
    let payload = serde_json::json!({
        "batch": batch_name,
        "force": force.is_forced(),
        "entries": originals,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateTrashRestore)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateTrashRestore.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid trash restore verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the trash restore: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

pub(super) fn preflight_trash_restore(
    game_root: &Path,
    batch: &Path,
    manifest: &TrashManifest,
    force: ForceMode,
) -> Result<(), AppError>
{
    let force = force.is_forced();
    let mut trashed_paths: std::collections::BTreeSet<&str> =
        std::collections::BTreeSet::new();
    let mut original_paths: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    for entry in &manifest.entries
    {
        if !trashed_paths.insert(entry.trashed.as_str())
        {
            return Err(AppError::Usage(format!(
                "trash manifest declares entry `{}` more than once",
                entry.trashed
            )));
        }
        let original_key = crate::reporting::normalize_path(&entry.original).to_ascii_lowercase();
        if !original_paths.insert(original_key)
        {
            return Err(AppError::Usage(format!(
                "trash manifest restores `{}` more than once",
                entry.original
            )));
        }
        let relative = Path::new(&entry.trashed);
        if !crate::reporting::is_contained_relative_path(&entry.trashed)
        {
            return Err(AppError::Usage(format!(
                "trash manifest path escapes the batch: {}",
                entry.trashed
            )));
        }
        let source = batch.join(relative);
        if !source.exists()
        {
            continue;
        }
        if let Some(expected) = entry.sha256.as_deref()
        {
            let actual = sha256_file(&source)?;
            if actual != expected
            {
                return Err(AppError::Usage(format!(
                    "trash copy of {} is damaged (expected {expected}, found {actual})",
                    entry.original
                )));
            }
        }
        let destination = restore_destination(game_root, &entry.original);
        // Resolved through its nearest existing folder: the entry, and even
        // the folder that held it, can be gone since it was trashed (a mod
        // removed after gc trashed its leftovers).
        if crate::parsing::ensure_destination_allowed(game_root, &destination).is_err()
        {
            return Err(AppError::Usage(format!(
                "trash manifest destination escapes the game root: {}",
                entry.original
            )));
        }
        if !force && destination.exists()
        {
            return Err(AppError::Usage(format!(
                "cannot restore: {} already exists; move it aside or pass --force",
                entry.original
            )));
        }
    }
    return Ok(());
}

/// Where a trashed entry goes back to. A batch records each entry by its
/// absolute path, which names the old place once the game folder was moved,
/// renamed or copied. The batch lives in its game's state folder, so an entry
/// taken from a state folder goes back to the same place in this one.
pub(super) fn restore_destination(game_root: &Path, original: &str) -> PathBuf
{
    let recorded = PathBuf::from(original);
    return crate::reporting::same_place_in_state(&recorded, &state_directory(game_root)).unwrap_or(recorded);
}
