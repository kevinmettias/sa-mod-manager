//! One writer at a time for each save set.

use std::time::{Duration, Instant};
use super::{AppError, ErrorContext, Path, fs, safe_name, save_sets_root};

/// How long a writer waits for the one before it. Capturing a large folder of
/// saves takes seconds; what takes longer than this hangs.
const PATIENCE: Duration = Duration::from_secs(30);

/// The time between two tries.
const PAUSE: Duration = Duration::from_millis(20);

/// Held while a save set changes, from reading its index until the new one is
/// written. Without it two writers read the same index, and the later one wrote
/// its own over the revision of the other: an edit made in the window while the
/// game closed was gone, although it had been reported as done.
///
/// It is a lock of the operating system on a file beside the set, which ends
/// with the program that holds it. Reading needs no lock, because the index is
/// replaced in one step. Whoever holds it must not wait for it again.
#[derive(Debug)]
pub(crate) struct SetLock
{
    _file: fs::File,
}

impl SetLock
{
    /// Wait for the writers before this one.
    pub(crate) fn wait_for(game_root: &Path, set: &str) -> Result<Self, AppError>
    {
        return Self::wait(game_root, set, PATIENCE);
    }

    pub(super) fn wait(game_root: &Path, set: &str, patience: Duration) -> Result<Self, AppError>
    {
        let folder = save_sets_root(game_root);
        fs::create_dir_all(&folder)?;
        let path = folder.join(format!("{}.lock", safe_name(set)));
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .with_context(|| return format!("open {}", path.display()))?;
        let began = Instant::now();
        loop
        {
            match file.try_lock()
            {
                Ok(()) => return Ok(Self { _file: file }),
                Err(fs::TryLockError::WouldBlock) if began.elapsed() < patience => std::thread::sleep(PAUSE),
                Err(fs::TryLockError::WouldBlock) =>
                {
                    return Err(AppError::Usage(format!(
                        "another window or command is changing save set `{set}`, so nothing was written; try again in a moment"
                    )));
                }
                Err(fs::TryLockError::Error(err)) => return Err(AppError::from(err).context(format!("lock {}", path.display()))),
            }
        }
    }
}
