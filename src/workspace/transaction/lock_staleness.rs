//! Deciding when a lock is stale: terminal journal state, dead owner, or expired grace period.

use super::{Path, LockRecord, fs, is_process_alive, unix_now};

/// How long a lock whose journal does not exist yet is trusted while its owning
/// process is gone. A live owner is never considered stale, which closes the
/// prepare-stage acquisition race.
pub(crate) const LOCK_GRACE_SECS: u64 = 600;

/// Staleness using the lock file itself: an empty/corrupt record has no owner
/// to evaluate, so it is trusted only until the grace period expires.
pub(crate) fn is_lock_file_stale(
    lock_path: &Path,
    record: &LockRecord,
    session_game_root: &Path,
    session_state: impl Fn(&Path, &str) -> Option<String>,
) -> bool
{
    if record.session_id.is_empty()
    {
        let age = fs::metadata(lock_path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| std::time::SystemTime::now().duration_since(modified).ok());
        return age
            .map(|age| age.as_secs() > LOCK_GRACE_SECS)
            .unwrap_or(true);
    }
    return is_lock_stale(session_game_root, record, session_state);
}

/// A lock is stale when its journal records a terminal state, or when the
/// journal does not exist yet and its owning process is gone past the grace
/// period. `session_state` resolves a session id under a game root to its
/// journal state without making this module depend on the save-session module.
pub(crate) fn is_lock_stale(
    session_game_root: &Path,
    record: &LockRecord,
    session_state: impl Fn(&Path, &str) -> Option<String>,
) -> bool
{
    if record.session_id.is_empty()
    {
        return true;
    }
    let root = record.game_root.as_deref().unwrap_or(session_game_root);
    if let Some(state) = session_state(root, &record.session_id)
    {
        return state == "finalized";
    }
    if let Some(pid) = record.pid
        && is_process_alive(pid)
    {
        return false;
    }
    return match record.created_unix
    {
        Some(created) => unix_now().saturating_sub(created) > LOCK_GRACE_SECS,
        None => true,
    };
}
