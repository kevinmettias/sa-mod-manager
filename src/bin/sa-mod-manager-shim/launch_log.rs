//! The timestamped, size-rotated launch log, kept with the manager's shared logs.

use std::path::PathBuf;
use super::SystemTime;
use super::win32::GetLocalTime;

/// The launch log is rotated to `shim.log.1` past this size, matching the
/// manager's own logs.
pub(super) const LOG_ROTATE_BYTES: u64 = 2 * 1024 * 1024;

/// The launch log's file name inside [`log_directory`].
pub(super) const LOG_FILE: &str = "shim.log";

/// The folder the manager keeps the logs every game shares in:
/// `SA_MOD_MANAGER_LOG_DIR` when set, else `%APPDATA%\sa-mod-manager\logs`
/// beside the user config, else the temp folder. Tests keep their own, so a
/// test run never writes into (or rotates away) the owner's launch history:
/// tests sharing the temp-folder log once pushed a real failed launch out of
/// it within minutes.
pub(super) fn log_directory() -> PathBuf
{
    #[cfg(test)]
    return std::env::temp_dir().join("sa-mod-manager-shim-test-logs");
    #[cfg(not(test))]
    {
        if let Some(explicit) = std::env::var_os("SA_MOD_MANAGER_LOG_DIR").filter(|value| !value.is_empty())
        {
            return PathBuf::from(explicit);
        }
        return std::env::var_os("APPDATA")
            .filter(|value| !value.is_empty())
            .map(|appdata| PathBuf::from(appdata).join("sa-mod-manager").join("logs"))
            .unwrap_or_else(std::env::temp_dir);
    }
}

/// Append a message, stamped with local time and this process id, to the
/// launch log; a message of several lines is indented beneath its stamp.
pub(super) fn append_log(message: &str)
{
    let directory = log_directory();
    // Logging never stops a launch: with no folder to log into, the line is
    // dropped.
    if std::fs::create_dir_all(&directory).is_err()
    {
        return;
    }
    let path = directory.join(LOG_FILE);
    if std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > LOG_ROTATE_BYTES)
    {
        let _ = std::fs::rename(&path, directory.join(format!("{LOG_FILE}.1")));
    }
    let mut now = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: `now` is a writable `SYSTEMTIME` the call fills in.
    unsafe { GetLocalTime(&mut now) };
    let line = format!(
        "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}] shim {}: {}\n",
        now.year,
        now.month,
        now.day,
        now.hour,
        now.minute,
        now.second,
        now.milliseconds,
        std::process::id(),
        indented_message(message)
    );
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = file.write_all(line.as_bytes());
    }
}

/// The message with every line after the first indented, so a multi-line
/// error stays one block under its stamp.
pub(super) fn indented_message(message: &str) -> String
{
    return message.trim_end().replace('\n', "\n    ");
}
