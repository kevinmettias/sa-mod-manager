//! Fixture support that makes a file or folder look two days old.

use super::*;

pub(super) const SAMPLE_TWO_DAYS_SECS: u64 = 2 * SECONDS_PER_DAY;

pub(super) const WIN32_GENERIC_READ: u32 = 0x100;

pub(super) const WIN32_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

    /// Make a file or folder look two days old.
pub(super) fn backdate_file_time(path: &Path)
{
    #[cfg(windows)]
    use std::os::windows::fs::OpenOptionsExt;
    let mut options = fs::File::options();
    #[cfg(windows)]
    {
        // FILE_WRITE_ATTRIBUTES, with backup semantics so a folder opens.
        options
            .access_mode(WIN32_GENERIC_READ)
            .custom_flags(WIN32_FLAG_BACKUP_SEMANTICS);
    }
    #[cfg(not(windows))]
    {
        options.read(true);
    }
    options
        .open(path)
        .fixture("open for backdating")
        .set_modified(
            SystemTime::now()
                .checked_sub(Duration::from_secs(SAMPLE_TWO_DAYS_SECS))
                .expect("two days ago is a representable time"),
        )
        .fixture("backdate");
}
