//! Restoring a captured version as the live library source, verified and two-phase.

use super::{log_warn, Path, ModRollbackReport, AppError, read_index, library_root, versions_root, capture_current_version, safe_name, unix_now, hash_tree, fs, state_directory, copy_file_atomic, ErrorContext, write_text_atomic, collect_files_recursive};

/// Restore one captured version. The current source is captured first as a
/// `pre-rollback` entry, so a rollback is itself reversible.
pub(crate) fn restore_mod_version(
    game_root: &Path,
    mod_id: &str,
    key: &str,
) -> Result<ModRollbackReport, AppError>
{
pub(crate)     use super::super::import::PendingSourceSwap;
    let index = read_index(game_root, mod_id)?;
    let entry = index
        .entries
        .iter()
        .find(|entry| entry.key == key)
        .cloned()
        .ok_or_else(|| {
            AppError::Usage(format!(
                "mod `{mod_id}` has no captured version `{key}`; run `mod versions {mod_id}`"
            ))
        })?;
    let library = library_root(game_root, mod_id);
    let source = library.join("source");
    let version_source = versions_root(game_root, mod_id)
        .join(&entry.key)
        .join("source");
    if !version_source.is_dir()
    {
        return Err(AppError::Usage(format!(
            "captured version `{key}` is missing its source at {}",
            version_source.display()
        )));
    }
    let captured_current = capture_current_version(game_root, mod_id, "pre-rollback")?;
    let staged = library.join(format!(
        ".pending-version-{}-{}",
        safe_name(mod_id),
        unix_now()
    ));
    let (files, bytes) = restore_tree(&version_source, &staged)?;
    if let Some(expected) = entry.snapshot_tree_sha256.as_deref()
    {
        let actual = hash_tree(&staged)?.tree_sha256;
        if actual != expected
        {
            let _ = fs::remove_dir_all(&staged);
            return Err(AppError::Tool(format!(
                "captured version `{key}` is damaged: its snapshot tree hash is {actual}, expected \
                 {expected}; the live source was left unchanged"
            )));
        }
    }
    let version_dir = versions_root(game_root, mod_id).join(&entry.key);
    let version_import = version_dir.join("import.json");
    let version_config = version_dir.join("mod.json");
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    // Two-phase like an import: until import.json and mod.json describe the
    // restored source, the previous source and both control files are kept,
    // and a failure puts all of them back.
    let swap = PendingSourceSwap::begin(
        &source,
        &staged,
        mod_id,
        &[library.join("import.json"), config_path.clone()],
    )?;
    let mut replaced_roots: Vec<(String, String)> = Vec::new();
    let finished = (|| -> Result<(), AppError> {
        if version_import.is_file()
        {
            copy_file_atomic(&version_import, &library.join("import.json"))?;
        }
        if version_config.is_file()
        {
            let text = fs::read_to_string(&version_config)
                .with_context(|| format!("read captured config {}", version_config.display()))?;
            let captured: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
                AppError::Tool(format!("captured config {} is invalid: {err}", version_config.display()))
            })?;
            // The captured package, with the decisions made since kept.
            let restored = match fs::read_to_string(&config_path)
                .ok()
                .and_then(|current| serde_json::from_str::<serde_json::Value>(&current).ok())
            {
                Some(current) =>
                {
                    let merged = super::super::mod_config::merge_restored_mod_config(&current, captured);
                    replaced_roots = merged.replaced_roots;
                    merged.value
                }
                None => captured,
            };
            let text = serde_json::to_string_pretty(&restored)
                .map_err(|err| AppError::Tool(format!("serialize restored mod json: {err}")))?;
            write_text_atomic(&config_path, &format!("{text}\n"))?;
        }
        return Ok(());
    })();
    match finished
    {
        Ok(()) =>
        {
            swap.commit();
            // Each profile's switch for a root the restored version names
            // differently follows it, as an import's does.
            if let Err(err) = super::super::mod_config::carry_split_root_settings(game_root, mod_id, &replaced_roots)
            {
                log_warn!("could not carry profile root settings to the restored roots of {mod_id}: {err}");
            }
        }
        Err(err) => {
            if let Err(restore) = swap.abandon()
            {
                return Err(err.context(format!(
                    "the rollback failed and restoring the previous source of `{mod_id}` also failed ({restore})"
                )));
            }
            return Err(err);
        }
    }
    return Ok(ModRollbackReport {
        mod_id: mod_id.to_string(),
        restored_key: entry.key,
        captured_current: captured_current.map(|entry| entry.key),
        files,
        bytes,
    });
}

/// Materialize a captured tree as independent files. Restoring never
/// hardlinks the snapshot into the live library source: a later in-place write
/// to the live file must not change the captured version it came from.
pub(super) fn restore_tree(source: &Path, target: &Path) -> Result<(usize, u64), AppError>
{
    fs::create_dir_all(target)?;
    let files = collect_files_recursive(source)?;
    let mut count = 0usize;
    let mut bytes = 0u64;
    for file in files
    {
        let Ok(relative) = file.strip_prefix(source) else {
            continue;
        };
        let destination = target.join(relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        let length = fs::metadata(&file)
            .with_context(|| format!("read metadata {}", file.display()))?
            .len();
        copy_file_atomic(&file, &destination)?;
        count = count.saturating_add(1);
        bytes = bytes.saturating_add(length);
    }
    return Ok((count, bytes));
}
