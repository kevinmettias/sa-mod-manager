//! Recovering sessions left unfinalized: capture any progress, restore the pre-session live saves and finalize.

use super::super::save_sets::{
    CaptureOptions, CaptureRequest, SaveRootManifest, capture_save_set_with_options,
    manifest_for_roots, read_save_set_index, replace_root_from_manifest, write_save_set_index,
    apply_manifest_timestamps,
};
use super::super::transaction::{is_process_alive, is_process_alive_with_identity};
use super::{log_warn, Serialize, Path, SaveSession, SaveSetRevision, AppError, captured_diff, SessionState, unix_now, write_session, list_sessions, PathBuf, source_roots, manifests_for_session_roots, session_directory, pre_root_directory, fs, release_root_locks, safe_name, state_directory};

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
    for session in list_sessions(game_root)
    {
        if session.is_finalized()
        {
            continue;
        }
        let report = recover_session(game_root, session)?;
        reports.push(report);
    }
    return Ok(reports);
}

/// Whether a session can no longer be ended by the launch that began it:
/// neither its game nor the manager process that began it still runs. Steam's
/// Stop, or a closed launch prompt, kills the manager between the game's exit
/// and the end of the session; the next launch recovers a session left like
/// that instead of refusing to start.
pub(crate) fn is_session_abandoned(session: &SaveSession) -> bool
{
    if session.is_finalized()
    {
        return false;
    }
    if let Some(pid) = session.game.pid
        && is_process_alive_with_identity(pid, session.game.pid_start)
    {
        return false;
    }
    return match session.owner_pid
    {
        Some(pid) => !is_process_alive_with_identity(pid, session.owner_pid_start),
        // A journal written before the owner was recorded names the process
        // that began it in its id: `save-<time>-<pid>-<nanos>-<sequence>`.
        None => session_id_process(&session.session_id).is_none_or(|pid| !is_process_alive(pid)),
    };
}

/// The process id a session id was minted with.
fn session_id_process(session_id: &str) -> Option<u32>
{
    return session_id
        .split('-')
        .nth(SESSION_ID_PROCESS_FIELD)
        .and_then(|pid| pid.parse().ok());
}

/// Where the process id sits among a session id's `-`-separated fields:
/// `save`, the time, then the process.
const SESSION_ID_PROCESS_FIELD: usize = 2;

/// Recover a game root's abandoned sessions before a new one begins, so a
/// launch killed part way never blocks the next one. A session another launch
/// is still running is left alone for the caller to report.
pub(crate) fn recover_abandoned_sessions(
    game_root: &Path,
) -> Result<Vec<SaveSessionRecovery>, AppError>
{
    let mut reports = Vec::new();
    for session in list_sessions(game_root)
    {
        if !is_session_abandoned(&session)
        {
            continue;
        }
        let session_id = session.session_id.clone();
        let report = recover_session(game_root, session)?;
        let message = format!(
            "recovered save session `{session_id}` of {}, which an earlier launch left \
             unfinished: {}",
            game_root.display(),
            recovery_summary(&report)
        );
        log_warn!("{message}");
        crate::logging::record_shared_problem("recovered", &message);
        reports.push(report);
    }
    return Ok(reports);
}

/// One line on what a recovery did, for the logs.
fn recovery_summary(report: &SaveSessionRecovery) -> String
{
    let mut parts = Vec::new();
    if let Some(revision) = &report.recovered_revision
    {
        parts.push(format!("game progress kept as revision {revision}"));
    }
    if report.live_restored
    {
        parts.push("the saves from before the launch were put back".to_string());
    }
    else
    {
        parts.push("the session's saves were left in place".to_string());
    }
    parts.extend(report.notes.iter().cloned());
    return parts.join("; ");
}

