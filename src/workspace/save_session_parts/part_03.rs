
/// Warn when a set's most recent session ran a different game variant or
/// executable revision. Save layouts can differ between shipped versions, so
/// this is recorded and shown, but it does not block: the user may know the
/// saves are compatible.
fn game_version_warnings(game_root: &Path, save_set: &str) -> Vec<String>
{
    let Some(current) = super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()
    else
    {
        return Vec::new();
    };
    let Some(previous) = list_sessions(game_root)
        .into_iter()
        .filter(|session| session.save_set == save_set)
        .max_by_key(|session| session.updated_unix)
    else
    {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    if let Some(previous_variant) = previous.game.variant.as_deref()
        && previous_variant != current.variant
    {
        warnings.push(format!(
            "save set `{save_set}` was last used with game variant `{previous_variant}`; \
             this launch uses `{}`",
            current.variant
        ));
    }
    let current_revision = current
        .exe_fingerprint
        .clone()
        .or_else(|| current.build_id.map(|build| format!("steam build {build}")));
    if let (Some(previous_executable), Some(current_executable)) =
        (previous.revisions.executable.as_deref(), current_revision.as_deref())
        && previous_executable != current_executable
    {
        warnings.push(format!(
            "save set `{save_set}` was last used with executable `{previous_executable}`; \
             this launch uses `{current_executable}`"
        ));
    }
    return warnings;
}

pub(crate) fn begin_save_session(
    request: BeginSaveSession<'_>,
) -> Result<SaveSession, AppError>
{
    let game_root = request.game_root;
    // A native launch uses the global launcher when one is configured, so a
    // manually wrapped native session must apply the same "observe the game,
    // not the launcher" rule; environment and VFS launches ignore the global
    // launcher.
    let launcher = if request.backend == "native"
    {
        crate::settings::selected_launcher()
            .map(str::to_string)
            .or_else(|| profile_launch_executable(game_root, request.profile).ok().flatten())
    }
    else
    {
        profile_launch_executable(game_root, request.profile)
            .ok()
            .flatten()
    };
    if let Some(launcher) = launcher
    {
        // The executable this launch will start: an explicit --variant wins.
        let variant = launch_variant(
            game_root,
            request.profile,
            crate::settings::selected_variant(),
        )
        .ok()
        .flatten();
        let direct = game_executable_path_for_variant(game_root, variant.as_deref())
            .ok()
            .flatten();
        if !is_direct_game_launcher(&launcher, direct.as_deref())
        {
            return Err(AppError::Usage(format!(
                "profile `{}` launches through `{launcher}`, which can exit before the game; a \
                 managed save session must observe the game process itself. Clear the profile \
                 launcher or launch without a managed save session.",
                request.profile
            )));
        }
    }
    let preflight = preflight_save_session(SessionPreflight {
        game_root,
        save_set: request.save_set,
        revision: request.revision,
        roots: request.roots,
        profile: Some(request.profile),
    })?;
    let cloud_sync = preflight.cloud_sync;
    if cloud_sync && !request.allow_cloud
    {
        return Err(AppError::Usage(
            "a save root appears to be cloud-synced; managed sessions can conflict with the \
             sync client. Re-run with --allow-cloud to proceed."
                .to_string(),
        ));
    }
    let external_changes = preflight.external_changes;
    if !external_changes.is_empty() && !request.accept_external
    {
        return Err(AppError::Usage(format!(
            "live saves changed outside the manager:\n  {}\n\
             Re-run with --accept-live to preserve them as an external revision and continue.",
            external_changes.join("\n  ")
        )));
    }
    let warnings = preflight.warnings.clone();
    let revision_id = preflight.revision;

    let session_id = new_session_id();
    let lock = SaveSessionLock::acquire(game_root, &session_id)?;
    let root_locks = SaveRootLocks::acquire(
        &root_lock_directory(game_root),
        game_root,
        &session_id,
        request.roots,
    )?;
    let directory = session_directory(game_root, &session_id);
    fs::create_dir_all(&directory)?;

    // Snapshot every live root before anything is modified.
    let mut session_roots = Vec::new();
    for (index, root) in request.roots.iter().enumerate()
    {
        let manifest = manifest_for_root(root.path, root.label)?;
        let pre = pre_root_directory(game_root, &session_id, index);
        // Created even for an empty root: recovery reads the snapshot
        // directory's existence as "a pre-session snapshot was taken", and an
        // empty shared folder is a real (empty) snapshot to restore.
        fs::create_dir_all(&pre)?;
        super::save_sets::copy_manifest_files(root.path, &manifest, &pre)?;
        // Verify the snapshot before touching live saves; a corrupt or partial
        // backup must never become the restore source.
        let copied = manifest_for_root(&pre, root.label)?;
        if copied.files.len() != manifest.files.len()
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            || copied
                .files
                .iter()
                .zip(manifest.files.iter())
                .any(|(copy, original)| {
                    copy.path != original.path || copy.sha256 != original.sha256
                })
        {
            return Err(AppError::Tool(format!(
                "the pre-session save snapshot for `{}` did not verify; live saves were not \
                 modified",
                root.path.display()
            )));
        }
        session_roots.push(SaveSessionRoot {
            label: root.label.to_string(),
            path: root.path.display().to_string(),
            pre_files: manifest.files,
            pre_bytes: manifest.total_bytes,
        });
    }
    let version_info = super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten();
    let executable_revision = version_info.as_ref().and_then(|info| {
        info.exe_fingerprint
            .clone()
            .or_else(|| info.build_id.map(|build| format!("steam build {build}")))
    });
    let game_variant = version_info.as_ref().map(|info| info.variant.clone());
    let profile_revision = profile_manifest_hash(game_root, request.profile).ok();
    let now = unix_now();
    let mut session = SaveSession {
        version: 1,
        session_id: session_id.clone(),
        state: "prepared".to_string(),
        save_set: request.save_set.to_string(),
        revision: revision_id.clone(),
        profile: request.profile.to_string(),
        game: SessionGame {
            root: game_root.display().to_string(),
            variant: game_variant,
            pid: None,
            pid_start: None,
            exit_code: None,
        },
        revisions: SessionRevisions {
            profile: profile_revision,
            executable: executable_revision,
            configuration: profile_configuration_hash(game_root, request.profile),
            result: None,
        },
        adapter: request.adapter.map(str::to_string),
        backend: request.backend.to_string(),
        roots: session_roots,
        started_unix: now,
        updated_unix: now,
        cloud_sync,
        external_changes: external_changes.clone(),
        result_diff: None,
        pending_capture_id: None,
        notes: warnings,
    };
    if !external_changes.is_empty()
    {
        match capture_save_set(CaptureRequest {
            game_root,
            name: request.save_set,
            roots: request.roots,
            reason: "live changes found before a managed session",
            source: "external",
            make_active: false,
            options: CaptureOptions::default(),
        })
        {
            Ok(captured) =>
            {
                session.notes.push(format!(
                    "preserved {} external change(s) as revision {}",
                    external_changes.len(),
                    captured.id
                ));
            }
                        Err(err) =>
            {
                return record_external_capture_failure(SessionFailureHandoff {
                    game_root,
                    session_id: &session_id,
                    session,
                    lock,
                    root_locks,
                    error: err,
                });
            }

        }
    }

    // Journal before modifying live saves.
    write_session(game_root, &session)?;

    let materialized = materialize_revision(
        game_root,
        request.save_set,
        &revision_id,
        request.roots,
    );
    return match materialized
    {
        Ok(files) => finish_materialization(SessionMaterializedHandoff {
                    game_root,
                    session,
                    lock,
                    root_locks,
                    files,
                }),

        Err(err) => record_materialize_failure(SessionFailureHandoff {
                    game_root,
                    session_id: &session_id,
                    session,
                    lock,
                    root_locks,
                    error: err,
                }),

    };
}

/// Whether a configured launcher is the same executable the game variant would
/// launch directly. A managed session waits on the process it starts, so a
/// launcher that spawns the game and exits would end the session too early.
fn is_direct_game_launcher(launcher: &str, direct: Option<&Path>) -> bool
{
    let launcher_name = Path::new(launcher)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("");
    let direct_name = direct
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .unwrap_or("");
    return !direct_name.is_empty() && launcher_name.eq_ignore_ascii_case(direct_name);
}

/// Keep the locks and leave the session recoverable when pre-session live
/// changes cannot be captured.
struct SessionFailureHandoff<'a>
{
    game_root: &'a Path,
    session_id: &'a str,
    session: SaveSession,
    lock: SaveSessionLock,
    root_locks: SaveRootLocks,
    error: AppError,
}

fn record_external_capture_failure(
    handoff: SessionFailureHandoff<'_>,
) -> Result<SaveSession, AppError>
{
    let game_root = handoff.game_root;
    let mut session = handoff.session;
    let SessionFailureHandoff {
        session_id, lock, root_locks, error: err, ..
    } = handoff;
    let _ = session_id;
    lock.keep();
    root_locks.keep();
    session.transition(SessionState::RestoreFailed)?;
    session
        .notes
        .push(format!("could not preserve external changes: {err}"));
    write_session(game_root, &session)?;
    return Err(AppError::Tool(format!(
        "external changes could not be preserved; session {session_id} was left for recovery: {err}"
    )));
}

fn finish_materialization(
    handoff: SessionMaterializedHandoff<'_>,
) -> Result<SaveSession, AppError>
{
    let game_root = handoff.game_root;
    let mut session = handoff.session;
    let SessionMaterializedHandoff { lock, root_locks, files, .. } = handoff;
    session.transition(SessionState::Materialized)?;
    session.updated_unix = unix_now();
    session
        .notes
        .push(format!("materialized {} file(s)", files));
    write_session(game_root, &session)?;
    drop(lock);
    root_locks.keep();
    return Ok(session);

}

/// Record a materialized session and hand back its state.
struct SessionMaterializedHandoff<'a>
{
    game_root: &'a Path,
    session: SaveSession,
    lock: SaveSessionLock,
    root_locks: SaveRootLocks,
    files: usize,
}

/// Keep the locks and leave the session recoverable when materialization fails.
fn record_materialize_failure(
    handoff: SessionFailureHandoff<'_>,
) -> Result<SaveSession, AppError>
{
    let game_root = handoff.game_root;
    let mut session = handoff.session;
    let SessionFailureHandoff {
        session_id, lock, root_locks, error: err, ..
    } = handoff;
    lock.keep();
    root_locks.keep();
    session
        .notes
        .push(format!("materialize failed: {err}"));
    write_session(game_root, &session)?;
    return Err(AppError::Tool(format!(
        "the save set could not be materialized; session {session_id} was left for recovery: {err}"
    )));

}

/// Leave the session recoverable when restoring the pre-session live saves
/// fails after the progress revision was captured.
struct SessionRestoreFailure<'a>
{
    game_root: &'a Path,
    session_id: &'a str,
    session: &'a mut SaveSession,
    captured: &'a SaveSetRevision,
    error: AppError,
}

fn record_restore_failure(
    failure: SessionRestoreFailure<'_>,
) -> Result<SaveSessionEnd, AppError>
{
    let game_root = failure.game_root;
    let session_id = failure.session_id;
    let session = failure.session;
    let captured = failure.captured;
    let err = failure.error;
            session.transition(SessionState::RestoreFailed)?;
            session
                .notes
                .push(format!("restore failed: {err}"));
            write_session(game_root, session)?;
            return Err(AppError::Tool(format!(
                "saves were captured as revision {} but the pre-session live set could not be restored; session {session_id} was left for recovery: {err}",
                captured.id
            )));

}

/// Record a recovered revision on the session being finished.
fn record_recovery_capture(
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
fn record_recovery_capture_failure(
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

/// The two results of a managed run, reported separately so a failed launch is
/// never confused with a failed save capture/restore.
#[derive(Debug)]
pub(crate) struct ManagedRunOutcome<RunOutput>
{
    pub(crate) run: Result<RunOutput, AppError>,
    pub(crate) ended: Result<SaveSessionEnd, AppError>,
}
