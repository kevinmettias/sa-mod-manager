use std::sync::OnceLock;

/// A per-process archive password supplied by the CLI. Never written to disk,
/// logs, journals or telemetry. It exists only for the lifetime of the process.
static ARCHIVE_PASSWORD: OnceLock<String> = OnceLock::new();

pub(crate) fn set_archive_password(password: String)
{
    if ARCHIVE_PASSWORD.set(password).is_err()
    {
        // A second source is ignored; the first explicit source wins.
    }
}

pub(crate) fn archive_password() -> Option<&'static str>
{
    return ARCHIVE_PASSWORD.get().map(String::as_str);
}
