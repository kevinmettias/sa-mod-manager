//! Where update plans, batches and snapshots live on disk: reserving record ids, reading and writing the records.

use super::super::transaction::Journal;
use super::{Path, PathBuf, state_directory, safe_name, AppError, ErrorContext, fs, unix_now, io, UpdatePlan, write_text_atomic, read_capped, MAX_CONTROL_FILE_BYTES, UpdateBatch, has_extension_equal_to};

/// Bounds on lock acquisition, verification evidence and disk headroom.
const LOCK_ATTEMPTS: u32 = 10_000;

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static NEXT_PLAN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Profile bundles captured before an update batch, named by batch id.
pub(super) fn snapshots_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("snapshots");
}

pub(super) fn plan_path(game_root: &Path, plan_id: &str) -> PathBuf
{
    return plans_root(game_root).join(format!("{}.json", safe_name(plan_id)));
}

pub(super) fn plans_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("plans");
}

pub(super) fn batch_path(game_root: &Path, batch_id: &str) -> PathBuf
{
    return batches_root(game_root).join(format!("{}.json", safe_name(batch_id)));
}

pub(super) fn batches_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("batches");
}

/// Reserve a `<prefix>-<seconds>-<n>` id by creating its record file in
/// `directory`, so no other process (whose counter also starts at zero) can
/// take it: two plans or batches within one second would otherwise share a
/// file, and the second would overwrite the first (a batch's rollback
/// snapshot included). The record is written over the empty reservation; a
/// reservation left empty by a crash is skipped by every reader.
pub(super) fn claim_record_id(directory: &Path, prefix: &str) -> Result<String, AppError>
{
    fs::create_dir_all(directory)
        .with_context(|| format!("create {}", directory.display()))?;
    let seconds = unix_now();
    // literal: allow bounded search for a free id within one second
    for _ in 0..LOCK_ATTEMPTS
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let sequence = NEXT_PLAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let id = format!("{prefix}-{seconds}-{sequence}");
        let path = directory.join(format!("{}.json", safe_name(&id)));
        match fs::OpenOptions::new().write(true).create_new(true).open(&path)
        {
            Ok(_) => return Ok(id),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(AppError::from(err).context(format!("reserve {}", path.display())));
            }
        }
    }
    return Err(AppError::Tool(format!(
        "could not reserve a unique {prefix} id in {}",
        directory.display()
    )));
}

/// Persist a plan after its review toggles change. Applying re-reads the file,
/// so the written `include` flags are the authority.
pub(crate) fn write_update_plan(
    game_root: &Path,
    plan: &UpdatePlan,
) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(plans_root(game_root))?;
    let text = serde_json::to_string_pretty(plan)
        .map_err(|err| AppError::Tool(format!("serialize update plan: {err}")))?;
    let path = plan_path(game_root, &plan.plan_id);
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

pub(crate) fn read_update_plan(
    game_root: &Path,
    plan_id: &str,
) -> Result<UpdatePlan, AppError>
{
    return read_plan(game_root, plan_id);
}

pub(super) fn read_plan(game_root: &Path, plan_id: &str) -> Result<UpdatePlan, AppError>
{
    let path = plan_path(game_root, plan_id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read update plan {}", path.display()))?;
    let plan: UpdatePlan = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid update plan {}: {err}", path.display())))?;
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for item in &plan.items
    {
        if !seen.insert(item.mod_id.as_str())
        {
            return Err(AppError::Usage(format!(
                "invalid update plan {}: mod `{}` is declared more than once",
                path.display(),
                item.mod_id
            )));
        }
    }
    return Ok(plan);
}

/// Every readable update batch, newest first.
pub(crate) fn list_update_batches(
    game_root: &Path,
) -> Result<Vec<UpdateBatch>, AppError>
{
    let root = batches_root(game_root);
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut batches = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !has_extension_equal_to(&path, "json")
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
            continue;
        };
        if let Ok(batch) = serde_json::from_str::<UpdateBatch>(&text)
        {
            batches.push(batch);
        }
    }
    batches.sort_by_key(|batch| batch.created_unix);
    batches.reverse();
    return Ok(batches);
}

pub(super) fn write_batch(game_root: &Path, batch: &UpdateBatch) -> Result<(), AppError>
{
    let batch_path_value = batch_path(game_root, &batch.batch_id);
    return Journal::new(batch_path_value)
        .write("update batch", batch);
}

pub(super) fn read_batch(game_root: &Path, batch_id: &str) -> Result<UpdateBatch, AppError>
{
    let path = batch_path(game_root, batch_id);
    return Journal::new(path.clone())
        .read(&format!("update batch {}", path.display()))?
        .ok_or_else(|| AppError::Usage(format!("update batch {batch_id} was not found")));
}
