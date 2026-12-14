use crate::prelude::*;

/// Lock acquisition retries and the hash prefix that names a lock file.
const LOCK_RETRY_ATTEMPTS: usize = 2;
const ROOT_LOCK_ATTEMPTS: usize = 40;
const LOCK_POLL_MS: u64 = 25;
const LOCK_HASH_PREFIX: usize = 16;
use sha2::{Digest, Sha256};
use super::save_sets::{
    CaptureOptions, CaptureRequest, SaveFileManifest, SaveRootManifest, SaveRootSource,
    capture_save_set, capture_save_set_with_options, manifest_differences, manifest_for_root,
    manifest_for_roots, materialize_revision, read_save_set_index, replace_root_from_manifest,
    is_revision_present, write_save_set_index, diff_save_revisions,
};
use super::transaction::{
    Journal, create_lock_file, is_lock_file_stale, lock_text, normalized_resource,
    overlapping_lock, parse_lock, is_process_alive_with_identity, process_start_ticks,
    has_resource_overlap,
};

/// The journal state a lock refers to, for staleness checks.
fn session_state(root: &Path, session_id: &str) -> Option<String>
{
    return read_session(root, session_id)
        .ok()
        .map(|session| session.state);
}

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
    /// The game install and process this session ran.
    #[serde(flatten)]
    pub(crate) game: SessionGame,
    /// The revisions this session was launched from and produced.
    #[serde(flatten)]
    pub(crate) revisions: SessionRevisions,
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
    /// What the captured progress changed relative to the launched revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) result_diff: Option<SaveSessionDiff>,
    /// The revision id recorded before capturing, so a crash between the
    /// revision write and this journal's result update adopts that revision on
    /// recovery instead of creating a duplicate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pending_capture_id: Option<String>,
    pub(crate) notes: Vec<String>,
}

/// The game install and process a save session was bound to. The process is
/// recorded as soon as it is known; recovery refuses to touch saves while it is
/// still running.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SessionGame
{
    #[serde(rename = "game_root")]
    pub(crate) root: String,
    /// The canonical game variant (for example `sa-1.0-us`), when known.
    #[serde(rename = "game_variant", skip_serializing_if = "Option::is_none")]
    pub(crate) variant: Option<String>,
    #[serde(rename = "game_pid", skip_serializing_if = "Option::is_none")]
    pub(crate) pid: Option<u32>,
    /// Creation timestamp of the launched process, so a recycled PID is not
    /// mistaken for the game during finalization or recovery.
    #[serde(rename = "game_pid_start", skip_serializing_if = "Option::is_none")]
    pub(crate) pid_start: Option<u64>,
    /// The launched game's exit code, recorded when the process is waited on.
    #[serde(rename = "game_exit_code", skip_serializing_if = "Option::is_none")]
    pub(crate) exit_code: Option<i64>,
}

/// The provenance fingerprints a save session records: the profile it was
/// launched from, the executable it ran, the configuration it honoured, and the
/// revision it produced.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct SessionRevisions
{
    /// The profile's manifest hash at session start.
    #[serde(default, rename = "profile_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    /// The recorded executable fingerprint/build at session start, when known.
    #[serde(default, rename = "executable_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) executable: Option<String>,
    /// A hash of the profile file and every member's mod config (options,
    /// patches, review and install roots), not just membership.
    #[serde(default, rename = "configuration_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) configuration: Option<String>,
    #[serde(default, rename = "result_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<String>,
}

/// The durable states a save-session journal can hold. `Restored` exists for
/// journals written by older builds; new sessions use `Captured` then
/// `Restoring`. Parsing keeps the vocabulary in one place instead of scattered
/// string comparisons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SessionState
{
    Prepared,
    Materialized,
    Captured,
    Restoring,
    RestoreFailed,
    Restored,
    Finalized,
}

impl SessionState
{
    fn parse(value: &str) -> Option<Self>
    {
        return match value
        {
            "prepared" => Some(Self::Prepared),
            "materialized" => Some(Self::Materialized),
            "captured" => Some(Self::Captured),
            "restoring" => Some(Self::Restoring),
            "restore-failed" => Some(Self::RestoreFailed),
            "restored" => Some(Self::Restored),
            "finalized" => Some(Self::Finalized),
            _ => None,
        };
    }

    fn as_str(self) -> &'static str
    {
        return match self
        {
            Self::Prepared => "prepared",
            Self::Materialized => "materialized",
            Self::Captured => "captured",
            Self::Restoring => "restoring",
            Self::RestoreFailed => "restore-failed",
            Self::Restored => "restored",
            Self::Finalized => "finalized",
        };
    }
}

impl SessionState
{
    /// `finalized` is terminal; every other forward transition is allowed, so
    /// recovery can retry a restore or finish a capture without a second state
    /// table to keep in sync.
    fn can_transition_to(self, next: Self) -> bool
    {
        return self != Self::Finalized || next == Self::Finalized;
    }
}

impl SaveSession
{
    fn is_finalized(&self) -> bool
    {
        return self.session_state() == Some(SessionState::Finalized);
    }

        /// Move to `next`, refusing to leave the terminal state.
    fn transition(&mut self, next: SessionState) -> Result<(), AppError>
    {
        if let Some(current) = self.session_state()
            && !current.can_transition_to(next)
        {
            return Err(AppError::Tool(format!(
                "invalid save-session transition {} -> {}",
                current.as_str(),
                next.as_str()
            )));
        }
        self.state = next.as_str().to_string();
        return Ok(());
    }

    fn session_state(&self) -> Option<SessionState>
    {
        return SessionState::parse(&self.state);
    }
}

