//! Beginning a managed session: snapshot the live roots, preserve outside changes, journal, then materialize the selected revision.

use super::super::save_sets::{
    CaptureOptions, CaptureRequest, SaveRootSource,
    FolderHolder, HoldingSet, SaveRootManifest, capture_save_set, manifest_for_root, materialize_revision,
};
use super::manifests_for_session_roots;
use super::outside_changes::{OutsideChanges, SaveFiles, keep_outside_changes};
use super::put_back::{LaterSaves, put_saves_back};
use super::{gone_user, log_warn, other_user, recover_abandoned_sessions, Path, SaveSession, AppError, profile_launch_executable, launch_variant, game_executable_path_for_variant, preflight_save_session, SessionPreflight, new_session_id, SaveSessionLock, SaveRootLocks, root_lock_directory, session_directory, fs, pre_root_directory, SaveSessionRoot, profile_manifest_hash, unix_now, SessionGame, SessionRevisions, profile_configuration_hash, write_session, OsStr, SessionState};

pub(crate) struct BeginSaveSession<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) save_set: &'a str,
    pub(crate) revision: Option<&'a str>,
    pub(crate) profile: &'a str,
    pub(crate) adapter: Option<&'a str>,
    pub(crate) backend: &'a str,
    pub(crate) roots: &'a [SaveRootSource<'a>],
    /// Accept live changes made outside the manager (they are preserved as an
    /// `external` revision before the selected revision is materialized).
    pub(crate) accept_external: bool,
    /// Allow a save root that appears to be cloud-synced.
    pub(crate) allow_cloud: bool,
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
    // A launch killed between the game's exit and the end of its session
    // (Steam's Stop, a closed prompt) leaves the session open with nobody to
    // end it. Recover such a session now rather than refuse every later launch,
    // also one of another install that uses the same save folder.
    let folders: Vec<&Path> = request.roots.iter().map(|root| return root.path).collect();
    if let Some(user) = other_user(game_root, "", &folders)
        && user.game_root != game_root
        && let Err(err) = recover_abandoned_sessions(&user.game_root)
    {
        log_warn!("could not recover save session {} of {}: {err}", user.session_id, user.game_root.display());
    }
    recover_abandoned_sessions(game_root)?;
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
    // A launch that continues the set's line (no revision chosen) over saves
    // the folder gained outside a session continues from them: they are this
    // line's progress (a game the store launcher started after the session
    // ended, the game played without the manager), captured as the set's
    // active revision. Only a changed save file is progress: the launcher and
    // the game rewrite profile and settings files on their own, and one such
    // file made a launch adopt the whole folder's older saves as the line.
    // Other outside changes are kept in the set's history and do not stop the
    // launch. Only a launch of a chosen revision is refused over them.
    if !external_changes.is_empty() && !request.accept_external && request.revision.is_some()
    {
        return Err(AppError::Usage(format!(
            "live saves changed outside the manager:\n  {}\n\
             Re-run with --accept-live to preserve them as an external revision and continue.",
            external_changes.join("\n  ")
        )));
    }
    let warnings = preflight.warnings.clone();
    let revision_id = preflight.revision;
    let live_owned = preflight.live_owned;

    let gone_install = gone_user(game_root, &folders);
    let session_id = new_session_id();
    let lock = SaveSessionLock::acquire(game_root, &session_id)?;
    let root_locks = SaveRootLocks::acquire(
        &root_lock_directory(game_root),
        game_root,
        &session_id,
        request.roots,
    )?;
    preflight.holder.remember(game_root, request.roots)?;
    let directory = session_directory(game_root, &session_id);
    fs::create_dir_all(&directory)?;

    // Snapshot every live root before anything is modified.
    let mut session_roots = Vec::new();
    for (index, root) in request.roots.iter().enumerate()
    {
        let manifest = manifest_for_root(game_root, root.path, root.label)?;
        let pre = pre_root_directory(game_root, &session_id, index);
        // Created even for an empty root: recovery reads the snapshot
        // directory's existence as "a pre-session snapshot was taken", and an
        // empty shared folder is a real (empty) snapshot to restore.
        fs::create_dir_all(&pre)?;
        super::super::save_sets::copy_manifest_files(root.path, &manifest, &pre)?;
        // Verify the snapshot before touching live saves; a corrupt or partial
        // backup must never become the restore source.
        let copied = manifest_for_root(game_root, &pre, root.label)?;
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
    let version_info = super::super::game_compat::read_game_version_info(game_root)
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
        revision: revision_id,
        profile: request.profile.to_string(),
        game: SessionGame {
            root: game_root.display().to_string(),
            variant: game_variant,
            pid: None,
            pid_start: None,
            program: None,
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
        owner_pid: Some(std::process::id()),
        owner_pid_start: crate::game_launch::current_program_start_ticks(),
        live_owned,
        given_up: false,
        waiting: false,
        notes: warnings,
    };
    // What the snapshot holds, not what was there at the first look: the game
    // or a cloud client can write until now.
    let before = manifests_for_session_roots(&session);
    if let Some(set) = &preflight.holder.set
        && (set.is_install_gone() || !preflight.holder.changes(&before).is_empty())
        && let Err(err) =
            keep_changes_before_swap(&request, &mut session, &preflight.holder, set, &before, gone_install.as_deref())
    {
        return give_session_up("changes made outside the manager could not be preserved", SessionFailureHandoff {
            game_root,
            session,
            lock,
            root_locks,
            error: err,
        });
    }

    // Journal before modifying live saves.
    write_session(game_root, &session)?;

    let materialized = materialize_revision(
        game_root,
        request.save_set,
        &session.revision,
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

        Err(err) => give_session_up("the save set could not be put into the save folder", SessionFailureHandoff {
                    game_root,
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
pub(super) fn is_direct_game_launcher(launcher: &str, direct: Option<&Path>) -> bool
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

/// A session that could not begin.
pub(super) struct SessionFailureHandoff<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) session: SaveSession,
    pub(super) lock: SaveSessionLock,
    pub(super) root_locks: SaveRootLocks,
    pub(super) error: AppError,
}

/// Keep saves that changed since the folders were recorded, before the swap
/// removes them, with the set that holds the folders. When that is the launched
/// set and a save changed, the session continues from them.
fn keep_changes_before_swap(
    request: &BeginSaveSession<'_>,
    session: &mut SaveSession,
    holder: &FolderHolder,
    set: &HoldingSet,
    before: &[SaveRootManifest],
    gone_install: Option<&Path>,
) -> Result<(), AppError>
{
    if let Some(install) = gone_install.or_else(|| return set.is_install_gone().then_some(&set.game_root))
    {
        let whose = format!("the install at {}, which played here last, is not there now", install.display());
        return keep_with_launched_set(request, session, &whose);
    }
    let is_own = set.is(request.game_root, request.save_set);
    let is_progress = SaveFiles::of(request.game_root, request.adapter).is_progress(&holder.live, before)?;
    let is_continued = is_progress && (!is_own || request.revision.is_none());
    let kept = keep_outside_changes(OutsideChanges {
        game_root: request.game_root,
        set,
        roots: request.roots,
        reason: if is_own
        {
            "live changes found before a managed session"
        }
        else
        {
            "changed in the save folder before another set's session"
        },
        is_progress: is_continued,
    });
    let captured = match kept
    {
        Ok(captured) => captured,
        // The other set cannot take them, but they are not lost for that.
        Err(err) if !is_own =>
        {
            let why = format!("save set `{}` could not keep its changed saves ({err})", set.name);
            return keep_with_launched_set(request, session, &why);
        }
        Err(err) => return Err(err),
    };
    if is_own && is_continued
    {
        session.revision.clone_from(&captured.id);
    }
    session.notes.push(format!(
        "preserved {} external change(s) as revision {} of save set `{}`",
        holder.changes(before).len(),
        captured.id,
        set.name
    ));
    return Ok(());
}

/// Keep the saves of a set that cannot take them as an inactive revision of the
/// set that is launched.
fn keep_with_launched_set(
    request: &BeginSaveSession<'_>,
    session: &mut SaveSession,
    why: &str,
) -> Result<(), AppError>
{
    let captured = capture_save_set(CaptureRequest {
        game_root: request.game_root,
        name: request.save_set,
        roots: request.roots,
        reason: "saves of another set, which could not keep them",
        source: "external",
        make_active: false,
        options: CaptureOptions::default(),
    })?;
    session.notes.push(format!(
        "{why}; the saves that were here are revision {} of `{}`, which does not go on from them",
        captured.id, request.save_set
    ));
    return Ok(());
}

/// End a session that could not begin: the saves from before it go back at
/// once, so that whatever is played next is an ordinary outside change. Only
/// when that fails as well is the session left for recovery.
fn give_session_up(what: &str, handoff: SessionFailureHandoff<'_>) -> Result<SaveSession, AppError>
{
    let SessionFailureHandoff { game_root, mut session, lock, root_locks, error } = handoff;
    session.notes.push(format!("{what}: {error}"));
    session.updated_unix = unix_now();
    match put_saves_back(game_root, &session, LaterSaves::Stay)
    {
        Ok(done) =>
        {
            session.notes.push(done.note());
            session.transition(SessionState::Finalized)?;
            write_session(game_root, &session)?;
            drop(lock);
            drop(root_locks);
            return Err(AppError::Tool(format!("{what}, and the save folder is as it was: {error}")));
        }
        Err(undo) =>
        {
            lock.keep();
            root_locks.keep();
            session.given_up = true;
            session.notes.push(format!("the pre-session saves could not be put back: {undo}"));
            session.transition(SessionState::RestoreFailed)?;
            write_session(game_root, &session)?;
            return Err(AppError::Tool(format!(
                "{what}; session {} was left for recovery: {error}",
                session.session_id
            )));
        }
    }
}

pub(super) fn finish_materialization(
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
pub(super) struct SessionMaterializedHandoff<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) session: SaveSession,
    pub(super) lock: SaveSessionLock,
    pub(super) root_locks: SaveRootLocks,
    pub(super) files: usize,
}
