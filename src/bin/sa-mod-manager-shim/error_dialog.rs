//! Reporting a failure in a topmost message box and on stderr.

use std::ptr::null_mut;
use super::{append_log, MB_OK, MB_ICONERROR, MB_TOPMOST, MB_SETFOREGROUND};
use super::win32::MessageBoxW;

pub(super) fn fail(message: &str) -> i32
{
    show_error("SA Mod Manager", message);
    eprintln!("{message}");
    return 1;
}

/// Steam counts the game as running until this box is dismissed, so it is
/// raised above the windows a closing game leaves in front of it.
pub(super) fn show_error(title: &str, message: &str)
{
    append_log(&format!("error shown: {title}"));
    let title = wide(title);
    let message = wide(message);
    // SAFETY: both strings are NUL-terminated UTF-16 that outlive the
    // call, and a null owner window is allowed.
    unsafe {
        MessageBoxW(
            null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}

pub(super) fn wide(value: &str) -> Vec<u16>
{
    let mut units: Vec<u16> = value.encode_utf16().collect();
    units.push(0);
    return units;
}
