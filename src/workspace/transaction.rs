//! Shared recoverable-transaction primitives.
//!
//! This module is the first step of the consolidation described in
//! `docs/plans/transaction-engine.md`: process-aware resource locks, their
//! durable record format, and overlap checks. Save sessions are the first
//! consumer; update batches and the other journals follow without on-disk
//! schema changes.
use crate::prelude::*;

/// A FILETIME splits into two 32-bit halves.
const U32_BITS: u32 = 32;
use serde::de::DeserializeOwned;

/// A typed, durable journal file. Every transition writes the whole record
/// atomically, so recovery only ever sees a complete state before or after a
/// change. The record primitive lives in the `sa-mod-manager-record-log`
/// crate; this wrapper supplies the manager's error vocabulary and size cap.
pub(crate) struct Journal
{
    path: PathBuf,
    inner: sa_mod_manager_record_log::Journal,
}

impl Journal
{
    pub(crate) fn new(path: PathBuf) -> Self
    {
        return Self {
            inner: sa_mod_manager_record_log::Journal::new(path.clone()),
            path,
        };
    }

    pub(crate) fn read<RecordType: DeserializeOwned>(
        &self,
        label: &str,
    ) -> Result<Option<RecordType>, AppError>
    {
        return match self.inner.read::<RecordType>(MAX_CONTROL_FILE_BYTES)
        {
            Ok(value) => Ok(value),
            Err(sa_mod_manager_record_log::JournalError::Io(err)) => Err(AppError::from(err)
                .context(format!("read {label} {}", self.path.display()))),
            Err(err) => Err(AppError::Usage(format!("invalid {label}: {err}"))),
        };
    }

    pub(crate) fn write<RecordType: Serialize>(
        &self,
        label: &str,
        value: &RecordType,
    ) -> Result<(), AppError>
    {
        return match self.inner.write(value)
        {
            Ok(()) => Ok(()),
            Err(sa_mod_manager_record_log::JournalError::Serialize(err)) => {
                Err(AppError::Tool(format!("serialize {label}: {err}")))
            }
            Err(err) => Err(AppError::from(std::io::Error::other(format!("{err}"))).context(
                format!("write {label} {}", self.path.display()),
            )),
        };
    }
}

/// How long a lock whose journal does not exist yet is trusted while its owning
/// process is gone. A live owner is never considered stale, which closes the
/// prepare-stage acquisition race.
pub(crate) const LOCK_GRACE_SECS: u64 = 600;

#[derive(Debug)]
pub(crate) struct LockRecord
{
    pub(crate) session_id: String,
    pub(crate) game_root: Option<PathBuf>,
    /// The locked resource (a save root for save sessions).
    pub(crate) resource: Option<PathBuf>,
    pub(crate) pid: Option<u32>,
    pub(crate) created_unix: Option<u64>,
}

pub(crate) fn lock_text(
    session_id: &str,
    game_root: Option<&Path>,
    resource: Option<&Path>,
) -> String
{
    let mut text = format!(
        "session={session_id}\npid={}\ncreated={}\n",
        std::process::id(),
        unix_now()
    );
    if let Some(root) = game_root
    {
        text.push_str(&format!("game_root={}\n", root.display()));
    }
    if let Some(root) = resource
    {
        // Historical field name; save sessions lock save roots.
        text.push_str(&format!("save_root={}\n", root.display()));
    }
    return text;
}

pub(crate) fn parse_lock(text: &str) -> LockRecord
{
    let fields: BTreeMap<&str, &str> = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    if let Some(session_id) = fields.get("session")
    {
        return LockRecord {
            session_id: session_id.to_string(),
            game_root: fields.get("game_root").map(PathBuf::from),
            resource: fields.get("save_root").map(PathBuf::from),
            pid: fields.get("pid").and_then(|value| value.parse::<u32>().ok()),
            created_unix: fields
                .get("created")
                .and_then(|value| value.parse::<u64>().ok()),
        };
    }
    // Legacy formats: the main lock held only the session id; resource locks
    // held the session id and the owning game root on one line each.
    let mut lines = text.lines();
    let session_id = lines.next().map(str::trim).unwrap_or("").to_string();
    let game_root = lines
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    return LockRecord {
        session_id,
        game_root,
        resource: None,
        pid: None,
        created_unix: None,
    };
}