/// What the session's capture changed relative to the revision it launched.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct SaveSessionDiff
{
    pub(crate) added: usize,
    pub(crate) removed: usize,
    pub(crate) changed: usize,
    pub(crate) unchanged: usize,
    /// Semantic GTA SA state before/after the session, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from_save: Option<super::save_inspect::SaveMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) to_save: Option<super::save_inspect::SaveMetadata>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionEnd
{
    pub(crate) session_id: String,
    pub(crate) save_set: String,
    pub(crate) captured_revision: String,
    pub(crate) live_restored: bool,
    pub(crate) restored_files: usize,
    /// Manifest diff between the launched revision and the captured progress.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_diff: Option<SaveSessionDiff>,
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

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static NEXT_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn sessions_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("sessions");
}

fn session_directory(game_root: &Path, session_id: &str) -> PathBuf
{
    return sessions_root(game_root).join(safe_name(session_id));
}

fn write_session(game_root: &Path, session: &SaveSession) -> Result<(), AppError>
{
    let session_path_value_2 = session_path(game_root, &session.session_id);
    return Journal::new(session_path_value_2)
        .write("save session", session);
}

pub(crate) fn read_session(
    game_root: &Path,
    session_id: &str,
) -> Result<SaveSession, AppError>
{
    let session_path_value = session_path(game_root, session_id);
    return Journal::new(session_path_value)
        .read("save session")?
        .ok_or_else(|| {
            AppError::Usage(format!("save session {session_id} was not found"))
        });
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
        .find(|session| !session.is_finalized());
}

fn new_session_id() -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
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

/// Clear a stale session lock so the next attempt can take it; error while a
/// live session holds it.
fn clear_stale_session_lock(path: &Path, game_root: &Path, attempt: usize) -> Result<(), AppError>
{
    let existing = fs::read_to_string(path).unwrap_or_default();
    let record = parse_lock(&existing);
    if is_lock_file_stale(path, &record, game_root, session_state) && attempt == 0
    {
        let _ = fs::remove_file(path);
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "another managed save session is active (`{}`); finish or recover it first",
        record.session_id
    )));
}

pub(crate) struct SaveSessionLock
{
    path: PathBuf,
    keep: bool,
}

/// Clear a stale acquisition guard or wait out a live one; error when the
/// attempts run out.
fn acquire_guard_contention(path: &Path, game_root: &Path, attempt: usize) -> Result<(), AppError>
{
    let existing = fs::read_to_string(path).unwrap_or_default();
    let record = parse_lock(&existing);
    if is_lock_file_stale(path, &record, game_root, session_state)
    {
        let _ = fs::remove_file(path);
        return Ok(());
    }
    if attempt < ROOT_LOCK_ATTEMPTS - 1
    {
        std::thread::sleep(Duration::from_millis(LOCK_POLL_MS));
        return Ok(());
    }
    return Err(AppError::Usage(
        "another managed save session is acquiring save roots; retry in a moment"
            .to_string(),
    ));
}

/// Clear a stale per-root lock; `Ok(true)` means the caller should retry.
fn clear_stale_root_lock(
    path: &Path,
    game_root: &Path,
    root_path: &Path,
    attempt: usize,
) -> Result<bool, AppError>
{
    let existing = fs::read_to_string(path).unwrap_or_default();
    let record = parse_lock(&existing);
    let session_root = record.game_root.as_deref().unwrap_or(game_root);
    if is_lock_file_stale(path, &record, session_root, session_state) && attempt == 0
    {
        let _ = fs::remove_file(path);
        return Ok(true);
    }
    return Err(AppError::Usage(format!(
        "save root `{}` is in use by managed session `{}`; finish or recover it first",
        root_path.display(),
        record.session_id
    )));
}

