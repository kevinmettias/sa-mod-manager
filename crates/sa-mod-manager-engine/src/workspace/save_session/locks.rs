//! The per-game-root session lock and the per-save-root locks shared across installs.

use crate::platform::user_folders::are_the_persons_folders_in_use;
use super::super::save_sets::SaveRootSource;
use super::super::transaction::{
    create_lock_file, is_lock_file_stale, lock_text, normalized_resource,
    LockHolder, overlapping_lock, parse_lock,
    has_resource_overlap,
};
use super::{SessionState, Path, read_session, AppError, fs, PathBuf, Duration, state_directory, SaveSession};

/// Lock acquisition retries and the hash prefix that names a lock file.
pub(super) const LOCK_RETRY_ATTEMPTS: usize = 2;

pub(super) const ROOT_LOCK_ATTEMPTS: usize = 40;

pub(super) const LOCK_POLL_MS: u64 = 25;

pub(super) const LOCK_HASH_PREFIX: usize = 16;

/// The journal state a lock refers to, for staleness checks.
pub(super) fn session_state(root: &Path, session_id: &str) -> Option<String>
{
    return read_session(root, session_id)
        .ok()
        .map(|session| session.state);
}

/// Clear a stale session lock so the next attempt can take it; error while a
/// live session holds it.
pub(super) fn clear_stale_session_lock(path: &Path, game_root: &Path, attempt: usize) -> Result<(), AppError>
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
    pub(super) path: PathBuf,
    pub(super) keep: bool,
}

