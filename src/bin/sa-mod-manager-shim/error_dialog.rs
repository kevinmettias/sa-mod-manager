//! Reporting a failure: always in the launch log; on screen in the manager's error window, where the text can be selected and copied, or in a topmost message box when the manager cannot show it.

use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use super::{append_log, Configuration, CREATE_NO_WINDOW, MB_OK, MB_ICONERROR, MB_TOPMOST, MB_SETFOREGROUND};

/// Report a failure and return the shim's failing exit code. Before the
/// command line is read there is no manager to show it.
pub(super) fn fail(configuration: Option<&Configuration>, message: &str) -> i32
{
    show_error(configuration, "SA Mod Manager", message);
    eprintln!("{message}");
    return 1;
}

/// Steam counts the game as running until the report is closed, so either
/// window is raised above the windows a closing game leaves in front of it.
pub(super) fn show_error(configuration: Option<&Configuration>, title: &str, message: &str)
{
    append_log(&format!("error shown: {title}\n{message}"));
    if let Some(configuration) = configuration
        && is_error_shown_in_manager(configuration, title, message)
    {
        return;
    }
    show_error_box(title, message);
}

/// Show the report in the manager's `launch-dialog error` window. False when
/// it could not be shown there, so the caller falls back to a message box.
pub(super) fn is_error_shown_in_manager(configuration: &Configuration, title: &str, message: &str) -> bool
{
    let mut command = Command::new(&configuration.manager);
    command
        .args(["launch-dialog", "error", "--name"])
        .arg(&configuration.display_name)
        .arg("--game")
        .arg(&configuration.game_root)
        .arg("--title")
        .arg(title)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = match command.spawn()
    {
        Ok(child) => child,
        Err(error) =>
        {
            append_log(&format!("the manager's error window could not start: {error}"));
            return false;
        }
    };
    if let Some(mut input) = child.stdin.take()
        && let Err(error) = input.write_all(message.as_bytes())
    {
        append_log(&format!("the error could not be passed to the manager's window: {error}"));
    }
    return match child.wait()
    {
        Ok(status) if status.success() => true,
        Ok(status) =>
        {
            append_log(&format!("the manager's error window ended with {status}; showing a message box"));
            false
        }
        Err(error) =>
        {
            append_log(&format!("the manager's error window could not be waited for: {error}"));
            false
        }
    };
}

/// The plain Windows message box, for when the manager cannot show the report.
pub(super) fn show_error_box(title: &str, message: &str)
{
    use std::ptr::null_mut;
    use super::win32::MessageBoxW;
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
