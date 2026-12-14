//! Recovering sessions left unfinalized: capture any progress, restore the pre-session live saves and finalize.

use super::super::save_sets::{
    CaptureOptions, CaptureRequest, SaveRootManifest, capture_save_set_with_options,
    manifest_for_roots, read_save_set_index, replace_root_from_manifest, write_save_set_index,
};
use super::super::transaction::is_process_alive_with_identity;
use super::{Serialize, Path, SaveSession, SaveSetRevision, AppError, captured_diff, SessionState, unix_now, write_session, list_sessions, PathBuf, source_roots, manifests_for_session_roots, session_directory, pre_root_directory, fs, release_root_locks, safe_name, state_directory};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionRecovery
{
    pub(crate) session_id: String,
    pub(crate) save_set: String,
    pub(crate) recovered_revision: Option<String>,
    pub(crate) live_restored: bool,
    pub(crate) notes: Vec<String>,
}

pub(super) fn is_manifests_equal(left: &[SaveRootManifest], right: &[SaveRootManifest]) -> bool
{
    if left.len() != right.len()
    {
        return false;
    }
    return left.iter().zip(right.iter()).all(|(left, right)| {
        left.files.len() == right.files.len()
            && left
                .files
                .iter()
                .zip(right.files.iter())
                .all(|(left, right)| {
                    left.path == right.path && left.sha256 == right.sha256
                })
    });
}

/// Record a recovered revision on the session being finished.
pub(super) fn record_recovery_capture(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
    captured: &SaveSetRevision,
) -> Result<(), AppError>
{
            report.recovered_revision = Some(captured.id.clone());
            session.result_diff = captured_diff(game_root, session, &captured.id);
            session.revisions.result = Some(captured.id.clone());
            session.transition(SessionState::Captured)?;
            session.updated_unix = unix_now();
            session
                .notes
                .push(format!("recovery captured revision {}", captured.id));
            write_session(game_root, session)?;

    return Ok(());
}

/// Note a failed recovery capture on the session and in the report.
pub(super) fn record_recovery_capture_failure(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
    err: AppError,
) -> Result<(), AppError>
{
            session
                .notes
                .push(format!("recovery capture failed: {err}"));
            write_session(game_root, session)?;
            report
                .notes
                .push(format!("not restored; capture failed: {err}"));

    return Ok(());
}

