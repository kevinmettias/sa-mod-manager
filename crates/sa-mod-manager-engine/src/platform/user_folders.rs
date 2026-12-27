//! Whether this process keeps its records in the person's own folders.
//!
//! The logs every game shares, the locks on save folders, the backups of the
//! manager's own files: a program keeps them where the person's settings are.
//! A test of any crate must not, or its made-up failures end up among real
//! ones and its backups push real ones out. No build setting can tell the two
//! apart from inside this crate, so the program says so when it starts, and
//! whoever does not say so stays out of those folders.

use std::sync::atomic::{AtomicBool, Ordering};

static IN_USE: AtomicBool = AtomicBool::new(false);

/// This process runs for a person: keep its records in their folders. The
/// program calls it first thing; no test does.
pub fn use_the_persons_folders()
{
    IN_USE.store(true, Ordering::Relaxed);
}

pub(crate) fn are_the_persons_folders_in_use() -> bool
{
    return IN_USE.load(Ordering::Relaxed);
}

#[cfg(test)]
mod tests
{
    #[test]
    fn a_test_stays_out_of_the_persons_folders()
    {
        assert!(!super::are_the_persons_folders_in_use());
        let logs = crate::logging::shared_log_directory().expect("a folder for the logs");
        let theirs = crate::settings::manager_config_directory().expect("a settings folder");
        assert!(!logs.starts_with(&theirs), "{} is under {}", logs.display(), theirs.display());
    }
}
