//! Ending a managed session: capture the progress, restore the pre-session live saves and finalize the journal.

use super::super::save_sets::{
    CaptureOptions, CaptureRequest, FolderHolder, HoldingSet, SaveRootManifest, SaveRootSource, SaveSetIndex,
    capture_save_set_with_options, manifest_for_roots, read_save_set_index, write_save_set_index, SetLock,
    apply_manifest_timestamps,
};
use super::super::transaction::is_process_alive_with_identity;
use super::outside_changes::SaveFiles;
use super::put_back::{LaterSaves, put_saves_back};
use super::{log_warn, Serialize, SaveSessionDiff, Path, SaveSession, SaveSetRevision, AppError, SessionState, write_session, active_session, read_session, PathBuf, source_roots, safe_name, unix_now, captured_diff, session_directory, manifests_for_session_roots, fs, state_directory, release_root_locks};

#[derive(Clone, Debug, Serialize)]
pub struct SaveSessionEnd
{
    pub session_id: String,
    pub save_set: String,
    pub captured_revision: String,
    pub live_restored: bool,
    pub restored_files: usize,
    /// Manifest diff between the launched revision and the captured progress.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_diff: Option<SaveSessionDiff>,
}

/// Leave the session recoverable when restoring the pre-session live saves
/// fails after the progress revision was captured.
pub(super) struct SessionRestoreFailure<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) session_id: &'a str,
    pub(super) session: &'a mut SaveSession,
    pub(super) captured: &'a SaveSetRevision,
    pub(super) error: AppError,
}

pub(super) fn record_restore_failure(
    failure: SessionRestoreFailure<'_>,
) -> Result<SaveSessionEnd, AppError>
{
    let game_root = failure.game_root;
    let session_id = failure.session_id;
    let session = failure.session;
    let captured = failure.captured;
    let err = failure.error;
            session.transition(SessionState::RestoreFailed)?;
            session.given_up = true;
            session
                .notes
                .push(format!("restore failed: {err}"));
            write_session(game_root, session)?;
            return Err(AppError::Tool(format!(
                "saves were captured as revision {} but the pre-session live set could not be restored; session {session_id} was left for recovery: {err}",
                captured.id
            )));

}

pub fn end_save_session(
    game_root: &Path,
    session_id: Option<&str>,
    live: LiveSaves,
) -> Result<SaveSessionEnd, AppError>
{
    let session_id = match session_id
    {
        Some(id) => id.to_string(),
        None => active_session(game_root)
            .map(|session| session.session_id)
            .ok_or_else(|| AppError::Usage("no managed save session is active".to_string()))?,
    };
    let mut session = read_session(game_root, &session_id)?;
    let keep_live = live.is_keeping(&session);
    if session.is_finalized()
    {
        return Err(AppError::Usage(format!(
            "save session {session_id} is already finalized"
        )));
    }
    // Only a materialized session ran the game on the set's saves; its live
    // files are progress. In any other state they are not: `prepared` never
    // (or only partly) put the set's saves in place, and a session already
    // captured or mid-restore holds a mixture. Capturing them would make the
    // shared or mixed saves the set's active revision. Recovery applies the
    // same rule and finishes such a session correctly.
    if session.session_state() != Some(SessionState::Materialized)
    {
        return Err(AppError::Usage(format!(
            "save session {session_id} is `{}`, not a finished play session; its live saves are not progress to capture. Run `saves session recover` to complete it",
            session.state
        )));
    }
    ensure_game_process_stopped(&session)?;
    let roots: Vec<(String, PathBuf)> = session
        .roots
        .iter()
        .map(|root| (root.label.clone(), PathBuf::from(&root.path)))
        .collect();
    let sources = source_roots(&roots);

    // Record the capture identity before writing the revision. A crash after
    // the revision is durable but before this journal records it then adopts
    // that revision on recovery instead of creating a duplicate.
    let capture_id = session
        .pending_capture_id
        .clone()
        .unwrap_or_else(|| {
            format!(
                "session-{}-{}",
                safe_name(&session.session_id),
                unix_now()
            )
        });
    if session.pending_capture_id.as_deref() != Some(capture_id.as_str())
    {
        session.pending_capture_id = Some(capture_id.clone());
        session.updated_unix = unix_now();
        write_session(game_root, &session)?;
    }
    let is_lost = is_save_folder_lost(game_root, &session, &sources);
    let captured = match capture_save_set_with_options(CaptureRequest {
        game_root,
        name: &session.save_set,
        roots: &sources,
        reason: "managed session end",
        source: "session",
        make_active: !is_lost,
        options: CaptureOptions {
            parent_override: Some(&session.revision),
            revision_id: Some(&capture_id),
        },
    })
    {
        Ok(captured) => captured,
        Err(err) =>
        {
            session.given_up = true;
            session
                .notes
                .push(format!("capture failed: {err}"));
            write_session(game_root, &session)?;
            return Err(AppError::Tool(format!(
                "the session's saves could not be captured; session {session_id} was left for recovery: {err}"
            )));
        }
    };
    if is_lost
    {
        session.notes.push(LOST_FOLDER_NOTE.to_string());
    }
    // Persist the capture before touching live saves: an interruption during
    // restoration must be recognized as "progress already captured", not as a
    // new mixture to capture.
    let save_diff = captured_diff(game_root, &session, &captured.id);
    session.result_diff = save_diff.clone();
    session.revisions.result = Some(captured.id.clone());
    session.transition(SessionState::Captured)?;
    session.updated_unix = unix_now();
    write_session(game_root, &session)?;

    let mut restored_files = 0usize;
    let live_restored = !keep_live;
    if live_restored
    {
        session.transition(SessionState::Restoring)?;
        session.updated_unix = unix_now();
        write_session(game_root, &session)?;
        match put_saves_back(game_root, &session, LaterSaves::Yield)
        {
            Ok(done) =>
            {
                restored_files = done.restored;
                for remark in &done.remarks
                {
                    log_warn!("{remark}");
                }
                session.notes.push(done.note());
            }
            Err(err) => return record_restore_failure(SessionRestoreFailure {
                game_root,
                session_id: &session_id,
                session: &mut session,
                captured: &captured,
                error: err,
            }),
        }
    }
    else
    {
        // A cloud-save client may have synced the saves and given every
        // changed one the same modification time. Put the captured, ordered
        // times back on the live files so a game that loads the newest file
        // at startup (GTA IV) picks the save the player actually made.
        for (index, root) in session.roots.iter().enumerate()
        {
            if let Some(manifest) = captured.roots.get(index)
                && let Err(err) = apply_manifest_timestamps(Path::new(&root.path), manifest)
            {
                log_warn!(
                    "could not restore the save modification times under {}: {err}",
                    root.path
                );
            }
        }
        session
            .notes
            .push("left the session's saves in place: the save folder holds the set's line".to_string());
        if !session.live_owned && session.roots.iter().any(|root| return !root.pre_files.is_empty())
        {
            session.notes.push(format!(
                "the saves that were there before, which no save set has, are in {}",
                session_directory(game_root, &session_id).join("pre").display()
            ));
        }
    }

    // Record whose saves the folder holds now, so the next session can tell
    // what changed outside the manager and which set that belongs to. That is
    // what was captured: a save written since is such a change. A folder that
    // got its pre-session saves back is as its record says.
    let changing = SetLock::wait_for(game_root, &session.save_set)?;
    let mut index = read_save_set_index(game_root, &session.save_set)?;
    if live_restored
    {
        index.last_live = Some(manifests_for_session_roots(&session));
    }
    else
    {
        let set = HoldingSet::new(game_root, &session.save_set);
        FolderHolder::record(game_root, &sources, Some(&set), Some(&captured.id), &captured.roots)?;
        index.last_live = Some(captured.roots.clone());
    }
    write_save_set_index(game_root, &index)?;
    drop(changing);

    session.pending_capture_id = None;
    session.transition(SessionState::Finalized)?;
    session.updated_unix = unix_now();
    write_session(game_root, &session)?;
    let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
    release_root_locks(game_root, &session);
    return Ok(SaveSessionEnd {
        session_id,
        save_set: session.save_set,
        captured_revision: captured.id,
        live_restored,
        restored_files,
        save_diff,
    });
}

