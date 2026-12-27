//! Making a stored revision the set's active one: what the set's next session begins from.

use super::{SaveRevisionTarget, SaveSetRevision, AppError, read_save_set_index, SetLock, write_save_set_index, is_revision_present};

/// Make `revision_id` the set's active revision, so the set's next session
/// begins from it: going back to a revision the set kept but moved past (a
/// crashed session's progress, an earlier branch point). Only a revision of
/// save files whose stored files are all present can be made active; one that
/// is not could not be put in a save folder. The caller makes sure no managed
/// session of the set is open.
pub fn activate_save_revision(target: &SaveRevisionTarget<'_>) -> Result<SaveSetRevision, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let index = read_save_set_index(game_root, set)?;
    let Some(revision) = index.revisions.iter().find(|revision| revision.id == revision_id).cloned() else {
        return Err(AppError::Usage(format!("save set `{set}` has no revision `{revision_id}`")));
    };
    let provider = revision.capture_provider.as_deref().unwrap_or("save-file");
    let is_file_state = super::super::capture_bridge::capture_provider_descriptor(provider)
        .is_some_and(|descriptor| descriptor.file_state);
    if !is_file_state
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` was captured by `{provider}` and does not represent save files; it cannot be a session's starting point"
        )));
    }
    if !is_revision_present(game_root, set, revision_id)
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` of save set `{set}` is missing its stored files"
        )));
    }
    super::super::save_session::keep_play_before_moving(game_root, set)?;
    let _changing = SetLock::wait_for(game_root, set)?;
    let mut index = read_save_set_index(game_root, set)?;
    index.active = Some(revision.id.clone());
    write_save_set_index(game_root, &index)?;
    return Ok(revision);
}
