//! Atomic publication of a lock file with its ownership record.

use super::{OsStr, Path, fs};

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
pub(super) fn write_new_lock_record(mut file: fs::File, text: &str) -> std::io::Result<bool>
{
    use std::io::Write;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    return Ok(true);
}