/// Recover every session that was not finalized. Progress made inside the game
/// is captured first; the pre-session live set is then restored.
pub(crate) fn recover_save_sessions(
    game_root: &Path,
) -> Result<Vec<SaveSessionRecovery>, AppError>
{
    let mut reports = Vec::new();
    for mut session in list_sessions(game_root)
    {
        if session.is_finalized()
        {
            continue;
        }
        // Never rewrite saves underneath a game that is still running: the
        // journal records the launched process for exactly this check.
        if let Some(pid) = session.game.pid
            && is_process_alive_with_identity(pid, session.game.pid_start)
        {
            reports.push(SaveSessionRecovery {
                session_id: session.session_id.clone(),
                save_set: session.save_set.clone(),
                recovered_revision: None,
                live_restored: false,
                notes: vec![format!(
                    "the game process {pid} is still running; exit it before recovering \
                     this session"
                )],
            });
            continue;
        }
        let roots: Vec<(String, PathBuf)> = session
            .roots
            .iter()
            .map(|root| (root.label.clone(), PathBuf::from(&root.path)))
            .collect();
        let sources = source_roots(&roots);
        let pre_manifests = manifests_for_session_roots(&session);
        let pre_directory = session_directory(game_root, &session.session_id).join("pre");
        let mut report = SaveSessionRecovery {
            session_id: session.session_id.clone(),
            save_set: session.save_set.clone(),
            recovered_revision: None,
            live_restored: false,
            notes: Vec::new(),
        };
        // A session that began over empty roots recorded empty manifests and
        // (before begin always created it) no snapshot directory. That is an
        // empty snapshot to restore, not a missing one.
        let snapshot_was_empty = pre_manifests.iter().all(|manifest| manifest.files.is_empty());
        if !pre_directory.is_dir() && snapshot_was_empty
        {
            for index in 0..session.roots.len()
            {
                let pre_root_directory_value = pre_root_directory(game_root, &session.session_id, index);
                fs::create_dir_all(pre_root_directory_value)?;
            }
        }
        if !pre_directory.is_dir()
        {
            session.pending_capture_id = None;
            session.transition(SessionState::Finalized)?;
            session
                .notes
                .push("recovery found no pre-session snapshot".to_string());
            write_session(game_root, &session)?;
            release_root_locks(game_root, &session);
            report
                .notes
                .push("no pre-session snapshot; nothing to restore".to_string());
            reports.push(report);
            continue;
        }
        let actual = manifest_for_roots(&sources)?;
        // Distinguish game progress from a partial materialize/restore. If the
        // session already recorded a capture (`captured`/`restoring`), the
        // current files may be a partially restored mixture; capture nothing
        // and finish the restore. Only a `materialized` session that ran the
        // game can have new progress worth capturing.
        let already_captured = session.revisions.result.is_some()
            && matches!(
                session.session_state(),
                Some(
                    SessionState::Captured
                        | SessionState::Restoring
                        | SessionState::RestoreFailed
                        | SessionState::Restored
                )
            );
        if already_captured
        {
            if session.result_diff.is_none()
                && let Some(revision) = session.revisions.result.as_deref()
            {
                session.result_diff = captured_diff(game_root, &session, revision);
            }
            report.recovered_revision = session.revisions.result.clone();
            session.notes.push(format!(
                "progress was already captured as {}; completing the restore",
                session
                    .revisions.result
                    .as_deref()
                    .unwrap_or("(unknown)")
            ));
            write_session(game_root, &session)?;
        }
        else if session.session_state() == Some(SessionState::Materialized) && !is_manifests_equal(&pre_manifests, &actual)
        {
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
            session.pending_capture_id = Some(capture_id.clone());
            session.updated_unix = unix_now();
            write_session(game_root, &session)?;
            match capture_save_set_with_options(CaptureRequest {
                game_root,
                name: &session.save_set,
                roots: &sources,
                reason: "recovered from an interrupted session",
                source: "recovered",
                make_active: false,
                options: CaptureOptions {
                    parent_override: Some(&session.revision),
                    revision_id: Some(&capture_id),
                },
            })
            {
                Ok(captured) => record_recovery_capture(game_root, &mut session, &mut report, &captured)?,
                Err(err) =>
                {
                    record_recovery_capture_failure(game_root, &mut session, &mut report, err)?;
                    reports.push(report);
                    continue;
                }
            }
        }
        else if session.session_state() != Some(SessionState::Materialized)
        {
            session.notes.push(format!(
                "no game progress to capture (session state `{}`); restoring the pre-session \
                 live set",
                session.state
            ));
            write_session(game_root, &session)?;
        }
        session.transition(SessionState::Restoring)?;
        session.updated_unix = unix_now();
        write_session(game_root, &session)?;
        let mut restored = 0usize;
        let mut restore_error = None;
        for (index, root) in session.roots.iter().enumerate()
        {
            let manifest = &pre_manifests[index];
                let pre_root_directory_value = pre_root_directory(game_root, &session.session_id, index);
            match replace_root_from_manifest(
                Path::new(&root.path),
                &pre_root_directory_value,
                manifest,
            )
            {
                Ok(files) => restored += files,
                Err(err) =>
                {
                    restore_error = Some(format!("{err}"));
                    break;
                }
            }
        }
        if let Some(err) = restore_error
        {
            session.transition(SessionState::RestoreFailed)?;
            session.notes.push(format!("recovery restore failed: {err}"));
            write_session(game_root, &session)?;
            report
                .notes
                .push(format!("not restored: {err}"));
            reports.push(report);
            continue;
        }
        let mut index = read_save_set_index(game_root, &session.save_set)?;
        index.last_live = Some(pre_manifests);
        write_save_set_index(game_root, &index)?;
        session.pending_capture_id = None;
        session.transition(SessionState::Finalized)?;
        session.updated_unix = unix_now();
        session.notes.push(format!(
            "recovered: restored the pre-session live saves ({} file(s))",
            restored
        ));
        write_session(game_root, &session)?;
        let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
        release_root_locks(game_root, &session);
        report.live_restored = true;
        reports.push(report);
    }
    return Ok(reports);
}
