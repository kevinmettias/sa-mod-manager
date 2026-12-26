//! Where session journals live on disk: naming, reading, writing and listing them.

use super::super::transaction::Journal;
use super::{log_warn, Path, PathBuf, state_directory, safe_name, SaveSession, AppError, fs, OsStr, read_capped, MAX_CONTROL_FILE_BYTES, SystemTime, UNIX_EPOCH};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static NEXT_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn sessions_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("sessions");
}

pub(super) fn session_directory(game_root: &Path, session_id: &str) -> PathBuf
{
    return sessions_root(game_root).join(safe_name(session_id));
}

pub(super) fn write_session(game_root: &Path, session: &SaveSession) -> Result<(), AppError>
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

/// Every session, the newest first.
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
    sessions.sort_by_key(start_order);
    sessions.reverse();
    return sessions;
}

/// Where a session comes in the order they started: the seconds, nanoseconds
/// and sequence number in its id. As text the id would not do: the process id
/// comes before the nanoseconds, and those are not padded.
fn start_order(session: &SaveSession) -> (u64, u64, u64)
{
    let id = session.session_id.strip_prefix("save-").unwrap_or_default();
    let numbers: Option<Vec<u64>> = id.split('-').map(|part| return part.parse().ok()).collect();
    return match numbers.as_deref()
    {
        Some(&[seconds, _process, nanos, sequence]) => (seconds, nanos, sequence),
        _ => (session.started_unix, 0, 0),
    };
}

/// The newest session that has not been finalized, if any. More than one
/// unfinalized session is surfaced with a warning naming every candidate.
pub(crate) fn active_session(game_root: &Path) -> Option<SaveSession>
{
    let active: Vec<SaveSession> = list_sessions(game_root)
        .into_iter()
        .filter(|session| return !session.is_finalized() && !session.waiting)
        .collect();
    if active.len() > 1
    {
        log_warn!(
            "several save sessions are unfinalized ({}); using newest {} — finish or recover the others",
            active
                .iter()
                .map(|session| return session.session_id.clone())
                .collect::<Vec<_>>()
                .join(", "),
            active.first().map(|session| return session.session_id.as_str()).unwrap_or("")
        );
    }
    return active.into_iter().next();
}

pub(super) fn new_session_id() -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = NEXT_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // One reading for both parts: between two, a second can pass.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    return format!(
        "save-{}-{}-{}-{}",
        now.as_secs(),
        std::process::id(),
        now.subsec_nanos(),
        sequence
    );
}

pub(super) fn session_path(game_root: &Path, session_id: &str) -> PathBuf
{
    return sessions_root(game_root).join(format!("{}.json", safe_name(session_id)));
}