/// What a session notes when it leaves its set on the revision it had.
pub(super) const LOST_FOLDER_NOTE: &str =
    "the save folder holds no save any more; the set goes on from the revision it had";

/// Whether the session's saves are gone from their folder: it was emptied or
/// cannot be reached. The next session then starts from what the set had.
fn is_save_folder_lost(game_root: &Path, session: &SaveSession, sources: &[SaveRootSource<'_>]) -> bool
{
    let look = || -> Result<bool, AppError> {
        let index = read_save_set_index(game_root, &session.save_set)?;
        let files = SaveFiles::of(game_root, session.adapter.as_deref());
        return files.is_folder_lost(revision_roots(&index, &session.revision), &manifest_for_roots(game_root, sources)?);
    };
    return look().unwrap_or_else(|err| {
        log_warn!("could not tell whether the save folder was emptied: {err}");
        return false;
    });
}

/// What a revision holds; nothing when the set does not have it.
pub(super) fn revision_roots<'a>(index: &'a SaveSetIndex, id: &str) -> &'a [SaveRootManifest]
{
    return index
        .revisions
        .iter()
        .find(|revision| return revision.id == id)
        .map_or(&[], |revision| return revision.roots.as_slice());
}

/// Whether ending a session leaves the live saves in place or restores them.
#[derive(Clone, Copy)]
pub enum LiveSaves
{
    Keep,
    Restore,
    /// Keep them when the save folder held the set's line when the session
    /// began, so the folder goes on holding it and nothing moves on the next
    /// launch of the set; put back saves no set owns.
    Auto,
}

impl LiveSaves
{
    pub(super) fn is_keeping(self, session: &SaveSession) -> bool
    {
        return match self
        {
            LiveSaves::Keep => true,
            LiveSaves::Restore => false,
            LiveSaves::Auto => session.live_owned,
        };
    }
}

/// A game that is still running must never have its saves captured or
/// overwritten. Unknown ownership fails closed by refusing to proceed.
pub(super) fn ensure_game_process_stopped(session: &SaveSession) -> Result<(), AppError>
{
    if let Some(pid) = session.game.pid
        && is_process_alive_with_identity(pid, session.game.pid_start)
    {
        return Err(AppError::Usage(format!(
            "the game launched by save session `{}` (pid {pid}) is still running; wait for it \
             to exit before ending or recovering the session",
            session.session_id
        )));
    }
    // The launched process may have handed the game off and exited; any game
    // of this install still running can be writing the session's saves.
    if !session.game.root.is_empty()
    {
        let running = crate::game_launch::running_install_programs(Path::new(&session.game.root));
        if let Some(pid) = running.first()
        {
            return Err(AppError::Usage(format!(
                "a game of the install save session `{}` ran (pid {pid}) is still running; wait \
                 for it to exit before ending or recovering the session",
                session.session_id
            )));
        }
    }
    return Ok(());
}
