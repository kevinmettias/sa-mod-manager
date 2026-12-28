//! Recovering sessions left unfinalized: capture any progress, restore the pre-session live saves and finalize.

use super::super::save_sets::{
    CaptureOptions, CaptureRequest, FolderHolder, HoldingSet, NewSaveSetSource, SaveRootManifest,
    capture_save_set_with_options, create_save_set, is_save_set_present,
    manifest_for_roots, read_save_set_index, write_save_set_index, SetLock,
    apply_manifest_timestamps,
};
use super::super::transaction::{is_process_alive, is_process_alive_with_identity};
use super::end::{LOST_FOLDER_NOTE, revision_roots};
use super::outside_changes::SaveFiles;
use super::folder_access::{FolderAccess, folder_access};
use super::put_back::{LaterSaves, put_saves_back};
use super::{log_warn, Serialize, Path, SaveSession, SaveSetRevision, AppError, captured_diff, SessionState, unix_now, write_session, list_sessions, PathBuf, source_roots, manifests_for_session_roots, session_directory, pre_root_directory, fs, release_root_locks, safe_name, state_directory};

#[derive(Clone, Debug, Serialize)]
pub struct SaveSessionRecovery
{
    pub session_id: String,
    pub save_set: String,
    pub recovered_revision: Option<String>,
    pub live_restored: bool,
    /// The session is over. Otherwise it was left alone, and the notes say why.
    pub finished: bool,
    pub notes: Vec<String>,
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

/// Sessions in the order they were played, so that the last one is what its set
/// goes on from.
fn oldest_first(game_root: &Path) -> impl Iterator<Item = SaveSession>
{
    return list_sessions(game_root).into_iter().rev();
}

/// Recover every session that was not finalized. Progress made inside the game
/// is captured first; the pre-session live set is then restored.
pub fn recover_save_sessions(
    game_root: &Path,
) -> Result<Vec<SaveSessionRecovery>, AppError>
{
    let mut reports = Vec::new();
    for session in oldest_first(game_root)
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
    if session.given_up
    {
        return true;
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
pub fn recover_abandoned_sessions(
    game_root: &Path,
) -> Result<Vec<SaveSessionRecovery>, AppError>
{
    let mut reports = Vec::new();
    for session in oldest_first(game_root)
    {
        if is_session_abandoned(&session)
        {
            reports.push(recover_abandoned_session(game_root, session)?);
        }
    }
    return Ok(reports);
}

/// Recover one abandoned session, and keep in the logs what became of it.
pub(super) fn recover_abandoned_session(game_root: &Path, session: SaveSession) -> Result<SaveSessionRecovery, AppError>
{
    let session_id = session.session_id.clone();
    let was_waiting = session.waiting;
    let report = recover_session(game_root, session)?;
    if !report.finished
    {
        let message = format!(
            "save session `{session_id}` of {}, which an earlier launch left unfinished, could not be recovered yet: {}",
            game_root.display(),
            report.notes.join("; ")
        );
        log_warn!("{message}");
        if !was_waiting
        {
            crate::logging::record_shared_problem("not recovered", &message);
        }
        return Ok(report);
    }
    let message = format!(
        "recovered save session `{session_id}` of {}, which an earlier launch left \
         unfinished: {}",
        game_root.display(),
        recovery_summary(&report)
    );
    log_warn!("{message}");
    crate::logging::record_shared_problem("recovered", &message);
    return Ok(report);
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
/// back, and finalize it.
fn recover_session(game_root: &Path, mut session: SaveSession) -> Result<SaveSessionRecovery, AppError>
{
    let mut report = SaveSessionRecovery {
        session_id: session.session_id.clone(),
        save_set: session.save_set.clone(),
        recovered_revision: None,
        live_restored: false,
        finished: false,
        notes: Vec::new(),
    };
    if let Some(reason) = still_running(&session)
    {
        report.notes.push(reason);
        return Ok(report);
    }
    match folder_access(game_root, &session)?
    {
        FolderAccess::Free => session.waiting = false,
        FolderAccess::Wait(reason) =>
        {
            session.waiting = true;
            session.updated_unix = unix_now();
            write_session(game_root, &session)?;
            let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
            report.notes.push(format!("{reason}; the session is recovered when it is free again"));
            return Ok(report);
        }
        FolderAccess::TakenOver(install) =>
        {
            let note = format!(
                "the install at {} played in the save folder since, so its saves were left as they are; a \
                 save set of that install keeps what this session had saved, and the saves from before it are in {}",
                install.display(),
                session_directory(game_root, &session.session_id).join("pre").display()
            );
            session.waiting = false;
            finalize(game_root, &mut session, note.clone())?;
            report.notes.push(note);
            report.finished = true;
            return Ok(report);
        }
    }
    let pre_directory = session_directory(game_root, &session.session_id).join("pre");
    // A session that began over empty roots recorded empty manifests and
    // (before begin always created it) no snapshot directory. That is an
    // empty snapshot to restore, not a missing one.
    let snapshot_was_empty = session.roots.iter().all(|root| root.pre_files.is_empty());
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
        report.finished = true;
        return Ok(report);
    }
    // A session that ran the game, or captured what it left, has its set's
    // saves in the folder, with whatever was played on them since. A swap or a
    // restore cut short leaves a mixture instead, and no progress in it.
    if matches!(session.session_state(), Some(SessionState::Materialized | SessionState::Captured))
    {
        match keep_session_progress(game_root, &mut session, &mut report)
        {
            Ok(live) if session.live_owned =>
            {
                keep_session_saves(game_root, &mut session, &live)?;
                report.finished = true;
                return Ok(report);
            }
            Ok(_) => {}
            // The set cannot take anything, now or later. Its saves stay where
            // they are when the folder is its own; otherwise they are copied
            // aside, and those from before the session come back.
            Err(err) if read_save_set_index(game_root, &session.save_set).is_err() =>
            {
                report.notes.push(format!("save set `{}` could not keep the saves: {err}", session.save_set));
                if is_folder_of_set(game_root, &session)?
                {
                    finalize(game_root, &mut session, format!("recovered: left the saves in place ({err})"))?;
                    report.finished = true;
                    return Ok(report);
                }
            }
            Err(err) =>
            {
                record_recovery_capture_failure(game_root, &mut session, &mut report, err)?;
                return Ok(report);
            }
        }
    }
    else
    {
        note_captured_progress(game_root, &mut session, &mut report);
    }
    restore_pre_session_saves(game_root, &mut session, &mut report)?;
    return Ok(report);
}

/// Whether the folder's record names the session's own set.
fn is_folder_of_set(game_root: &Path, session: &SaveSession) -> Result<bool, AppError>
{
    let roots = session_folders(session);
    let sources = source_roots(&roots);
    let holder = FolderHolder::find(game_root, &session.save_set, &sources, &manifest_for_roots(game_root, &sources)?);
    return Ok(holder.set.is_some_and(|set| return set.is(game_root, &session.save_set)));
}

/// Why a session must be left alone: its game still runs, or the manager that
/// began it does and is to end it. Saves are never rewritten underneath either.
fn still_running(session: &SaveSession) -> Option<String>
{
    if let Some(pid) = session.game.pid
        && is_process_alive_with_identity(pid, session.game.pid_start)
    {
        return Some(format!(
            "the game process {pid} is still running; exit it before recovering this session"
        ));
    }
    return session
        .owner_pid
        .filter(|pid| return !session.given_up && *pid != std::process::id())
        .filter(|pid| return is_process_alive_with_identity(*pid, session.owner_pid_start))
        .map(|pid| return format!(
            "the manager process {pid} that began this session is still running and ends it when the game exits"
        ));
}

/// Leave the session's saves in the save folder and finalize it: the folder
/// holds the set's line, recorded so the next session of the set changes
/// nothing. Recovery used to put the pre-session saves back, which undid the
/// progress (an autosave written before a freeze) in the folder the player
/// and a cloud-save client see. `live` is what the set has of the folder.
fn keep_session_saves(
    game_root: &Path,
    session: &mut SaveSession,
    live: &[SaveRootManifest],
) -> Result<(), AppError>
{
    for (root, manifest) in session.roots.iter().zip(live)
    {
        if let Err(err) = apply_manifest_timestamps(Path::new(&root.path), manifest)
        {
            log_warn!(
                "could not restore the save modification times under {}: {err}",
                root.path
            );
        }
    }
    let roots = session_folders(session);
    let changing = SetLock::wait_for(game_root, &session.save_set)?;
    let mut index = read_save_set_index(game_root, &session.save_set)?;
    let set = HoldingSet::new(game_root, &session.save_set);
    let revision = session.revisions.result.as_deref().unwrap_or(&session.revision);
    FolderHolder::record(game_root, &source_roots(&roots), Some(&set), Some(revision), live)?;
    index.last_live = Some(live.to_vec());
    write_save_set_index(game_root, &index)?;
    drop(changing);
    return finalize(game_root, session, "recovered: left the session's saves in place".to_string());
}

pub(super) fn session_folders(session: &SaveSession) -> Vec<(String, PathBuf)>
{
    return session
        .roots
        .iter()
        .map(|root| (root.label.clone(), PathBuf::from(&root.path)))
        .collect();
}

fn finalize(game_root: &Path, session: &mut SaveSession, note: String) -> Result<(), AppError>
{
    session.pending_capture_id = None;
    session.transition(SessionState::Finalized)?;
    session.updated_unix = unix_now();
    session.notes.push(note);
    write_session(game_root, session)?;
    let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
    release_root_locks(game_root, session);
    return Ok(());
}

/// Say which revision has the progress of a session that was captured before.
fn note_captured_progress(game_root: &Path, session: &mut SaveSession, report: &mut SaveSessionRecovery)
{
    let Some(revision) = session.revisions.result.clone() else
    {
        session.notes.push(format!(
            "no game progress to capture (session state `{}`); restoring the pre-session live set",
            session.state
        ));
        return;
    };
    if session.result_diff.is_none()
    {
        session.result_diff = captured_diff(game_root, session, &revision);
    }
    session.notes.push(format!("progress was already captured as {revision}"));
    report.recovered_revision = Some(revision);
}

/// Keep what was saved during the session, or on its saves after it broke off,
/// as the set's newest revision. Returns what the set then has of the folder.
fn keep_session_progress(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
) -> Result<Vec<SaveRootManifest>, AppError>
{
    let roots = session_folders(session);
    let sources = source_roots(&roots);
    if !is_save_set_present(game_root, &session.save_set)
    {
        // The set was removed while its session was open. What the folder holds
        // is all there is left of it.
        create_save_set(
            game_root,
            &session.save_set,
            Some("made again by recovery: the set was removed while its session was open"),
            NewSaveSetSource::Live(&sources),
        )?;
        report.notes.push(format!("save set `{}` was gone and was made again", session.save_set));
        session.revisions.result = None;
        session.revision = read_save_set_index(game_root, &session.save_set)?.active.unwrap_or_default();
    }
    let index = read_save_set_index(game_root, &session.save_set)?;
    let actual = manifest_for_roots(game_root, &sources)?;
    let is_there = |manifests: &[SaveRootManifest]| -> bool {
        return !manifests.is_empty() && is_manifests_equal(manifests, &actual);
    };
    let last = session.revisions.result.clone().unwrap_or_else(|| return session.revision.clone());
    let known = revision_roots(&index, &last);
    if is_there(known) || is_there(&manifests_for_session_roots(session))
    {
        if session.revisions.result.is_some()
        {
            note_captured_progress(game_root, session, report);
        }
        return Ok(actual);
    }
    // While the session waited for its folder, the set may have been played
    // elsewhere or told to go on from another revision. That is newer.
    let is_newest = index.active.as_ref().is_none_or(|active| {
        return *active == last || *active == session.revision || session.pending_capture_id.as_ref() == Some(active);
    });
    let is_lost = SaveFiles::of(game_root, session.adapter.as_deref()).is_folder_lost(known, &actual)?;
    let capture_id = session.pending_capture_id.clone().unwrap_or_else(|| {
        format!("session-{}-{}", safe_name(&session.session_id), unix_now())
    });
    session.pending_capture_id = Some(capture_id.clone());
    session.updated_unix = unix_now();
    write_session(game_root, session)?;
    let captured = capture_save_set_with_options(CaptureRequest {
        game_root,
        name: &session.save_set,
        roots: &sources,
        reason: "recovered from an interrupted session",
        source: "recovered",
        // The game ran on the set's saves and wrote these: progress, as a
        // session's end captures it, so the set's next session continues
        // from it. Left inactive, the launch that recovered it began its own
        // session from the revision before it, and an autosave written
        // before a freeze vanished from the game.
        make_active: !is_lost && is_newest,
        options: CaptureOptions {
            parent_override: Some(&last),
            revision_id: Some(&capture_id),
        },
    })?;
    if is_lost
    {
        report.notes.push(LOST_FOLDER_NOTE.to_string());
    }
    else if !is_newest
    {
        report.notes.push(format!(
            "save set `{}` has gone on from another revision since, so it does not go on from {}; \
             `saves set activate` changes that",
            session.save_set, captured.id
        ));
    }
    record_recovery_capture(game_root, session, report, &captured)?;
    return Ok(captured.roots);
}

/// Put the pre-session live saves back and finalize the session.
fn restore_pre_session_saves(
    game_root: &Path,
    session: &mut SaveSession,
    report: &mut SaveSessionRecovery,
) -> Result<(), AppError>
{
    session.transition(SessionState::Restoring)?;
    session.updated_unix = unix_now();
    write_session(game_root, session)?;
    let done = match put_saves_back(game_root, session, LaterSaves::Stay)
    {
        Ok(done) => done,
        Err(err) => return record_restore_failure(game_root, session, report, &err),
    };
    let changing = SetLock::wait_for(game_root, &session.save_set)?;
    if let Ok(mut index) = read_save_set_index(game_root, &session.save_set)
    {
        index.last_live = Some(manifests_for_session_roots(session));
        write_save_set_index(game_root, &index)?;
    }
    drop(changing);
    if !done.later.is_empty()
    {
        report.notes.push(done.note());
    }
    finalize(game_root, session, format!("recovered: {}", done.note()))?;
    report.live_restored = true;
    report.finished = true;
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