/// Atomically publish a lock file with its ownership record. The record is
/// written to a sibling temp file first and hardlinked into place, so another
/// process can never observe an empty lock and mistake it for stale.
pub(crate) fn create_lock_file(path: &Path, text: &str) -> std::io::Result<bool>
{
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().filter(|path| !path.as_os_str().is_empty());
    if let Some(parent) = parent
    {
        fs::create_dir_all(parent)?;
    }
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or("lock");
    let temp = path.with_file_name(format!(
        ".{name}.tmp-{}-{}",
        std::process::id(),
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    {
        let mut file = fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    let linked = fs::hard_link(&temp, path);
    let _ = fs::remove_file(&temp);
    return match linked
    {
        Ok(()) => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(_) =>
        {
            // Filesystems without hardlinks still get the record, but the
            // create/write window exists; an empty record fails closed until
            // its grace period expires.
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(file) => write_new_lock_record(file, text),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
                Err(err) => Err(err),
            }
        }
    };
}

/// Record the lock owner in a file created this instant, then make it durable.
fn write_new_lock_record(mut file: fs::File, text: &str) -> std::io::Result<bool>
{
    use std::io::Write;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    return Ok(true);
}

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

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;
const STILL_ACTIVE: u32 = 259;
#[cfg(windows)]
pub(crate) fn is_process_alive(pid: u32) -> bool
{
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(handle: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    // SAFETY: pid names a process the caller identified; OpenProcess validates the access mask and returns null on failure, which is checked before use.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null()
    {
        return false;
    }
    let mut code = 0u32;
    // SAFETY: handle is the non-null process handle just opened and owned here; `&mut code` is a live u32 released by CloseHandle below.
    let read = unsafe { GetExitCodeProcess(handle, &mut code) };
    // SAFETY: handle is the non-null process handle opened above, owned only by this scope; closing it once here is its contract.
    unsafe
    {
        CloseHandle(handle);
    }
    return read != 0 && code == STILL_ACTIVE;
}

#[cfg(not(windows))]
pub(crate) fn is_process_alive(_pid: u32) -> bool
{
    return false;
}

/// The process creation timestamp identity (Windows), used with the PID so a
/// recycled PID is not mistaken for the launched game.
#[cfg(windows)]
pub(crate) fn process_start_ticks(pid: u32) -> Option<u64>
{
    use std::ffi::c_void;

    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct FileTime
    {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetProcessTimes(
            process: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    // SAFETY: pid names a process the caller identified; OpenProcess validates the access mask and returns null on failure, which is checked before use.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null()
    {
        return None;
    }
    let mut creation = FileTime { low: 0, high: 0 };
    // SAFETY: handle is the non-null process handle owned by this scope; all four FileTime out-pointers are live stack values, and the handle is closed below.
    let ok = unsafe {
        let mut exit = FileTime { low: 0, high: 0 };
        let mut kernel = FileTime { low: 0, high: 0 };
        let mut user = FileTime { low: 0, high: 0 };
        GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
    };
    // SAFETY: handle is the non-null process handle opened above, owned only by this scope; closing it once here is its contract.
    unsafe
    {
        CloseHandle(handle);
    }
    if ok == 0
    {
        return None;
    }
    return Some((u64::from(creation.high) << U32_BITS) | u64::from(creation.low));
}

#[cfg(not(windows))]
pub(crate) fn process_start_ticks(_pid: u32) -> Option<u64>
{
    return None;
}

/// Alive *and* still the same process when a creation timestamp was recorded.
pub(crate) fn is_process_alive_with_identity(pid: u32, start_ticks: Option<u64>) -> bool
{
    if !is_process_alive(pid)
    {
        return false;
    }
    return match start_ticks
    {
        Some(expected) => process_start_ticks(pid) == Some(expected),
        None => true,
    };
}

const PROCESS_TERMINATE: u32 = 0x0001;
/// Terminate a launched game only when its identity still matches. Used when a
/// session cannot record process ownership and continuing would leave an
/// untracked game writing save files.
#[cfg(windows)]
pub(crate) fn try_terminate_process(pid: u32, start_ticks: Option<u64>) -> bool
{
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    if !is_process_alive_with_identity(pid, start_ticks)
    {
        return false;
    }
    // SAFETY: pid was checked against a live process with matching start ticks; OpenProcess validates the access mask and returns null on failure, which is checked.
    let handle = unsafe {
        OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null()
    {
        return false;
    }
    // SAFETY: handle is a non-null handle for the verified process, owned only by this scope, and the termination request needs no caller memory.
    let ok = unsafe { TerminateProcess(handle, 1) };
    // SAFETY: handle is the non-null process handle opened above, owned only by this scope; closing it once here is its contract.
    unsafe
    {
        CloseHandle(handle);
    }
    return ok != 0;
}

#[cfg(not(windows))]
pub(crate) fn try_terminate_process(_pid: u32, _start_ticks: Option<u64>) -> bool
{
    return false;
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

/// Canonical, case-folded form of a path for overlap checks.
pub(crate) fn normalized_resource(path: &Path) -> String
{
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    return canonical
        .display()
        .to_string()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
}

/// True when one resource contains the other (or they are equal). Equality
/// alone is insufficient: a lock on a parent directory and one on a child
/// directory write the same files.
pub(crate) fn has_resource_overlap(left: &str, right: &str) -> bool
{
    return left == right
        || left.starts_with(&format!("{right}/"))
        || right.starts_with(&format!("{left}/"));
}

/// A live lock in `lock_dir` whose resource overlaps `resource`.
pub(crate) fn overlapping_lock(
    lock_dir: &Path,
    resource: &Path,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    session_state: &dyn Fn(&Path, &str) -> Option<String>,
) -> Option<(PathBuf, String)>
{
    let entries = fs::read_dir(lock_dir).ok()?;
    let current = normalized_resource(resource);
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("lock")
        {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let record = parse_lock(&text);
        let Some(other_resource) = record.resource.as_deref() else {
            continue;
        };
        let Some(other_game_root) = record.game_root.as_deref() else {
            continue;
        };
        if !has_resource_overlap(&current, &normalized_resource(other_resource))
        {
            continue;
        }
        if is_lock_file_stale(&path, &record, other_game_root, session_state)
        {
            continue;
        }
        return Some((other_resource.to_path_buf(), record.session_id));
    }
    return None;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_live_owner_is_not_stale_before_its_journal_exists()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-lock-stale-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let no_session = |_: &Path, _: &str| None;
        let live = LockRecord {
            session_id: "s".to_string(),
            game_root: Some(root.clone()),
            resource: None,
            pid: Some(std::process::id()),
            created_unix: Some(0),
        };
        assert!(!is_lock_stale(&root, &live, no_session));
        let dead = LockRecord {
            session_id: "s".to_string(),
            game_root: Some(root.clone()),
            resource: None,
            pid: Some(u32::MAX - 1),
            created_unix: Some(0),
        };
        assert!(is_lock_stale(&root, &dead, no_session));
        let recent = LockRecord {
            created_unix: Some(unix_now()),
            ..dead
        };
        assert!(!is_lock_stale(&root, &recent, no_session));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn nested_resources_are_detected_as_overlapping()
    {
        assert!(has_resource_overlap("c:/games/saves", "c:/games/saves"));
        assert!(has_resource_overlap(
            "c:/games/saves/episodes",
            "c:/games/saves"
        ));
        assert!(has_resource_overlap(
            "c:/games/saves",
            "c:/games/saves/episodes"
        ));
        assert!(!has_resource_overlap("c:/games/saves", "c:/games/saves2"));
    }
}
