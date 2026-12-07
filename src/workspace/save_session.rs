use crate::prelude::*;
use sha2::{Digest, Sha256};
use super::save_sets::{
    SaveFileManifest, SaveRootManifest, SaveRootSource, capture_save_set,
    manifest_differences, manifest_for_root, manifest_for_roots, materialize_revision,
    read_save_set_index, replace_root_from_manifest, revision_exists, write_save_set_index,
};

/// One live save root captured before a managed session.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSessionRoot
{
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) pre_files: Vec<SaveFileManifest>,
    pub(crate) pre_bytes: u64,
}

/// A managed save session is the journal of a vault deployment. It is written
/// before live saves are touched, so an interrupted session is recoverable.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSession
{
    pub(crate) version: u32,
    pub(crate) session_id: String,
    /// `prepared`, `materialized`, `restored`, `restore-failed`, `finalized`.
    pub(crate) state: String,
    pub(crate) save_set: String,
    pub(crate) revision: String,
    pub(crate) profile: String,
    #[serde(default)]
    pub(crate) game_root: String,
    /// The profile's manifest hash at session start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) profile_revision: Option<String>,
    /// The recorded executable fingerprint/build at session start, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) executable_revision: Option<String>,
    /// The canonical game variant (for example `sa-1.0-us`), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) game_variant: Option<String>,
    /// A hash of the profile file and every member's mod config (options,
    /// patches, review and install roots), not just membership.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) configuration_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    /// `environment`, `native`, or another backend name.
    pub(crate) backend: String,
    pub(crate) roots: Vec<SaveSessionRoot>,
    pub(crate) started_unix: u64,
    pub(crate) updated_unix: u64,
    /// A cloud-synced save path (for example OneDrive) was detected.
    pub(crate) cloud_sync: bool,
    /// Live changes found before materializing and accepted by the caller.
    pub(crate) external_changes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) result_revision: Option<String>,
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionEnd
{
    pub(crate) session_id: String,
    pub(crate) save_set: String,
    pub(crate) captured_revision: String,
    pub(crate) live_restored: bool,
    pub(crate) restored_files: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionRecovery
{
    pub(crate) session_id: String,
    pub(crate) save_set: String,
    pub(crate) recovered_revision: Option<String>,
    pub(crate) live_restored: bool,
    pub(crate) notes: Vec<String>,
}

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

static NEXT_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn sessions_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("sessions");
}

fn session_path(game_root: &Path, session_id: &str) -> PathBuf
{
    return sessions_root(game_root).join(format!("{}.json", safe_name(session_id)));
}

fn session_directory(game_root: &Path, session_id: &str) -> PathBuf
{
    return sessions_root(game_root).join(safe_name(session_id));
}

fn write_session(game_root: &Path, session: &SaveSession) -> Result<(), AppError>
{
    let path = session_path(game_root, &session.session_id);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(session)
        .map_err(|err| AppError::Tool(format!("serialize save session: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

pub(crate) fn read_session(
    game_root: &Path,
    session_id: &str,
) -> Result<SaveSession, AppError>
{
    let path = session_path(game_root, session_id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read save session {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid save session: {err}")));
}

pub(crate) fn list_sessions(game_root: &Path) -> Vec<SaveSession>
{
    let Ok(entries) = fs::read_dir(sessions_root(game_root)) else {
        return Vec::new();
    };
    let mut sessions = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.extension().and_then(OsStr::to_str) != Some("json")
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
            continue;
        };
        if let Ok(session) = serde_json::from_str::<SaveSession>(&text)
        {
            sessions.push(session);
        }
    }
    sessions.sort_by_key(|session| session.started_unix);
    sessions.reverse();
    return sessions;
}

/// The one session that has not been finalized, if any.
pub(crate) fn active_session(game_root: &Path) -> Option<SaveSession>
{
    return list_sessions(game_root)
        .into_iter()
        .find(|session| session.state != "finalized");
}

fn new_session_id() -> String
{
    let sequence = NEXT_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or(0);
    return format!(
        "save-{}-{}-{}-{}",
        unix_now(),
        std::process::id(),
        nanos,
        sequence
    );
}

/// An exclusive advisory lock for managed save sessions. The lock file holds
/// the session id; a stale lock whose session is finalized is cleared.
pub(crate) struct SaveSessionLock
{
    path: PathBuf,
    keep: bool,
}

impl SaveSessionLock
{
    pub(crate) fn acquire(game_root: &Path, session_id: &str) -> Result<Self, AppError>
    {
        let path = state_directory(game_root).join("save.lock");
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent)?;
        }
        for attempt in 0..2
        {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) =>
                {
                    use std::io::Write;
                    file.write_all(session_id.as_bytes())?;
                    file.sync_all()?;
                    return Ok(SaveSessionLock { path, keep: false });
                }
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                    let existing = fs::read_to_string(&path).unwrap_or_default();
                    let existing = existing.trim();
                    let stale = existing.is_empty()
                        || read_session(game_root, existing)
                            .map(|session| session.state == "finalized")
                            .unwrap_or(true);
                    if stale && attempt == 0
                    {
                        fs::remove_file(&path)?;
                        continue;
                    }
                    return Err(AppError::Usage(format!(
                        "another managed save session is active (`{existing}`); finish or recover it first"
                    )));
                }
                Err(err) =>
                {
                    return Err(AppError::Tool(format!(
                        "could not create the save-session lock: {err}"
                    )));
                }
            }
        }
        unreachable!("the lock loop returns or errors on both attempts")
    }

    /// Keep the lock after a failure so recovery is explicit.
    pub(crate) fn keep(mut self)
    {
        self.keep = true;
    }
}