/// Recover one session that was not finalized: capture any progress the game
/// made, then leave the session's saves in place, or put the pre-session saves
/// back where an interruption left a mixture, and finalize it.
fn recover_session(game_root: &Path, mut session: SaveSession) -> Result<SaveSessionRecovery, AppError>
{
    let mut report = SaveSessionRecovery {
        session_id: session.session_id.clone(),
        save_set: session.save_set.clone(),
        recovered_revision: None,
        live_restored: false,
        notes: Vec::new(),
    };
    // Never rewrite saves underneath a game that is still running: the
    // journal records the launched process for exactly this check.
    if let Some(pid) = session.game.pid
        && is_process_alive_with_identity(pid, session.game.pid_start)
    {
        report.notes.push(format!(
            "the game process {pid} is still running; exit it before recovering this session"
        ));
        return Ok(report);
    }
    let pre_manifests = manifests_for_session_roots(&session);
    let pre_directory = session_directory(game_root, &session.session_id).join("pre");
    // A session that began over empty roots recorded empty manifests and
    // (before begin always created it) no snapshot directory. That is an
    // empty snapshot to restore, not a missing one.
    let snapshot_was_empty = pre_manifests.iter().all(|manifest| manifest.files.is_empty());
    if !pre_directory.is_dir() && snapshot_was_empty
    {
        for index in 0..session.roots.len()
        {
            let pre = pre_root_directory(game_root, &session.session_id, index);
            fs::create_dir_all(pre)?;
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
        return Ok(report);
    }
    // Read before the progress is kept, which records a capture.
    let was_materialized = session.session_state() == Some(SessionState::Materialized);
    let was_captured = session.session_state() == Some(SessionState::Captured);
    let progress = keep_session_progress(game_root, &mut session, &mut report, &pre_manifests)?;
    if progress == SessionProgress::NotKept
    {
        return Ok(report);
    }
    // A session that ran the game holds the set's saves in the save folder,
    // and one that captured them holds exactly its capture: they stay, as a
    // session's end leaves them. A swap or a restore cut short leaves a
    // mixture, which the pre-session saves replace.
    if session.live_owned && (was_materialized || (was_captured && is_live_the_capture(game_root, &session)))
    {
        keep_session_saves(game_root, &mut session, &mut report)?;
        return Ok(report);
    }
    restore_pre_session_saves(game_root, &mut session, &mut report, pre_manifests)?;
    return Ok(report);
}

/// Whether the save folder holds exactly the session's captured revision.
fn is_live_the_capture(game_root: &Path, session: &SaveSession) -> bool
{
    let Some(captured) = session.revisions.result.as_deref() else {
        return false;
    };
    let Ok(index) = read_save_set_index(game_root, &session.save_set) else {
        return false;
    };
    let Some(revision) = index.revisions.iter().find(|revision| revision.id == captured) else {
        return false;
    };
    let roots: Vec<(String, PathBuf)> = session
        .roots
        .iter()
        .map(|root| (root.label.clone(), PathBuf::from(&root.path)))
        .collect();
    return manifest_for_roots(game_root, &source_roots(&roots))
        .is_ok_and(|live| super::super::save_sets::manifest_differences(&revision.roots, &live).is_empty());
}

/// Leave the session's saves in the save folder and finalize it: the folder
/// holds the set's line, recorded so the next session of the set changes
/// nothing. Recovery used to put the pre-session saves back, which undid the
/// progress (an autosave written before a freeze) in the folder the player
/// and a cloud-save client see.
fn keep_session_saves(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
) -> Result<(), AppError>
{
    let roots: Vec<(String, PathBuf)> = session
        .roots
        .iter()
        .map(|root| (root.label.clone(), PathBuf::from(&root.path)))
        .collect();
    let live = manifest_for_roots(game_root, &source_roots(&roots))?;
    for ((_, root_path), manifest) in roots.iter().zip(live.iter())
    {
        if let Err(err) = apply_manifest_timestamps(root_path, manifest)
        {
            log_warn!(
                "could not restore the save modification times under {}: {err}",
                root_path.display()
            );
        }
    }
    let mut index = read_save_set_index(game_root, &session.save_set)?;
    index.last_live = Some(live);
    write_save_set_index(game_root, &index)?;
    session.pending_capture_id = None;
    session.transition(SessionState::Finalized)?;
    session.updated_unix = unix_now();
    session
        .notes
        .push("recovered: left the session's saves in place".to_string());
    write_session(game_root, session)?;
    let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
    release_root_locks(game_root, session);
    report.live_restored = false;
    return Ok(());
}

/// Whether the game progress of a session being recovered was kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SessionProgress
{
    /// Kept as a revision, already kept, or there was none to keep.
    Kept,
    /// The capture failed: the live saves must stay as they are.
    NotKept,
}

/// Keep what the game saved during the session before the pre-session saves go
/// back.
fn keep_session_progress(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
    pre_manifests: &[SaveRootManifest],
) -> Result<SessionProgress, AppError>
{
    let roots: Vec<(String, PathBuf)> = session
        .roots
        .iter()
        .map(|root| (root.label.clone(), PathBuf::from(&root.path)))
        .collect();
    let sources = source_roots(&roots);
    let actual = manifest_for_roots(game_root, &sources)?;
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
            session.result_diff = captured_diff(game_root, session, revision);
        }
        report.recovered_revision = session.revisions.result.clone();
        session.notes.push(format!(
            "progress was already captured as {}; completing the restore",
            session.revisions.result.as_deref().unwrap_or("(unknown)")
        ));
        write_session(game_root, session)?;
        return Ok(SessionProgress::Kept);
    }
    if session.session_state() != Some(SessionState::Materialized)
    {
        session.notes.push(format!(
            "no game progress to capture (session state `{}`); restoring the pre-session \
             live set",
            session.state
        ));
        write_session(game_root, session)?;
        return Ok(SessionProgress::Kept);
    }
    if is_manifests_equal(pre_manifests, &actual)
    {
        return Ok(SessionProgress::Kept);
    }
    let capture_id = session.pending_capture_id.clone().unwrap_or_else(|| {
        format!("session-{}-{}", safe_name(&session.session_id), unix_now())
    });
    session.pending_capture_id = Some(capture_id.clone());
    session.updated_unix = unix_now();
    write_session(game_root, session)?;
    let parent = session.revision.clone();
    let save_set = session.save_set.clone();
    let captured = capture_save_set_with_options(CaptureRequest {
        game_root,
        name: &save_set,
        roots: &sources,
        reason: "recovered from an interrupted session",
        source: "recovered",
        // The game ran on the set's saves and wrote these: progress, as a
        // session's end captures it, so the set's next session continues
        // from it. Left inactive, the launch that recovered it began its own
        // session from the revision before it, and an autosave written
        // before a freeze vanished from the game.
        make_active: true,
        options: CaptureOptions {
            parent_override: Some(&parent),
            revision_id: Some(&capture_id),
        },
    });
    match captured
    {
        Ok(captured) => record_recovery_capture(game_root, session, report, &captured)?,
        Err(err) =>
        {
            record_recovery_capture_failure(game_root, session, report, err)?;
            return Ok(SessionProgress::NotKept);
        }
    }
    return Ok(SessionProgress::Kept);
}

