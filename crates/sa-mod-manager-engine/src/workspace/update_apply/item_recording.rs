//! Writes each batch item's outcome back to the durable batch.

use super::{AppError, set_mod_release_version, write_batch, Path, UpdateBatch, UpdatePlanItem, BTreeSet};

/// The state a batch entry moves to.
pub(super) struct BatchItemState

{

    pub(super) status: String,

    pub(super) error: Option<String>,

    pub(super) captured_key: Option<String>,

}

pub(super) fn record_applied_import(import: AppliedImport<'_>) -> Result<(), AppError>
{
    let AppliedImport { game_root, batch, item, rollback_key, applied } = import;
        let version_result =
            set_mod_release_version(game_root, &item.mod_id, Some(&item.to_version), None);
        let status = if version_result.is_ok()
        {
            "applied"
        }
        else
        {
            "applied-version-write-failed"
        };
        set_batch_item(
            batch,
            &item.mod_id,
            BatchItemState {
                status: status.to_string(),
                error: version_result.err().map(|err| format!("{err}")),
                captured_key: rollback_key,
            },
        );
        write_batch(game_root, batch)?;
        applied.insert(item.mod_id.clone());
        return Ok(());
}

/// What one successfully imported update writes back to the batch.
pub(super) struct AppliedImport<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) batch: &'a mut UpdateBatch,
    pub(super) item: &'a UpdatePlanItem,
    pub(super) rollback_key: Option<String>,
    pub(super) applied: &'a mut BTreeSet<String>,
}

/// Record a terminal state for one batch item and persist the batch.
pub(super) fn mark_batch_item(
    game_root: &Path,
    batch: &mut UpdateBatch,
    mod_id: &str,
    status: &str,
) -> Result<(), AppError>
{
    set_batch_item(
        batch,
        mod_id,
        BatchItemState {
            status: status.to_string(),
            error: None,
            captured_key: None,
        },
    );
    return write_batch(game_root, batch);
}

/// One item's terminal failure: record it, free the id, and stop the rest of
/// the batch when the request asked to.
pub(super) struct UpdateItemFailure<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) batch: &'a mut UpdateBatch,
    pub(super) unavailable: &'a mut BTreeSet<String>,
    pub(super) mod_id: &'a str,
    pub(super) state: BatchItemState,
    pub(super) stop_on_error: bool,
    pub(super) index: usize,
}

/// Update the pre-recorded batch entry for a planned mod.
pub(super) fn set_batch_item(

    batch: &mut UpdateBatch,

    mod_id: &str,

    state: BatchItemState,

)

{

    let BatchItemState {

        status,

        error,

        captured_key,

    } = state;

    if let Some(entry) = batch.items.iter_mut().find(|entry| entry.mod_id == mod_id)

    {

        entry.status = status.to_string();

        entry.error = error;

        if captured_key.is_some()

        {

            entry.captured_key = captured_key;

        }

    }

}