impl Drop for SaveSessionLock
{
    fn drop(&mut self)
    {
        if !self.keep
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn manifests_for_session_roots(session: &SaveSession) -> Vec<SaveRootManifest>
{
    return session
        .roots
        .iter()
        .map(|root| SaveRootManifest {
            label: root.label.clone(),
            files: root.pre_files.clone(),
            total_bytes: root.pre_bytes,
        })
        .collect();
}

fn pre_root_directory(game_root: &Path, session_id: &str, index: usize) -> PathBuf
{
    return session_directory(game_root, session_id)
        .join("pre")
        .join(index.to_string());
}

fn source_roots<'a>(
    roots: &'a [(String, PathBuf)],
) -> Vec<SaveRootSource<'a>>
{
    return roots
        .iter()
        .map(|(label, path)| SaveRootSource {
            label: label.as_str(),
            path: path.as_path(),
        })
        .collect();
}

fn cloud_path(path: &str) -> bool
{
    let lower = path.to_ascii_lowercase();
    return lower.contains("onedrive") || lower.contains("dropbox") || lower.contains("google drive");
}

fn manifests_equal(left: &[SaveRootManifest], right: &[SaveRootManifest]) -> bool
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

/// Hash the profile file and each member's `mod.json`, so a session records the
/// configuration (options, patches, roots, review) it ran with.
fn profile_configuration_hash(game_root: &Path, profile: &str) -> Option<String>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile}.json"));
    let profile_bytes = fs::read(&path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&profile_bytes);
    if let Ok(profile) = read_profile_json(&path)
    {
        for entry in &profile.mods
        {
            hasher.update(entry.id.as_bytes());
            if let Ok(bytes) = fs::read(&entry.config)
            {
                hasher.update(&bytes);
            }
        }
    }
    let digest = hasher.finalize();
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    return Some(format!("sha256:{hex}"));
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionPreflight
{
    pub(crate) revision: String,
    pub(crate) cloud_sync: bool,
    pub(crate) external_changes: Vec<String>,
}

