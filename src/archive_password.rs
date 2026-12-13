// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use std::sync::Mutex;

/// A per-process archive password supplied by the CLI or the import panel. Never
/// written to disk, logs, journals or telemetry. It exists only for the lifetime
/// of the process, and a later explicit value replaces an earlier one (the UI
/// may import archives with different passwords in one session).
// scope: allow: the archive password is process-wide by design: it must never reach disk, so no owner can hold it
static ARCHIVE_PASSWORD: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn set_archive_password(password: String)
{
    let mut guard = ARCHIVE_PASSWORD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(password);
}

/// Forget the current password (the UI clears it when its field is emptied).
pub(crate) fn clear_archive_password()
{
    let mut guard = ARCHIVE_PASSWORD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = None;
}

pub(crate) fn archive_password() -> Option<String>
{
    return ARCHIVE_PASSWORD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn password_can_be_replaced_and_cleared()
    {
        set_archive_password("first".to_string());
        assert_eq!(archive_password().as_deref(), Some("first"));
        // Unlike the old OnceLock, a second archive may use a different password.
        set_archive_password("second".to_string());
        assert_eq!(archive_password().as_deref(), Some("second"));
        clear_archive_password();
        assert!(archive_password().is_none());
    }
}