/// Clear a stale acquisition guard or wait out a live one; error when the
/// attempts run out.
pub(super) fn acquire_guard_contention(path: &Path, game_root: &Path, attempt: usize) -> Result<(), AppError>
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
pub(super) fn clear_stale_root_lock(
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

impl SaveSessionLock
{
    pub fn acquire(game_root: &Path, session_id: &str) -> Result<Self, AppError>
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
    pub fn keep(mut self)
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

pub(super) const ROOT_LOCK_DIRECTORY: &str = "save-root-locks";

pub(super) fn acquire_root_guard(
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
pub(super) fn acquire_lock_file(acquire: LockAcquire<'_>, attempt: usize) -> Result<bool, AppError>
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
pub(super) struct RootAcquireGuard
{
    pub(super) path: PathBuf,
}

impl Drop for RootAcquireGuard
{
    fn drop(&mut self)
    {
        let _ = fs::remove_file(&self.path);
    }
}

/// Remove the per-root locks a finalized session owns.
pub(super) fn release_root_locks(game_root: &Path, session: &SaveSession)
{
    for (path, _) in root_locks_of(&root_lock_directory(game_root), session)
    {
        let _ = fs::remove_file(&path);
    }
}

/// The lock files of a session, each with the folder it is for. They are found
/// by what they say: their names change when a folder that was a link is gone.
fn root_locks_of(lock_dir: &Path, session: &SaveSession) -> Vec<(PathBuf, PathBuf)>
{
    let Ok(entries) = fs::read_dir(lock_dir) else {
        return Vec::new();
    };
    return entries
        .flatten()
        .map(|entry| return entry.path())
        .filter(|path| return path.extension().is_some_and(|extension| return extension == "lock"))
        .filter_map(|path| {
            let record = parse_lock(&fs::read_to_string(&path).ok()?);
            let folder = record.resource.filter(|_| return record.session_id == session.session_id)?;
            return Some((path, folder));
        })
        .collect();
}

/// Whether this session still has the lock of every folder it uses. Another
/// install takes a lock over when the install of its session is gone.
pub(super) fn has_root_locks(game_root: &Path, session: &SaveSession) -> bool
{
    let locks = root_locks_of(&root_lock_directory(game_root), session);
    return session
        .roots
        .iter()
        .all(|root| return locks.iter().any(|(_, folder)| return folder.as_path() == Path::new(&root.path)));
}

/// An install that is not there any more, and that had a session open in one of
/// these folders: what is in them now was saved by it.
pub(super) fn gone_user(game_root: &Path, folders: &[&Path]) -> Option<PathBuf>
{
    let entries = fs::read_dir(root_lock_directory(game_root)).ok()?;
    return entries
        .flatten()
        .filter_map(|entry| return fs::read_to_string(entry.path()).ok())
        .map(|text| return parse_lock(&text))
        .filter(|record| {
            return record.resource.as_ref().is_some_and(|locked| {
                let locked = normalized_resource(locked);
                return folders.iter().any(|folder| return has_resource_overlap(&normalized_resource(folder), &locked));
            });
        })
        .filter_map(|record| return record.game_root)
        .find(|install| return !install.is_dir());
}

/// The session, not `session_id`, that is using one of these folders.
pub(super) fn other_user(game_root: &Path, session_id: &str, folders: &[&Path]) -> Option<LockHolder>
{
    let lock_dir = root_lock_directory(game_root);
    return folders
        .iter()
        .filter_map(|folder| return overlapping_lock(&lock_dir, folder, &session_state))
        .find(|holder| return holder.session_id != session_id);
}

/// Whether a session, of whichever game, plays in the folder a save lies in.
pub(crate) fn is_in_play(save: &Path) -> bool
{
    if !are_the_persons_folders_in_use()
    {
        // The locks of a test lie in its own game folder.
        return false;
    }
    let locks = crate::settings::manager_config_directory().map(|folder| return folder.join(ROOT_LOCK_DIRECTORY));
    let folder = std::path::absolute(save).ok().and_then(|save| return save.parent().map(Path::to_path_buf));
    let Some((locks, folder)) = locks.zip(folder) else
    {
        return false;
    };
    return overlapping_lock(&locks, &folder, &session_state).is_some_and(|holder| {
        let is_played = read_session(&holder.game_root, &holder.session_id)
            .is_ok_and(|session| return session.session_state() == Some(SessionState::Materialized) && !session.waiting);
        // A lock on a folder further in says nothing about this one.
        return is_played && is_inside_or_same(&normalized_resource(&folder), &normalized_resource(&holder.resource));
    });
}

fn is_inside_or_same(folder: &str, locked: &str) -> bool
{
    return folder == locked || folder.strip_prefix(locked).is_some_and(|rest| return rest.starts_with('/'));
}

#[derive(Debug)]
pub(crate) struct SaveRootLocks
{
    pub(super) paths: Vec<PathBuf>,
    pub(super) keep: bool,
}

/// One attempt to create a save-root lock file.
pub(super) struct LockAcquire<'a>
{
    pub(super) path: &'a Path,
    pub(super) root_path: &'a Path,
    pub(super) game_root: &'a Path,
    pub(super) session_id: &'a str,
}

/// Per-root locks shared by every game root. Two installs can point at the same
/// save directory, so the per-game-root session lock alone cannot prevent
/// overlapping roots; these locks live beside the manager configuration and are
/// named by the canonical root path.
pub(super) fn root_lock_directory(game_root: &Path) -> PathBuf
{
    // Tests keep the locks inside the fixture so nothing is written outside
    // it; the cross-root behavior is covered directly with an explicit
    // directory.
    if !are_the_persons_folders_in_use()
    {
        return state_directory(game_root).join(ROOT_LOCK_DIRECTORY);
    }
    return crate::settings::manager_config_directory()
        .map(|dir| dir.join(ROOT_LOCK_DIRECTORY))
        .unwrap_or_else(|| state_directory(game_root).join(ROOT_LOCK_DIRECTORY));
}

impl SaveRootLocks
{
    pub fn acquire(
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
            if let Some(holder) = overlapping_lock(lock_dir, root.path, &session_state)
            {
                let session = &holder.session_id;
                return Err(AppError::Usage(format!(
                    "save root `{}` overlaps `{}` held by managed session `{session}` of {}; close that \
                     game, or run `saves session recover --game \"{}\"`, and try again",
                    root.path.display(),
                    holder.resource.display(),
                    holder.game_root.display(),
                    holder.game_root.display()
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
    pub fn keep(mut self)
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

pub(super) fn root_lock_path(lock_dir: &Path, root: &Path) -> PathBuf
{
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let key = canonical
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let hash = super::super::content_identity::sha256_bytes(key.as_bytes());
    let hash = hash.strip_prefix("sha256:").unwrap_or(&hash);
    return lock_dir.join(format!("{}.lock", &hash[..LOCK_HASH_PREFIX]));
}
