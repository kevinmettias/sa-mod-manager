use std::sync::OnceLock;
use std::process::Command;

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

/// Add 7-Zip's password argument, including an empty `-p` when no password was
/// supplied so an encrypted archive fails instead of prompting on a hidden pipe.
pub(crate) fn apply_seven_zip_password(command: &mut Command)
{
    command.arg(format!("-p{}", archive_password().unwrap_or("")));
}
