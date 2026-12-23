//! Permanently deleting trash batches: emptying by age and pruning old batches of one kind.

use super::{Path, AppError, TrashBatch, list_trash, PathBuf, ErrorContext, fs, unix_now};

/// A retention window is expressed in days.
pub(super) const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

/// Permanently delete trash batches older than `older_than_days`. Returns
/// `(batches, bytes)` reclaimed. Takes the run lock, so no caller (the command
/// line or the UI) empties the trash under a live run.
pub(crate) fn empty_trash(game_root: &Path, older_than_days: Option<u64>) -> Result<(usize, u64), AppError>
{
    let _run_lock = crate::planning::acquire_run_lock(game_root)?;
    let batches = removable_batches(game_root, older_than_days)?;
    let names: Vec<String> = batches.iter().map(|batch| batch.name.clone()).collect();
    validate_trash_delete(game_root, &names, older_than_days)?;
    return remove_batches(batches);
}

/// Remove trash older than the retention window; used by `gc`, which runs
/// under the run lock already.
pub(crate) fn prune_trash(game_root: &Path, retention_days: u64) -> Result<(usize, u64), AppError>
{
    return empty_trash_unlocked(game_root, Some(retention_days));
}

/// Keep only the newest `keep` complete batches of one kind and permanently
/// delete older ones. Used after a replacement environment verifies, so a
/// rebuild does not leave every previous environment in trash.
pub(crate) fn prune_trash_kind(
    game_root: &Path,
    kind: &str,
    keep: usize,
) -> Result<(usize, u64), AppError>
{
    let mut batches: Vec<TrashBatch> = list_trash(game_root)?
        .into_iter()
        .filter(|batch| {
            !batch.in_progress
                && batch.error.is_none()
                && batch.entries.iter().any(|entry| entry.kind == kind)
        })
        .collect();
    batches.sort_by(|left, right| {
        right
            .created_unix
            .cmp(&left.created_unix)
            .then_with(|| right.name.cmp(&left.name))
    });
    let mut removed = 0usize;
    let mut bytes = 0u64;
    for batch in batches.into_iter().skip(keep)
    {
        let path = PathBuf::from(&batch.path);
        bytes = bytes.saturating_add(batch.bytes);
        fs::remove_dir_all(&path)
            .with_context(|| format!("prune trash batch {}", path.display()))?;
        removed = removed.saturating_add(1);
    }
    return Ok((removed, bytes));
}

fn removable_batches(game_root: &Path, older_than_days: Option<u64>) -> Result<Vec<TrashBatch>, AppError>
{
    let cutoff = older_than_days.map(|days| unix_now().saturating_sub(days.saturating_mul(SECONDS_PER_DAY)));
    let mut batches = Vec::new();
    for batch in list_trash(game_root)?
    {
        if batch.in_progress || batch.error.is_some()
        {
            // Incomplete or unreadable batches stay put for inspection.
            continue;
        }
        if let Some(cutoff) = cutoff
            && batch.created_unix > cutoff
        {
            continue;
        }
        batches.push(batch);
    }
    return Ok(batches);
}

fn remove_batches(batches: Vec<TrashBatch>) -> Result<(usize, u64), AppError>
{
    let mut removed = 0usize;
    let mut bytes = 0u64;
    for batch in batches
    {
        let path = PathBuf::from(&batch.path);
        bytes = bytes.saturating_add(batch.bytes);
        fs::remove_dir_all(&path)
            .with_context(|| format!("empty trash batch {}", path.display()))?;
        removed = removed.saturating_add(1);
    }
    return Ok((removed, bytes));
}

/// Let package-declared executable plugins validate permanent trash deletion
/// before any trash batch is removed.
fn validate_trash_delete(
    game_root: &Path,
    batches: &[String],
    older_than_days: Option<u64>,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_trash_delete_with_plugins(&spec.plugins, game_root, batches, older_than_days);
}

pub(super) fn validate_trash_delete_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    batches: &[String],
    older_than_days: Option<u64>,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateTrashDelete))
    {
        return Ok(());
    }
    let payload = serde_json::json!({
        "batches": batches,
        "older_than_days": older_than_days,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateTrashDelete)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateTrashDelete.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid trash delete verdict",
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
                "plugin `{}` rejected the trash delete: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

/// [`empty_trash`] for a caller that already holds the run lock (gc).
pub(super) fn empty_trash_unlocked(game_root: &Path, older_than_days: Option<u64>) -> Result<(usize, u64), AppError>
{
    let batches = removable_batches(game_root, older_than_days)?;
    return remove_batches(batches);
}

/// Permanently remove one batch, named as `list_trash` lists it: to free what
/// one operation put in the trash (an environment a rebuild replaced) without
/// emptying everything else. An unfinished or unreadable batch is refused, as
/// emptying leaves it.
pub(crate) fn delete_trash_batch(game_root: &Path, name: &str) -> Result<u64, AppError>
{
    let _run_lock = crate::planning::acquire_run_lock(game_root)?;
    // Found by its listed name, never joined from the argument: a name cannot
    // reach outside the trash.
    let Some(batch) = list_trash(game_root)?.into_iter().find(|batch| batch.name == name) else {
        return Err(AppError::Usage(format!("no trash batch `{name}`")));
    };
    if batch.in_progress || batch.error.is_some()
    {
        return Err(AppError::Usage(format!(
            "trash batch `{name}` is unfinished or unreadable; inspect it, or restore it with `trash restore`"
        )));
    }
    validate_trash_delete(game_root, &[name.to_string()], None)?;
    let path = PathBuf::from(&batch.path);
    fs::remove_dir_all(&path).with_context(|| format!("delete trash batch {}", path.display()))?;
    return Ok(batch.bytes);
}
