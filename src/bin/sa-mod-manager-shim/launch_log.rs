//! The timestamped, size-rotated launch log in the temp folder.

use super::SystemTime;
use super::win32::GetLocalTime;

/// The launch log is rotated to `.old` past this size.
pub(super) const LOG_ROTATE_BYTES: u64 = 512 * 1024;

/// Append a line, stamped with local time and this process id, to
/// `%TEMP%\sa-mod-manager-shim.log`; past `LOG_ROTATE_BYTES` the log moves
/// to `sa-mod-manager-shim.old.log`, replacing the previous one.
pub(super) fn append_log(message: &str)
{
    let path = std::env::temp_dir().join("sa-mod-manager-shim.log");
    if std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > LOG_ROTATE_BYTES)
    {
        let _ = std::fs::rename(&path, path.with_extension("old.log"));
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
        "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}] shim {}: {message}\n",
        now.year,
        now.month,
        now.day,
        now.hour,
        now.minute,
        now.second,
        now.milliseconds,
        std::process::id()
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
