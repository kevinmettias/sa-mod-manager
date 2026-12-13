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