/// Read-only checks before a managed session or a UI confirmation prompt:
/// revision existence, an already-active session, cloud paths and changes made
/// outside the manager. Nothing is written.
pub(crate) fn preflight_save_session(
    game_root: &Path,
    save_set: &str,
    revision: Option<&str>,
    roots: &[SaveRootSource<'_>],
) -> Result<SaveSessionPreflight, AppError>
{
    let index = read_save_set_index(game_root, save_set)?;
    let Some(revision) = super::save_sets::find_revision(&index, revision) else {
        return Err(AppError::Usage(format!(
            "save set `{save_set}` has no revision `{}`",
            revision.unwrap_or("(active)")
        )));
    };
    if !revision_exists(game_root, save_set, &revision.id)
    {
        return Err(AppError::Usage(format!(
            "save revision `{}` is missing its stored files",
            revision.id
        )));
    }
    if let Some(active) = active_session(game_root)
    {
        return Err(AppError::Usage(format!(
            "another managed save session is active (`{}`); finish or recover it first",
            active.session_id
        )));
    }
    // Cloud-sync clients materialize placeholders as reparse points even when
    // the path itself has no cloud-specific name, so inspect the trees too.
    let mut cloud_sync = roots
        .iter()
        .any(|root| cloud_path(&root.path.to_string_lossy()));
    if !cloud_sync
    {
        cloud_sync = roots.iter().any(|root| {
            find_reparse_points(root.path)
                .map(|points| !points.is_empty())
                .unwrap_or(false)
        });
    }
    let actual_manifests = manifest_for_roots(roots)?;
    let external_changes = index
        .last_live
        .as_ref()
        .map(|expected| manifest_differences(expected, &actual_manifests))
        .unwrap_or_default();
    return Ok(SaveSessionPreflight {
        revision: revision.id.clone(),
        cloud_sync,
        external_changes,
    });
}

pub(crate) fn begin_save_session(
    request: BeginSaveSession<'_>,
) -> Result<SaveSession, AppError>
{
    let game_root = request.game_root;
    let preflight = preflight_save_session(
        game_root,
        request.save_set,
        request.revision,
        request.roots,
    )?;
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
    let revision_id = preflight.revision;

    let session_id = new_session_id();
    let lock = SaveSessionLock::acquire(game_root, &session_id)?;
    let directory = session_directory(game_root, &session_id);
    fs::create_dir_all(&directory)?;

    // Snapshot every live root before anything is modified.
    let mut session_roots = Vec::new();
    for (index, root) in request.roots.iter().enumerate()
    {
        let manifest = manifest_for_root(root.path, root.label)?;
        let pre = pre_root_directory(game_root, &session_id, index);
        super::save_sets::copy_manifest_files(root.path, &manifest, &pre)?;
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
        game_root: game_root.display().to_string(),
        profile_revision,
        executable_revision,
        game_variant,
        configuration_revision: profile_configuration_hash(game_root, request.profile),
        adapter: request.adapter.map(str::to_string),
        backend: request.backend.to_string(),
        roots: session_roots,
        started_unix: now,
        updated_unix: now,
        cloud_sync,
        external_changes: external_changes.clone(),
        result_revision: None,
        notes: Vec::new(),
    };
    if !external_changes.is_empty()
    {
        match capture_save_set(
            game_root,
            request.save_set,
            request.roots,
            "live changes found before a managed session",
            "external",
            false,
        )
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
                lock.keep();
                session.state = "restore-failed".to_string();
                session
                    .notes
                    .push(format!("could not preserve external changes: {err}"));
                write_session(game_root, &session)?;
                return Err(AppError::Tool(format!(
                    "external changes could not be preserved; session {session_id} was left for recovery: {err}"
                )));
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
    match materialized
    {
        Ok(files) =>
        {
            session.state = "materialized".to_string();
            session.updated_unix = unix_now();
            session
                .notes
                .push(format!("materialized {} file(s)", files));
            write_session(game_root, &session)?;
            drop(lock);
            return Ok(session);
        }
        Err(err) =>
        {
            lock.keep();
            session
                .notes
                .push(format!("materialize failed: {err}"));
            write_session(game_root, &session)?;
            return Err(AppError::Tool(format!(
                "the save set could not be materialized; session {session_id} was left for recovery: {err}"
            )));
        }
    }
}

/// The two results of a managed run, reported separately so a failed launch is
/// never confused with a failed save capture/restore.
#[derive(Debug)]
pub(crate) struct ManagedRunOutcome<T>
{
    pub(crate) run: Result<T, AppError>,
    pub(crate) ended: Result<SaveSessionEnd, AppError>,
}

/// Begin a session, run the game launcher, and finalize the session even when
/// the launch fails. This is the shared body of the CLI and UI managed paths.
pub(crate) fn run_managed_save_session<T>(
    request: BeginSaveSession<'_>,
    run: impl FnOnce() -> Result<T, AppError>,
) -> Result<ManagedRunOutcome<T>, AppError>
{
    let game_root = request.game_root;
    let session = begin_save_session(request)?;
    let run_result = run();
    let ended = end_save_session(game_root, Some(&session.session_id), false);
    return Ok(ManagedRunOutcome {
        run: run_result,
        ended,
    });
}

pub(crate) fn end_save_session(
    game_root: &Path,
    session_id: Option<&str>,
    keep_live: bool,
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
    if session.state == "finalized"
    {
        return Err(AppError::Usage(format!(
            "save session {session_id} is already finalized"
        )));
    }
    let roots: Vec<(String, PathBuf)> = session
        .roots
        .iter()
        .map(|root| (root.label.clone(), PathBuf::from(&root.path)))
        .collect();
    let sources = source_roots(&roots);
    let manifests = manifest_for_roots(&sources)?;

    let captured = match capture_save_set(
        game_root,
        &session.save_set,
        &sources,
        "managed session end",
        "session",
        true,
    )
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
    session.result_revision = Some(captured.id.clone());
    session.updated_unix = unix_now();

    let mut restored_files = 0usize;
    let live_restored = !keep_live;
    if live_restored
    {
        for (index, root) in session.roots.iter().enumerate()
        {
            let manifest = SaveRootManifest {
                label: root.label.clone(),
                files: root.pre_files.clone(),
                total_bytes: root.pre_bytes,
            };
            match replace_root_from_manifest(
                Path::new(&root.path),
                &pre_root_directory(game_root, &session_id, index),
                &manifest,
            )
            {
                Ok(files) => restored_files += files,
                Err(err) =>
                {
                    session.state = "restore-failed".to_string();
                    session
                        .notes
                        .push(format!("restore failed: {err}"));
                    write_session(game_root, &session)?;
                    return Err(AppError::Tool(format!(
                        "saves were captured as revision {} but the pre-session live set could not be restored; session {session_id} was left for recovery: {err}",
                        captured.id
                    )));
                }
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
        manifests
    });
    write_save_set_index(game_root, &index)?;

    session.state = "finalized".to_string();
    session.updated_unix = unix_now();
    write_session(game_root, &session)?;
    let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
    return Ok(SaveSessionEnd {
        session_id,
        save_set: session.save_set,
        captured_revision: captured.id,
        live_restored,
        restored_files,
    });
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
        if session.state == "finalized"
        {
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
        if !pre_directory.is_dir()
        {
            session.state = "finalized".to_string();
            session
                .notes
                .push("recovery found no pre-session snapshot".to_string());
            write_session(game_root, &session)?;
            report
                .notes
                .push("no pre-session snapshot; nothing to restore".to_string());
            reports.push(report);
            continue;
        }
        let actual = manifest_for_roots(&sources)?;
        if !manifests_equal(&pre_manifests, &actual)
        {
            match capture_save_set(
                game_root,
                &session.save_set,
                &sources,
                "recovered from an interrupted session",
                "recovered",
                false,
            )
            {
                Ok(captured) =>
                {
                    report.recovered_revision = Some(captured.id.clone());
                    session
                        .notes
                        .push(format!("recovery captured revision {}", captured.id));
                }
                Err(err) =>
                {
                    session
                        .notes
                        .push(format!("recovery capture failed: {err}"));
                    write_session(game_root, &session)?;
                    report
                        .notes
                        .push(format!("not restored; capture failed: {err}"));
                    reports.push(report);
                    continue;
                }
            }
        }
        let mut restored = 0usize;
        let mut restore_error = None;
        for (index, root) in session.roots.iter().enumerate()
        {
            let manifest = &pre_manifests[index];
            match replace_root_from_manifest(
                Path::new(&root.path),
                &pre_root_directory(game_root, &session.session_id, index),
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
            session.state = "restore-failed".to_string();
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
        session.state = "finalized".to_string();
        session.updated_unix = unix_now();
        session.notes.push(format!(
            "recovered: restored the pre-session live saves ({} file(s))",
            restored
        ));
        write_session(game_root, &session)?;
        let _ = fs::remove_file(state_directory(game_root).join("save.lock"));
        report.live_restored = true;
        reports.push(report);
    }
    return Ok(reports);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::save_sets::{
        NewSaveSetSource, create_save_set,
    };

    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    fn fixture() -> (PathBuf, PathBuf)
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-session-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let live = root.join("live");
        fs::create_dir_all(&live).expect("create live");
        fs::write(live.join("GTASAsf1.b"), b"pre").expect("write save");
        return (root, live);
    }

    fn make_set(root: &Path, live: &Path)
    {
        let roots = [SaveRootSource {
            label: "saves",
            path: live,
        }];
        create_save_set(root, "main", None, NewSaveSetSource::Live(&roots)).expect("create set");
    }

    #[test]
    fn begin_materializes_then_end_captures_and_restores()
    {
        let (root, live) = fixture();
        make_set(&root, &live);
        // Change the set's active revision by capturing a second state.
        fs::write(live.join("GTASAsf1.b"), b"vault").expect("write vault");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        capture_save_set(&root, "main", &roots, "vault state", "live", true).expect("capture");
        fs::write(live.join("GTASAsf1.b"), b"pre").expect("restore pre");

        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect("begin");
        assert_eq!(session.state, "materialized");
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"vault");

        let ended = end_save_session(&root, Some(&session.session_id), false).expect("end");
        assert!(ended.live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"pre");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn external_changes_are_refused_then_preserved_when_accepted()
    {
        let (root, live) = fixture();
        make_set(&root, &live);
        // Simulate an outside change: the set's last_live still says "pre".
        fs::write(live.join("GTASAsf2.b"), b"outside").expect("write outside");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let error = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect_err("external change");
        assert!(format!("{error}").contains("outside the manager"));

        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: true,
            allow_cloud: true,
        })
        .expect("accepted");
        assert!(!session.external_changes.is_empty());
        let index = read_save_set_index(&root, "main").expect("index");
        assert!(index
            .revisions
            .iter()
            .any(|revision| revision.source == "external"));
        end_save_session(&root, Some(&session.session_id), false).expect("end");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn recovery_captures_progress_and_restores_the_pre_session_set()
    {
        let (root, live) = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect("begin");
        // The game writes a new save, then the manager "crashes".
        fs::write(live.join("GTASAsf3.b"), b"progress").expect("write progress");
        let reports = recover_save_sessions(&root).expect("recover");
        assert_eq!(reports.len(), 1);
        assert!(reports[0].live_restored);
        assert!(!live.join("GTASAsf3.b").exists());
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"pre");
        let index = read_save_set_index(&root, "main").expect("index");
        assert!(index
            .revisions
            .iter()
            .any(|revision| revision.id == reports[0].recovered_revision.clone().unwrap()));
        let recovered = read_session(&root, &session.session_id).expect("session");
        assert_eq!(recovered.state, "finalized");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_second_session_is_refused_while_one_is_active()
    {
        let (root, live) = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let first = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect("first");
        let error = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect_err("second session");
        assert!(format!("{error}").contains("active"));
        end_save_session(&root, Some(&first.session_id), false).expect("end first");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_restore_failure_leaves_the_session_recoverable()
    {
        let (root, live) = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect("begin");
        // Simulate a lost pre-session snapshot file.
        let pre = pre_root_directory(&root, &session.session_id, 0);
        fs::remove_file(pre.join("GTASAsf1.b")).expect("remove pre snapshot");
        let error = end_save_session(&root, Some(&session.session_id), false)
            .expect_err("restore failure");
        assert!(format!("{error}").contains("restored"));
        let stored = read_session(&root, &session.session_id).expect("session");
        assert_eq!(stored.state, "restore-failed");
        assert!(stored.result_revision.is_some());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn sessions_record_the_configuration_hash()
    {
        let (root, live) = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("profiles");
        let profile_path = profiles.join("p.json");
        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .expect("write profile");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let first = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect("first");
        let first_hash = first.configuration_revision.clone().expect("hash");
        end_save_session(&root, Some(&first.session_id), false).expect("end");

        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[],"note":"changed"}"#,
        )
        .expect("change profile");
        let second = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect("second");
        let second_hash = second.configuration_revision.clone().expect("hash");
        assert_ne!(first_hash, second_hash);
        end_save_session(&root, Some(&second.session_id), false).expect("end second");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_failed_launch_still_captures_and_restores()
    {
        let (root, live) = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let outcome = run_managed_save_session(
            BeginSaveSession {
                game_root: &root,
                save_set: "main",
                revision: None,
                profile: "p",
                adapter: None,
                backend: "environment",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            },
            || -> Result<(), AppError> {
                Err(AppError::Tool("the environment is missing".to_string()))
            },
        )
        .expect("session started");
        assert!(outcome.run.is_err());
        let ended = outcome.ended.expect("session finalized");
        assert!(ended.live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"pre");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_cloud_path_requires_explicit_consent()
    {
        let (root, _live) = fixture();
        let cloud = root.join("OneDrive").join("saves");
        fs::create_dir_all(&cloud).expect("create cloud");
        fs::write(cloud.join("GTASAsf1.b"), b"cloud").expect("write");
        let roots = [SaveRootSource {
            label: "saves",
            path: &cloud,
        }];
        create_save_set(&root, "cloud", None, NewSaveSetSource::Live(&roots)).expect("create");
        let error = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "cloud",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: false,
        })
        .expect_err("cloud");
        assert!(format!("{error}").contains("cloud-synced"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
