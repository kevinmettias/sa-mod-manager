
/// Begin a session, run the game launcher, and finalize the session even when
/// the launch fails. This is the shared body of the CLI and UI managed paths.
/// Record the launched game process so recovery can refuse to touch saves while
/// the game is still running. Best-effort: a missing journal is already being
/// handled by the caller.
pub(crate) fn record_session_game_pid(
    game_root: &Path,
    session_id: &str,
    pid: u32,
) -> Result<(), AppError>
{
    let mut session = read_session(game_root, session_id)?;
    session.game.pid = Some(pid);
    session.game.pid_start = process_start_ticks(pid);
    session.updated_unix = unix_now();
    write_session(game_root, &session)?;
    return Ok(());
}

/// Record the launched game's exit code on the session journal. This is
/// gameplay evidence: a clean exit (0) along with the captured save diff makes
/// a representative play checkable after the fact.
pub(crate) fn record_session_game_exit(
    game_root: &Path,
    session_id: &str,
    exit_code: Option<i64>,
)
{
    let Some(exit_code) = exit_code else {
        return;
    };
    let Ok(mut session) = read_session(game_root, session_id) else {
        return;
    };
    session.game.exit_code = Some(exit_code);
    session.updated_unix = unix_now();
    if let Err(err) = write_session(game_root, &session)
    {
        log_warn!("could not record the game exit code in the save session: {err}");
    }
}

pub(crate) fn run_managed_save_session<RunOutput>(
    request: BeginSaveSession<'_>,
    run: impl FnOnce(&str) -> Result<RunOutput, AppError>,
) -> Result<ManagedRunOutcome<RunOutput>, AppError>
{
    let game_root = request.game_root;
    let session = begin_save_session(request)?;
    // Started before the launch: how long it ran tells a game session from a
    // launcher that handed the game off and exited at once.
    let launched = std::time::Instant::now();
    let run_result = run(&session.session_id);
    // The process the launch waited on may have handed the game off (GTA V's
    // executable started directly, a game Steam restarts) and exited while
    // the game plays on. Ending now would capture, then put the player's own
    // saves back under a game that is still saving.
    if run_result.is_ok()
    {
        crate::game_launch::wait_for_handed_off_game(game_root, launched.elapsed());
    }
    let ended = end_save_session(game_root, Some(&session.session_id), LiveSaves::Restore);
    return Ok(ManagedRunOutcome {
        run: run_result,
        ended,
    });
}

pub(crate) fn end_save_session(
    game_root: &Path,
    session_id: Option<&str>,
    live: LiveSaves,
) -> Result<SaveSessionEnd, AppError>
{
    let keep_live = live.is_keeping();
    let session_id = match session_id
    {
        Some(id) => id.to_string(),
        None => active_session(game_root)
            .map(|session| session.session_id)
            .ok_or_else(|| AppError::Usage("no managed save session is active".to_string()))?,
    };
    let mut session = read_session(game_root, &session_id)?;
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
    let captured = match capture_save_set_with_options(CaptureRequest {
        game_root,
        name: &session.save_set,
        roots: &sources,
        reason: "managed session end",
        source: "session",
        make_active: true,
        options: CaptureOptions {
            parent_override: Some(&session.revision),
            revision_id: Some(&capture_id),
        },
    })
    {
        Ok(captured) => captured,
        Err(err) =>
        {
            session
                .notes
                .push(format!("capture failed: {err}"));
            write_session(game_root, &session)?;
            return Err(AppError::Tool(format!(
                "the session's saves could not be captured; session {session_id} was left for recovery: {err}"
            )));
        }
    };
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
        for (index, root) in session.roots.iter().enumerate()
        {
            let manifest = SaveRootManifest {
                label: root.label.clone(),
                files: root.pre_files.clone(),
                total_bytes: root.pre_bytes,
            };
                let pre_root_directory_value_2 = pre_root_directory(game_root, &session_id, index);
            match replace_root_from_manifest(
                Path::new(&root.path),
                &pre_root_directory_value_2,
                &manifest,
            )
            {
                Ok(files) => restored_files += files,
                Err(err) => return record_restore_failure(SessionRestoreFailure {
                    game_root,
                    session_id: &session_id,
                    session: &mut session,
                    captured: &captured,
                    error: err,
                }),
            }
        }
        session.notes.push(format!(
            "restored the pre-session live saves ({} file(s))",
            restored_files
        ));
    }
    else
    {
        session
            .notes
            .push("left the selected save set materialized (--keep-live)".to_string());
    }

    // Record what the live roots look like now, so the next session can detect
    // changes made outside the manager.
    let mut index = read_save_set_index(game_root, &session.save_set)?;
    index.last_live = Some(if live_restored
    {
        manifests_for_session_roots(&session)
    }
    else
    {
        manifest_for_roots(&sources)?
    });
    write_save_set_index(game_root, &index)?;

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

/// Whether ending a session leaves the live saves in place or restores them.
#[derive(Clone, Copy)]
pub(crate) enum LiveSaves
{
    Keep,
    Restore,
}

impl LiveSaves
{
    fn is_keeping(self) -> bool
    {
        return matches!(self, LiveSaves::Keep);
    }
}

/// A game that is still running must never have its saves captured or
/// overwritten. Unknown ownership fails closed by refusing to proceed.
fn ensure_game_process_stopped(session: &SaveSession) -> Result<(), AppError>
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