/// Put the pre-session live saves back and finalize the session.
fn restore_pre_session_saves(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
    pre_manifests: Vec<SaveRootManifest>,
) -> Result<(), AppError>
{
    session.transition(SessionState::Restoring)?;
    session.updated_unix = unix_now();
    write_session(game_root, session)?;
    let mut restored = 0usize;
    for (index, (root, manifest)) in session.roots.iter().zip(pre_manifests.iter()).enumerate()
    {
        let pre = pre_root_directory(game_root, &session.session_id, index);
        match replace_root_from_manifest(game_root, Path::new(&root.path), &pre, manifest)
        {
            Ok(files) => restored = restored.saturating_add(files),
            Err(err) => return record_restore_failure(game_root, session, report, &err),
        }
    }
    let mut index = read_save_set_index(game_root, &session.save_set)?;
    index.last_live = Some(pre_manifests);
    write_save_set_index(game_root, &index)?;
    session.pending_capture_id = None;
    session.transition(SessionState::Finalized)?;
    session.updated_unix = unix_now();
    session.notes.push(format!(
        "recovered: restored the pre-session live saves ({restored} file(s))"
    ));
    write_session(game_root, session)?;
    let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
    release_root_locks(game_root, session);
    report.live_restored = true;
    return Ok(());
}

/// Leave the session `restore-failed`, still recoverable, and say why.
fn record_restore_failure(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
    err: &AppError,
) -> Result<(), AppError>
{
    session.transition(SessionState::RestoreFailed)?;
    session.notes.push(format!("recovery restore failed: {err}"));
    write_session(game_root, session)?;
    report.notes.push(format!("not restored: {err}"));
    return Ok(());
}