fn session_path(game_root: &Path, session_id: &str) -> PathBuf
{
    return sessions_root(game_root).join(format!("{}.json", safe_name(session_id)));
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
        for attempt in 0..LOCK_RETRY_ATTEMPTS
        {
            let lock_text_value_3 = lock_text(session_id, None, None);
            match create_lock_file(&path, &lock_text_value_3)
            {
                Ok(true) => return Ok(SaveSessionLock { path, keep: false }),
                Ok(false) =>
                {
                    clear_stale_session_lock(&path, game_root, attempt)?;
                    continue;
                }
                Err(err) =>
                {
                    return Err(AppError::Tool(format!(
                        "could not create the save-session lock: {err}"
                    )));
                }
            }
        }
        // rust-panic: allow: the two-attempt lock loop returns from every path above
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

const ROOT_LOCK_DIRECTORY: &str = "save-root-locks";

fn acquire_root_guard(
    lock_dir: &Path,
    game_root: &Path,
    session_id: &str,
) -> Result<RootAcquireGuard, AppError>
{
    let path = lock_dir.join(".acquire.guard");
    for attempt in 0..ROOT_LOCK_ATTEMPTS
    {
        let lock_text_value_2 = lock_text(session_id, Some(game_root), None);
        match create_lock_file(&path, &lock_text_value_2)
        {
            Ok(true) => return Ok(RootAcquireGuard { path }),
            Ok(false) =>
            {
                acquire_guard_contention(&path, game_root, attempt)?;
                continue;
            }
            Err(err) =>
            {
                return Err(AppError::Tool(format!(
                    "could not create the save-root acquisition guard: {err}"
                )));
            }
        }
    }
    // rust-panic: allow: the acquisition guard loop returns from every path above
    unreachable!("the acquisition guard loop returns or errors")
}

/// Try once to take a save-root lock; `false` means the caller may retry.
fn acquire_lock_file(acquire: LockAcquire<'_>, attempt: usize) -> Result<bool, AppError>
{
    let LockAcquire {
        path,
        root_path,
        game_root,
        session_id,
    } = acquire;
        let lock_text_value = lock_text(session_id, Some(game_root), Some(root_path));
    let created = create_lock_file(
        path,
        &lock_text_value,
    );
    return match created
    {
        Ok(true) => Ok(true),
        Ok(false) =>
        {
            let _cleared = clear_stale_root_lock(path, game_root, root_path, attempt)?;
            Ok(false)
        }
        Err(err) =>
        {
            Err(AppError::Tool(format!(
                "could not lock save root `{}`: {err}",
                root_path.display()
            )))
        }
    };
}

/// Short-lived cross-process guard held only while root locks are checked and
/// acquired.
struct RootAcquireGuard
{
    path: PathBuf,
}

impl Drop for RootAcquireGuard
{
    fn drop(&mut self)
    {
        let _ = fs::remove_file(&self.path);
    }
}

/// Remove the per-root locks a finalized session owns.
fn release_root_locks(game_root: &Path, session: &SaveSession)
{
    let lock_dir = root_lock_directory(game_root);
    for root in &session.roots
    {
        let path = root_lock_path(&lock_dir, Path::new(&root.path));
        let existing = fs::read_to_string(&path).unwrap_or_default();
        if parse_lock(&existing).session_id == session.session_id
        {
            let _ = fs::remove_file(&path);
        }
    }
}

#[derive(Debug)]
pub(crate) struct SaveRootLocks
{
    paths: Vec<PathBuf>,
    keep: bool,
}

/// One attempt to create a save-root lock file.
struct LockAcquire<'a>
{
    path: &'a Path,
    root_path: &'a Path,
    game_root: &'a Path,
    session_id: &'a str,
}

/// Per-root locks shared by every game root. Two installs can point at the same
/// save directory, so the per-game-root session lock alone cannot prevent
/// overlapping roots; these locks live beside the manager configuration and are
/// named by the canonical root path.
fn root_lock_directory(game_root: &Path) -> PathBuf
{
    // Tests keep the locks inside the fixture so nothing is written outside
    // it; the cross-root behavior is covered directly with an explicit
    // directory.
    #[cfg(test)]
    return state_directory(game_root).join(ROOT_LOCK_DIRECTORY);
    #[cfg(not(test))]
    return crate::settings::manager_config_directory()
        .map(|dir| dir.join(ROOT_LOCK_DIRECTORY))
        .unwrap_or_else(|| state_directory(game_root).join(ROOT_LOCK_DIRECTORY));
}

impl SaveRootLocks
{
    pub(crate) fn acquire(
        lock_dir: &Path,
        game_root: &Path,
        session_id: &str,
        roots: &[SaveRootSource<'_>],
    ) -> Result<Self, AppError>
    {
        fs::create_dir_all(lock_dir)?;
        // Serialize the overlap check and the lock creation: two processes must
        // not both observe a root free and then each acquire a nested one.
        let _guard = acquire_root_guard(lock_dir, game_root, session_id)?;
        let mut locks = SaveRootLocks {
            paths: Vec::new(),
            keep: false,
        };
        let mut accepted: Vec<String> = Vec::new();
        for root in roots
        {
            let current = normalized_resource(root.path);
            if let Some(conflict) = accepted
                .iter()
                .find(|other| has_resource_overlap(&current, other))
            {
                return Err(AppError::Usage(format!(
                    "save roots `{}` and `{}` overlap; one session cannot manage nested \
                     save directories",
                    root.path.display(),
                    conflict
                )));
            }
            if let Some((other, session)) = overlapping_lock(lock_dir, root.path, &session_state)
            {
                return Err(AppError::Usage(format!(
                    "save root `{}` overlaps `{}` held by managed session `{session}`; finish \
                     or recover that session first",
                    root.path.display(),
                    other.display()
                )));
            }
            accepted.push(current);
            let path = root_lock_path(lock_dir, root.path);
            if locks.paths.contains(&path)
            {
                continue;
            }
            let mut acquired = false;
            for attempt in 0..LOCK_RETRY_ATTEMPTS
            {
                if acquire_lock_file(
                    LockAcquire {
                        path: &path,
                        root_path: root.path,
                        game_root,
                        session_id,
                    },
                    attempt,
                )?
                {
                    acquired = true;
                    break;
                }
            }
            if !acquired
            {
                return Err(AppError::Tool(format!(
                    "could not lock save root `{}`",
                    root.path.display()
                )));
            }
            locks.paths.push(path);
        }
        return Ok(locks);
    }

    /// Keep the locks for the session's lifetime; `end_save_session` or
    /// recovery removes them when the session is finalized.
    pub(crate) fn keep(mut self)
    {
        self.keep = true;
    }
}

impl Drop for SaveRootLocks
{
    fn drop(&mut self)
    {
        if !self.keep
        {
            for path in &self.paths
            {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn root_lock_path(lock_dir: &Path, root: &Path) -> PathBuf
{
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let key = canonical
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let hash = super::content_identity::sha256_bytes(key.as_bytes());
    let hash = hash.strip_prefix("sha256:").unwrap_or(&hash);
    return lock_dir.join(format!("{}.lock", &hash[..LOCK_HASH_PREFIX]));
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

fn is_manifests_equal(left: &[SaveRootManifest], right: &[SaveRootManifest]) -> bool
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

pub(crate) fn preflight_save_session(
    request: SessionPreflight<'_>,
) -> Result<SaveSessionPreflight, AppError>
{
    let SessionPreflight {
        game_root,
        save_set,
        revision,
        roots,
        profile,
    } = request;
    let index = read_save_set_index(game_root, save_set)?;
    let Some(revision) = super::save_sets::find_revision(&index, revision) else {
        return Err(AppError::Usage(format!(
            "save set `{save_set}` has no revision `{}`",
            revision.unwrap_or("(active)")
        )));
    };
    if !is_revision_present(game_root, save_set, &revision.id)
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
        .any(|root| is_cloud_path(&root.path.to_string_lossy()));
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
    let mut warnings = game_version_warnings(game_root, save_set);
    let mod_configuration_warnings_value = mod_configuration_warnings(game_root, save_set, profile);
    warnings.extend(mod_configuration_warnings_value);
    return Ok(SaveSessionPreflight {
        revision: revision.id.clone(),
        cloud_sync,
        external_changes,
        warnings,
    });
}

fn is_cloud_path(path: &str) -> bool
{
    let lower = path.to_ascii_lowercase();
    return lower.contains("onedrive") || lower.contains("dropbox") || lower.contains("google drive");
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionPreflight
{
    pub(crate) revision: String,
    pub(crate) cloud_sync: bool,
    pub(crate) external_changes: Vec<String>,
    /// Non-blocking compatibility warnings: the set was last used with a
    /// different game variant or executable revision.
    pub(crate) warnings: Vec<String>,
}

/// Read-only checks before a managed session or a UI confirmation prompt:
/// revision existence, an already-active session, cloud paths and changes made
/// outside the manager. Nothing is written.
/// The save set and live roots a preflight examines.
pub(crate) struct SessionPreflight<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) save_set: &'a str,
    pub(crate) revision: Option<&'a str>,
    pub(crate) roots: &'a [SaveRootSource<'a>],
    pub(crate) profile: Option<&'a str>,
}

/// Warn when the same profile changed its mod configuration since the set was
/// last used there. Sharing a set across profiles is expected, so only the same
/// profile's configuration is compared.
fn mod_configuration_warnings(
    game_root: &Path,
    save_set: &str,
    profile: Option<&str>,
) -> Vec<String>
{
    let Some(profile) = profile else {
        return Vec::new();
    };
    let Some(previous) = list_sessions(game_root)
        .into_iter()
        .filter(|session| session.save_set == save_set && session.profile == profile)
        .max_by_key(|session| session.updated_unix)
    else
    {
        return Vec::new();
    };
    let Some(previous_configuration) = previous.revisions.configuration.as_deref() else {
        return Vec::new();
    };
    let Some(current_configuration) = profile_configuration_hash(game_root, profile) else {
        return Vec::new();
    };
    if previous_configuration == current_configuration
    {
        return Vec::new();
    }
    return vec![format!(
        "save set `{save_set}` was last used with a different mod configuration for profile \
         `{profile}`; mod-dependent saves may not load as expected"
    )];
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

/// The manifest diff between the revision a session launched and the revision
/// it captured. Absent when either revision is no longer available.
fn captured_diff(
    game_root: &Path,
    session: &SaveSession,
    captured_revision: &str,
) -> Option<SaveSessionDiff>
{
    return diff_save_revisions(
        game_root,
        &session.save_set,
        &session.revision,
        captured_revision,
    )
    .ok()
    .map(|diff| SaveSessionDiff {
        added: diff.files.added,
        removed: diff.files.removed,
        changed: diff.files.changed,
        unchanged: diff.files.unchanged,
        from_save: diff.from_save,
        to_save: diff.to_save,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the save session under judgment is what these name.
    const SAMPLE_ROOT_COUNT: usize = 2;
    const OLD_MONEY: i32 = 100;
    const OLD_MISSIONS: u32 = 5;
    const NEW_MONEY: i32 = 200;
    const NEW_MISSIONS: u32 = 6;
    const SAMPLE_MTIME_AGE_SECS: u64 = 700;
    use super::super::save_sets::{
        NewSaveSetSource, create_save_set,
    };

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    /// Fixture paths handed back by `fixture`.
    struct SessionFixture
    {
        root: PathBuf,
        live: PathBuf,
    }

    fn fixture() -> SessionFixture
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-session-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("create live");
        fs::write(live.join("GTASAsf1.b"), b"pre").fixture("write save");
        return SessionFixture { root, live };
    }

    fn make_set(root: &Path, live: &Path)
    {
        let roots = [SaveRootSource {
            label: "saves",
            path: live,
        }];
        create_save_set(root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create set");
    }

    #[test]
    fn begin_materializes_then_end_captures_and_restores()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        // Change the set's active revision by capturing a second state.
        fs::write(live.join("GTASAsf1.b"), b"vault").fixture("write vault");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "vault state",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        }).fixture("capture");
        fs::write(live.join("GTASAsf1.b"), b"pre").fixture("restore pre");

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
        .fixture("begin");
        assert_eq!(session.state, "materialized");
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"vault");
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("game progress");
        record_session_game_exit(&root, &session.session_id, Some(0));

        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        assert!(ended.live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let diff = ended.save_diff.fixture("session diff");
        assert_eq!(diff.changed, 1, "the written save changed");
        assert_eq!(diff.added, 0);
        assert_eq!(diff.removed, 0);
        let stored = read_session(&root, &session.session_id).fixture("read finalized");
        assert!(
            stored.result_diff.is_some(),
            "the progress summary is part of the session history"
        );
        assert_eq!(
            stored.game.exit_code,
            Some(0),
            "the game exit code is gameplay evidence"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_set_created_empty_does_not_flag_the_shared_saves_as_outside_changes()
    {
        // An empty set recorded the live folder as empty although it held
        // the shared saves, so its first launch reported every shared save as
        // "changed outside the manager": the CLI refused (and could not
        // re-create the now existing set), and accepting stored the shared
        // saves in the new, supposedly empty set.
        let SessionFixture { root, live } = fixture();
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "fresh", None, NewSaveSetSource::Empty(&roots))
            .fixture("create an empty set over a folder holding shared saves");

        let preflight = preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "fresh",
        revision: None,
        roots: &roots,
        profile: Some("p"),
    })
            .fixture("preflight");
        assert!(
            preflight.external_changes.is_empty(),
            "the shared saves are not this set's outside changes: {:?}",
            preflight.external_changes
        );
        begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "fresh",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("the first launch of an empty set proceeds");
        assert!(!live.join("GTASAsf1.b").exists(), "the empty set is what is live now");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn external_changes_are_refused_then_preserved_when_accepted()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        // Simulate an outside change: the set's last_live still says "pre".
        fs::write(live.join("GTASAsf2.b"), b"outside").fixture("write outside");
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
        .fixture("accepted");
        assert!(!session.external_changes.is_empty());
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(index
            .revisions
            .iter()
            .any(|revision| revision.source == "external"));
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recovery_captures_progress_and_restores_the_pre_session_set()
    {
        let SessionFixture { root, live } = fixture();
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
        .fixture("begin");
        // The game writes a new save, then the manager "crashes".
        fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1);
        assert!(reports[0].live_restored);
        assert!(!live.join("GTASAsf3.b").exists());
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(index
            .revisions
            .iter()
            .any(|revision| revision.id == reports[0].recovered_revision.clone().fixture("the test fixture is present")));
        let recovered = read_session(&root, &session.session_id).fixture("session");
        assert_eq!(recovered.state, "finalized");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recovery_captures_progress_when_the_shared_folder_started_empty()
    {
        // A fresh install (or a player who only plays managed) has an empty
        // shared save folder. Its pre-session snapshot holds no files, so no
        // snapshot directory was created and recovery took "no snapshot" to
        // mean "nothing to do": the session's progress never reached the
        // set, and the set's saves stayed live in the shared folder.
        let SessionFixture { root, live } = fixture();
        fs::remove_file(live.join("GTASAsf1.b")).fixture("empty the shared folder");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Empty(&roots))
            .fixture("create an empty set");
        begin_save_session(BeginSaveSession {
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
        .fixture("begin");
        fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");

        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1);
        assert!(
            reports[0].recovered_revision.is_some(),
            "the session's progress is captured: {:?}",
            reports[0].notes
        );
        assert!(reports[0].live_restored, "the shared folder is restored");
        let remaining: Vec<_> = fs::read_dir(&live).fixture("read live").flatten().collect();
        assert!(remaining.is_empty(), "the shared folder is empty again: {remaining:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recovery_of_an_older_empty_session_without_a_snapshot_directory_still_captures()
    {
        // A session an earlier version began over an empty folder has no
        // snapshot directory at all; its recorded manifests say it was empty.
        let SessionFixture { root, live } = fixture();
        fs::remove_file(live.join("GTASAsf1.b")).fixture("empty the shared folder");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Empty(&roots))
            .fixture("create an empty set");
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
        .fixture("begin");
        fs::remove_dir_all(session_directory(&root, &session.session_id).join("pre"))
            .fixture("drop the snapshot directory an older version never wrote");
        fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");

        let reports = recover_save_sessions(&root).fixture("recover");
        assert!(reports[0].recovered_revision.is_some(), "{:?}", reports[0].notes);
        assert!(reports[0].live_restored);
        assert!(!live.join("GTASAsf3.b").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn session_record(
        game_root: &Path,
        session_id: &str,
        live: &Path,
        state: &str,
    ) -> SaveSession
    {
        return SaveSession {
            version: 1,
            session_id: session_id.to_string(),
            state: state.to_string(),
            save_set: "main".to_string(),
            revision: "r".to_string(),
            profile: "p".to_string(),
            game: SessionGame {
                root: game_root.display().to_string(),
                ..Default::default()
            },
            revisions: SessionRevisions::default(),
            adapter: None,
            backend: "test".to_string(),
            roots: vec![SaveSessionRoot {
                label: "saves".to_string(),
                path: live.display().to_string(),
                pre_files: Vec::new(),
                pre_bytes: 0,
            }],
            started_unix: unix_now(),
            updated_unix: unix_now(),
            cloud_sync: false,
            external_changes: Vec::new(),
            result_diff: None,
            pending_capture_id: None,
            notes: Vec::new(),
        };
    }

    #[test]
    fn warns_when_the_same_profile_changed_its_mod_configuration()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        let write_profile = |body: &str| {
            fs::write(profiles.join("p.json"), body).fixture("profile");
        };
        write_profile(r#"{"version":1,"name":"p","mods":[]}"#);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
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
        .fixture("begin");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

        let unchanged = preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: Some("p"),
    })
            .fixture("preflight");
        assert!(
            unchanged
                .warnings
                .iter()
                .all(|warning| !warning.contains("mod configuration"))
        );

        write_profile(r#"{"version":1,"name":"p","mods":[],"launch_args":["-x"]}"#);
        let changed = preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: Some("p"),
    })
            .fixture("preflight");
        assert!(
            changed
                .warnings
                .iter()
                .any(|warning| warning.contains("mod configuration")),
            "a changed profile configuration is reported"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_session_coordinates_multiple_save_roots()
    {
        let SessionFixture { root, live } = fixture();
        let episodes = root.join("episodes");
        fs::create_dir_all(&episodes).fixture("episodes");
        fs::write(episodes.join("SLOT1.b"), b"episode-pre").fixture("episode save");
        let roots = [
            SaveRootSource {
                label: "saves",
                path: &live,
            },
            SaveRootSource {
                label: "episodes",
                path: &episodes,
            },
        ];
        create_save_set(&root, "both", None, NewSaveSetSource::Live(&roots))
            .fixture("create");
        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "both",
            revision: None,
            profile: "p",
            adapter: Some("gta-iv"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        // The game progresses in both roots.
        fs::write(live.join("GTASAsf1.b"), b"main-progress").fixture("main");
        fs::write(episodes.join("SLOT1.b"), b"episode-progress").fixture("episode");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        assert!(ended.live_restored);
        // Both roots are restored to the pre-session state.
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        assert_eq!(
            fs::read(episodes.join("SLOT1.b")).fixture("read"),
            b"episode-pre"
        );
        // Both roots' progress is in the captured revision.
        let index = read_save_set_index(&root, "both").fixture("index");
        let active = index.active.fixture("active");
        let revision = index
            .revisions
            .iter()
            .find(|revision| revision.id == active)
            .fixture("revision");
        assert_eq!(revision.roots.len(), SAMPLE_ROOT_COUNT);
        let contents = revision
            .roots
            .iter()
            .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
            .collect::<Vec<_>>();
        assert!(contents.contains(&"GTASAsf1.b"));
        assert!(contents.contains(&"SLOT1.b"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_game_crash_still_captures_and_restores()
    {
        let SessionFixture { root, live } = fixture();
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
                adapter: Some("gta-sa"),
                backend: "native",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            },
            |_session_id| -> Result<(), AppError> {
                fs::write(live.join("GTASAsf1.b"), b"crash-progress").fixture("write");
                Err(AppError::Tool("the game crashed".to_string()))
            },
        )
        .fixture("the session still finalizes");
        assert!(outcome.run.is_err());
        let ended = outcome.ended.fixture("ended");
        assert!(ended.live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().any(|revision| {
                revision.source == "session"
                    && revision
                        .roots
                        .iter()
                        .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b"))
            }),
            "progress written before the crash is captured"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_finalized_session_cannot_transition_again()
    {
        let SessionFixture { root, live } = fixture();
        let mut record = session_record(&root, "s", &live, "finalized");
        assert!(record
            .transition(SessionState::Captured)
            .is_err());
        assert!(record.transition(SessionState::Finalized).is_ok());
        assert_eq!(record.state, "finalized");
        fs::remove_dir_all(&root).ok();
    }


    #[test]
    fn recovery_handles_every_durable_session_state()
    {
        for (state, expect_capture) in recovery_handles_every_durable_session_state_cases()
        {
            let SessionFixture { root, live } = fixture();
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
                adapter: Some("gta-sa"),
                backend: "environment",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            })
            .fixture("begin");
            fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
            let mut record = read_session(&root, &session.session_id).fixture("read");
            record.state = state.to_string();
            if matches!(state, "captured" | "restoring" | "restore-failed")
            {
                // These states follow a completed capture; record one so the
                // journal matches what the interruption would have left.
                let captured = capture_save_set_with_options(CaptureRequest {
                    game_root: &root,
                    name: "main",
                    roots: &roots,
                    reason: "managed session end",
                    source: "session",
                    make_active: true,
                    options: CaptureOptions {
                        parent_override: Some(&session.revision),
                        revision_id: None,
                    },
                })
                .fixture("capture");
                record.revisions.result = Some(captured.id);
            }
            write_session(&root, &record).fixture("write state");
            let reports = recover_save_sessions(&root).fixture("recover");
            assert_eq!(reports.len(), 1, "{state}");
            assert!(reports[0].live_restored, "{state}");
            assert_eq!(
                fs::read(live.join("GTASAsf1.b")).fixture("read"),
                b"pre",
                "{state}"
            );
            let index = read_save_set_index(&root, "main").fixture("index");
            let recovered = index
                .revisions
                .iter()
                .filter(|revision| revision.source == "recovered")
                .count();
            assert_eq!(recovered, usize::from(expect_capture), "{state}");
            assert!(active_session(&root).is_none(), "{state} is finalized");
            fs::remove_dir_all(&root).fixture("remove fixture");
        }
    }


    /// Cases for `recovery_handles_every_durable_session_state`, declared apart from the logic that reads them.
    fn recovery_handles_every_durable_session_state_cases() -> Vec<(&'static str, bool)>
    {
        return vec![ ("prepared", false), ("materialized", true), ("captured", false), ("restoring", false), ("restore-failed", false),];
    }

    #[test]
    fn session_diff_reports_semantic_progress()
    {
        let SessionFixture { root, live } = fixture();
            let sample_save_bytes_value_6 =
            super::super::save_inspect::sample_save_bytes(OLD_MONEY, OLD_MISSIONS);
        fs::write(
            live.join("GTASAsf1.b"),sample_save_bytes_value_6,
        )
        .fixture("first save");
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
            let sample_save_bytes_value_5 =
            super::super::save_inspect::sample_save_bytes(NEW_MONEY, NEW_MISSIONS);
        fs::write(
            live.join("GTASAsf1.b"),sample_save_bytes_value_5,
        )
        .fixture("progress save");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        let diff = ended.save_diff.fixture("session diff");
        assert_eq!(
            diff.from_save.as_ref().and_then(|save| save.money),
            Some(i64::from(OLD_MONEY))
        );
        assert_eq!(
            diff.to_save.as_ref().and_then(|save| save.money),
            Some(i64::from(NEW_MONEY))
        );
        assert_eq!(
            diff.to_save.as_ref().and_then(|save| save.missions),
            Some(NEW_MISSIONS)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn ending_refuses_while_the_game_process_is_alive()
    {
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        record_session_game_pid(&root, &session.session_id, std::process::id())
            .fixture("record live pid");
        let error = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore)
            .expect_err("ending must not touch saves while the game runs");
        assert!(
            format!("{error}").contains("still running"),
            "{error}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_fresh_empty_lock_is_not_treated_as_stale()
    {
        let SessionFixture { root, live: _live } = fixture();
        let state = state_directory(&root);
        fs::create_dir_all(&state).fixture("state dir");
        let path = state.join("save.lock");
        fs::write(&path, "").fixture("empty lock");
        let error = match SaveSessionLock::acquire(&root, "new")
        {
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            Ok(_) => panic!("a fresh empty record has no owner and must fail closed"),
            Err(error) => error,
        };
        assert!(format!("{error}").contains("active"), "{error}");

        fs::File::options()
            .write(true)
            .open(&path)
            .fixture("open lock")
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_MTIME_AGE_SECS))
            .fixture("age lock");
        let lock = SaveSessionLock::acquire(&root, "new")
            .fixture("an old empty lock is stale");
        drop(lock);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recovery_adopts_a_capture_recorded_before_the_crash()
    {
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
        let capture_id = format!("session-{}-test", safe_name(&session.session_id));
        let captured = capture_save_set_with_options(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "managed session end",
            source: "session",
            make_active: true,
            options: CaptureOptions {
                parent_override: Some(&session.revision),
                revision_id: Some(&capture_id),
            },
        })
        .fixture("capture");
        assert_eq!(captured.id, capture_id);
        let before = read_save_set_index(&root, "main")
            .fixture("index")
            .revisions
            .len();

        // Crash after the capture was written but before the session journal
        // recorded the result.
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.state = "materialized".to_string();
        record.pending_capture_id = Some(capture_id.clone());
        write_session(&root, &record).fixture("write interrupted state");

        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(
            reports[0].recovered_revision.as_deref(),
            Some(capture_id.as_str())
        );
        assert_eq!(
            fs::read(live.join("GTASAsf1.b")).fixture("read"),
            b"pre",
            "the pre-session live set is restored"
        );
        let index = read_save_set_index(&root, "main").fixture("index");
        assert_eq!(
            index.revisions.len(),
            before,
            "the interrupted capture is adopted, not duplicated"
        );
        assert_eq!(
            index
                .revisions
                .iter()
                .filter(|revision| revision.id == capture_id)
                .count(),
            1
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recovery_from_a_prepared_session_restores_without_capturing()
    {
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        // A materialize that failed after touching live files; no game ran.
        fs::write(live.join("GTASAsf1.b"), b"partial-materialize").fixture("partial");
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.state = "prepared".to_string();
        write_session(&root, &record).fixture("write prepared");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert!(reports[0].live_restored);
        assert!(reports[0].recovered_revision.is_none());
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().all(|revision| revision.source != "recovered"),
            "a failed materialize is not captured as game progress"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn ending_a_session_that_never_ran_the_game_does_not_capture_its_live_saves()
    {
        // Recovery captures only a `materialized` session: in `prepared` the
        // set's saves never reached the live folder (or reached it partly),
        // and mid-restore the live folder is a mixture. `end` accepted every
        // unfinalized state and made those live files the set's new active
        // revision, overwriting the profile's progression with shared saves.
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        let active_before = read_save_set_index(&root, "main").fixture("index").active;
        fs::write(live.join("GTASAsf1.b"), b"shared player's save").fixture("partial");
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.state = "prepared".to_string();
        write_session(&root, &record).fixture("write prepared");

        let refused = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore);
        assert!(
            refused.as_ref().is_err_and(|err| err.to_string().contains("recover")),
            "end refuses and names recover: {:?}",
            refused.map(|end| end.captured_revision)
        );
        assert_eq!(
            read_save_set_index(&root, "main").fixture("index").active,
            active_before,
            "the set's active revision is untouched"
        );
        let reports = recover_save_sessions(&root).fixture("recover finishes it");
        assert!(reports[0].recovered_revision.is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_session_captures_from_the_revision_it_launched()
    {
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
        // Another capture moves the set's active revision while the game runs.
        let elsewhere =
            capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "elsewhere",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        }).fixture("rev2");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        let index = read_save_set_index(&root, "main").fixture("index");
        let captured = index
            .revisions
            .iter()
            .find(|revision| revision.id == ended.captured_revision)
            .fixture("captured revision");
        assert_eq!(
            captured.parent.as_deref(),
            Some(session.revision.as_str()),
            "the parent is the launched revision, not whatever became active meanwhile"
        );
        assert_ne!(captured.parent.as_deref(), Some(elsewhere.id.as_str()));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recovery_finishes_a_restore_without_recapturing_the_mixture()
    {
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
        let captured = capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "managed session end",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
        .fixture("capture");
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.revisions.result = Some(captured.id.clone());
        record.state = "captured".to_string();
        write_session(&root, &record).fixture("stage captured");
        // A crash during restore left a mixture of captured and pre-session files.
        fs::write(live.join("GTASAsf1.b"), b"partial").fixture("partial restore");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(
            reports[0].recovered_revision.as_deref(),
            Some(captured.id.as_str())
        );
        assert!(reports[0].live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().all(|revision| revision.source != "recovered"),
            "the partial restore is not captured as game progress"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn nested_save_roots_are_refused_within_one_session()
    {
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-overlap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let parent = base.join("saves");
        let child = parent.join("episodes");
        fs::create_dir_all(&child).fixture("roots");
        let lock_dir = base.join("locks");
        let roots = [
            SaveRootSource {
                label: "saves",
                path: &parent,
            },
            SaveRootSource {
                label: "episodes",
                path: &child,
            },
        ];
        let error = SaveRootLocks::acquire(&lock_dir, &base.join("game"), "s1", &roots)
            .expect_err("nested roots must be refused");
        assert!(format!("{error}").contains("overlap"));
        fs::remove_dir_all(&base).fixture("remove fixture");
    }

    #[test]
    fn recovery_refuses_while_the_game_process_is_alive()
    {
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        record_session_game_pid(&root, &session.session_id, std::process::id())
            .fixture("record the game process");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1);
        assert!(
            reports[0]
                .notes
                .iter()
                .any(|note| note.contains("still running")),
            "{:?}",
            reports[0].notes
        );
        assert!(!reports[0].live_restored);
        // The session is untouched and remains recoverable after the game exits.
        assert!(active_session(&root).is_some());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn ending_a_session_releases_its_root_locks()
    {
        let SessionFixture { root, live } = fixture();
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        let lock_path = root_lock_path(&root_lock_directory(&root), &live);
        assert!(lock_path.is_file(), "begin holds the root lock");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        assert!(!lock_path.is_file(), "end releases the root lock");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn root_locks_block_overlapping_roots_across_game_roots()
    {
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-root-locks-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let live = base.join("live");
        fs::create_dir_all(&live).fixture("live");
        fs::write(live.join("GTASAsf1.b"), b"pre").fixture("save");
        let root_a = base.join("a");
        let root_b = base.join("b");
        fs::create_dir_all(&root_a).fixture("a");
        fs::create_dir_all(&root_b).fixture("b");
        let lock_dir = base.join("locks");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        // A live session in game root A owns the root.
        let prepared = session_record(&root_a, "s1", &live, "prepared");
        write_session(&root_a, &prepared).fixture("journal");
        let locks_a = SaveRootLocks::acquire(&lock_dir, &root_a, "s1", &roots)
            .fixture("lock a");
        locks_a.keep();
        let error = SaveRootLocks::acquire(&lock_dir, &root_b, "s2", &roots)
            .expect_err("overlap must be refused");
        let message = format!("{error}");
        assert!(
            message.contains("in use") || message.contains("overlaps"),
            "{message}"
        );
        assert!(message.contains("s1"));

        // Finalizing A's session makes the lock stale; B may then proceed.
        let finalized = session_record(&root_a, "s1", &live, "finalized");
        write_session(&root_a, &finalized).fixture("finalize");
        let locks_b = SaveRootLocks::acquire(&lock_dir, &root_b, "s2", &roots)
            .fixture("stale lock cleared");
        locks_b.keep();
        fs::remove_dir_all(&base).fixture("remove fixture");
    }

    #[test]
    fn a_second_session_is_refused_while_one_is_active()
    {
        let SessionFixture { root, live } = fixture();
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
        .fixture("first");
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
        end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("end first");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_restore_failure_leaves_the_session_recoverable()
    {
        let SessionFixture { root, live } = fixture();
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
        .fixture("begin");
        // Simulate a lost pre-session snapshot file.
        let pre = pre_root_directory(&root, &session.session_id, 0);
        fs::remove_file(pre.join("GTASAsf1.b")).fixture("remove pre snapshot");
        let error = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore)
            .expect_err("restore failure");
        assert!(format!("{error}").contains("restored"));
        let stored = read_session(&root, &session.session_id).fixture("session");
        assert_eq!(stored.state, "restore-failed");
        assert!(stored.revisions.result.is_some());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn sessions_record_the_configuration_hash()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        let profile_path = profiles.join("p.json");
        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .fixture("write profile");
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
        .fixture("first");
        let first_hash = first.revisions.configuration.clone().fixture("hash");
        end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("end");

        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[],"note":"changed"}"#,
        )
        .fixture("change profile");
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
        .fixture("second");
        let second_hash = second.revisions.configuration.clone().fixture("hash");
        assert_ne!(first_hash, second_hash);
        end_save_session(&root, Some(&second.session_id), LiveSaves::Restore).fixture("end second");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_failed_launch_still_captures_and_restores()
    {
        let SessionFixture { root, live } = fixture();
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
            |_session_id| -> Result<(), AppError> {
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
        let SessionFixture { root, live: _live } = fixture();
        let cloud = root.join("OneDrive").join("saves");
        fs::create_dir_all(&cloud).fixture("create cloud");
        fs::write(cloud.join("GTASAsf1.b"), b"cloud").fixture("write");
        let roots = [SaveRootSource {
            label: "saves",
            path: &cloud,
        }];
        create_save_set(&root, "cloud", None, NewSaveSetSource::Live(&roots)).fixture("create");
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
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn in_game_deletions_are_mirrored_in_the_active_set_and_kept_in_history()
    {
        let SessionFixture { root, live } = fixture();
        fs::write(live.join("GTASAsf2.b"), b"keep").fixture("write");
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        // The game deletes one save and writes a new one during the session.
        fs::remove_file(live.join("GTASAsf1.b")).fixture("delete");
        fs::write(live.join("GTASAsf3.b"), b"new").fixture("new");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        assert!(ended.live_restored);

        let index = read_save_set_index(&root, "main").fixture("index");
        let active = index.active.clone().fixture("active");
        let revision = index
            .revisions
            .iter()
            .find(|revision| revision.id == active)
            .fixture("active revision");
        let paths = revision
            .roots
            .iter()
            .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
            .collect::<Vec<_>>();
        assert!(paths.contains(&"GTASAsf2.b"));
        assert!(paths.contains(&"GTASAsf3.b"));
        assert!(!paths.contains(&"GTASAsf1.b"), "the active set mirrors the deletion");
        assert!(
            index.revisions.iter().any(|revision| {
                revision.id != active
                    && revision
                        .roots
                        .iter()
                        .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b"))
            }),
            "history keeps the deleted save"
        );
        // The pre-session live set is restored, so the in-game deletion does
        // not leak back into the live directory.
        assert!(live.join("GTASAsf1.b").is_file());
        assert!(!live.join("GTASAsf3.b").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_configured_launcher_is_refused_for_a_managed_session()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[],"launch_executable":"PlayGTAIV.exe"}"#,
        )
        .fixture("profile");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let error = begin_save_session(BeginSaveSession {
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
        .expect_err("launcher must be refused");
        assert!(format!("{error}").contains("launcher"));
        // No session journal or lock was left behind.
        assert!(active_session(&root).is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn warns_when_a_set_was_last_used_with_another_game_version()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let version_dir = state_directory(&root).join("game");
        fs::create_dir_all(&version_dir).fixture("version dir");
        let write_version = |variant: &str, executable: &str| {
            fs::write(
                version_dir.join("version.json"),
                format!(
                    r#"{{"version":1,"adapter":"gta-sa","variant":"{variant}","display":"{variant}","exe_fingerprint":"{executable}","detected_unix":1,"generation":1,"evidence":[]}}"#
                ),
            )
            .fixture("write version");
        };
        write_version("gta-sa-us-1.0", "aaa");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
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
        .fixture("begin");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

        let same =
            preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: None,
    }).fixture("preflight");
        assert!(same.warnings.is_empty());

        write_version("gta-sa-steam-3.0", "bbb");
        let changed =
            preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: None,
    }).fixture("preflight");
        assert!(changed.warnings.iter().any(|warning| warning.contains("game variant")));
        assert!(changed.warnings.iter().any(|warning| warning.contains("executable")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_interrupted_vfs_session_recovers_progress_and_restores_live()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "vfs",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        // The game writes progress, then the manager (or the machine) dies
        // before the session can be ended.
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("write");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1);
        assert!(reports[0].live_restored);
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().any(|revision| revision.source == "recovered"),
            "recovery captures the progress the game wrote"
        );
        assert_eq!(
            fs::read(live.join("GTASAsf1.b")).fixture("read"),
            b"pre",
            "recovery restores the pre-session live set"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn only_a_launcher_that_is_the_game_executable_is_accepted()
    {
        let direct = PathBuf::from("C:/games/gta_sa.exe");
        assert!(is_direct_game_launcher("gta_sa.exe", Some(&direct)));
        assert!(is_direct_game_launcher("GTA_SA.EXE", Some(&direct)));
        assert!(!is_direct_game_launcher("PlayGTAIV.exe", Some(&direct)));
        assert!(!is_direct_game_launcher("gta_sa.exe", None));
    }
    #[cfg(windows)]
    #[test]
    fn a_managed_session_ends_after_the_game_a_launcher_handed_off_to()
    {
        // A session ended as soon as the process it started exited. GTA V's
        // executable started directly, or a game Steam restarts, exits at once
        // while the game runs on: the session captured and put the player's own
        // saves back, and the game then saved its progress over them.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let save = live.join("GTASAsf1.b");
        let mut game = None;
        let outcome = run_managed_save_session(
            BeginSaveSession {
                game_root: &root,
                save_set: "main",
                revision: None,
                profile: "p",
                adapter: Some("gta-sa"),
                backend: "native",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            },
            |_session_id| -> Result<(), AppError> {
                game = Some(handed_off_game(
                    &root,
                    &format!("ping -n 3 127.0.0.1 >nul & echo progress> {}", save.display()),
                ));
                return Ok(());
            },
        )
        .fixture("the session runs");
        game.take().fixture("the game started").wait().fixture("the game closes");

        let ended = outcome.ended.fixture("the session ends");
        assert!(ended.live_restored);
        assert_eq!(fs::read(&save).fixture("read the live save"), b"pre", "the player's own save is untouched");
        let progress = root.join("progress.b");
        fs::write(&progress, b"progress\r\n").fixture("the progress the game wrote");
        let progress_hash = sha256_file(&progress).fixture("hash the progress");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().any(|revision| {
                revision.source == "session"
                    && revision
                        .roots
                        .iter()
                        .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b" && file.sha256 == progress_hash))
            }),
            "the game's progress is captured into the set"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn a_session_is_not_ended_while_a_game_of_its_install_runs()
    {
        // Ending or recovering a session checked only the process it started,
        // so a game that process handed off to could still be writing saves.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "native",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        let mut game = handed_off_game(&root, "ping -n 4 127.0.0.1 >nul");

        let refused = end_save_session(&root, None, LiveSaves::Restore);
        game.wait().fixture("the game closes");

        assert!(refused.is_err(), "the session waits for the game: {refused:?}");
        end_save_session(&root, None, LiveSaves::Restore).fixture("end once the game has closed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// A stand-in game under the install: a copy of the shell named like the
    /// game, running `script`, as a launcher that handed off would leave it.
    #[cfg(windows)]
    fn handed_off_game(root: &Path, script: &str) -> std::process::Child
    {
        use std::os::windows::process::CommandExt;
        let game = root.join("gta_sa.exe");
        if !game.is_file()
        {
            let shell = std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
            fs::copy(&shell, &game).fixture("the stand-in game");
        }
        return std::process::Command::new(&game)
            .raw_arg(format!("/C \"{script}\""))
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("start the stand-in game");
    }
    #[test]
    fn the_players_music_and_photos_stay_out_of_a_save_set()
    {
        // GTA San Andreas keeps the radio's `User Tracks` and the camera's
        // `Gallery` in the user-files folder beside the saves. A session
        // treated them as save state: a new song or photo refused the session
        // as changed outside the manager, materializing a set moved them out
        // for the whole play session, and accepting them copied the music
        // library into the vault.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let media = [
            live.join("User Tracks").join("song.mp3"),
            live.join("Gallery").join("gallery1.jpg"),
        ];
        for file in &media
        {
            fs::create_dir_all(file.parent().fixture("media folder")).fixture("create media folder");
            fs::write(file, b"media").fixture("write media");
        }
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];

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
        .fixture("begin while the player's media changed");
        for file in &media
        {
            assert!(file.is_file(), "{} stays during play", file.display());
        }
        fs::write(live.join("GTASAsf2.b"), b"progress").fixture("the game saves");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

        for file in &media
        {
            assert!(file.is_file(), "{} stays after the session", file.display());
        }
        let index = read_save_set_index(&root, "main").fixture("index");
        let captured_media: Vec<&str> = index
            .revisions
            .iter()
            .flat_map(|revision| revision.roots.iter())
            .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
            .filter(|path| path.starts_with("User Tracks/") || path.starts_with("Gallery/"))
            .collect();
        assert!(captured_media.is_empty(), "the vault holds no media: {captured_media:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    /// How far past the quick-exit window the stand-in game session runs.
    const PAST_THE_WINDOW: std::time::Duration = std::time::Duration::from_millis(200);

    #[test]
    fn a_session_ends_as_soon_as_a_long_game_closes()
    {
        // The hand-off wait was told how long the game ran by a clock started
        // after it had closed. Every session read as a launcher that exited at
        // once, and waited the whole grace period (45 seconds) for a handed-off
        // game that was never coming before it captured and restored.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let closed = std::cell::Cell::new(None);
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
            |_session_id| -> Result<(), AppError> {
                // A game session longer than any launcher hand-off, then closed.
                std::thread::sleep(crate::game_launch::quick_exit_window() + PAST_THE_WINDOW); // flakiness: allow: the sleep is the game session whose length is under judgment
                closed.set(Some(std::time::Instant::now()));
                return Ok(());
            },
        )
        .fixture("session");

        let after_close = closed.get().fixture("the game closed").elapsed();
        assert!(outcome.ended.is_ok(), "the session ends");
        assert!(
            after_close < crate::game_launch::handoff_grace(),
            "the session ended {after_close:?} after the game closed"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
