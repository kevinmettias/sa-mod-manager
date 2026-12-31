//! The launch prompt: the manager's launch window, with the built-in three-button dialog and its window procedure for when the manager cannot show it.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};
use super::{Choice, Configuration, CREATE_NO_WINDOW, dialog_template, append_log, parse_choice, Hwnd, WM_INITDIALOG, Rect, SM_CXSCREEN, SM_CYSCREEN, WM_COMMAND, WM_CLOSE};
use super::win32::{DialogBoxIndirectParamW, EnableWindow, EndDialog, GetDlgItem, GetLastError, GetModuleHandleW, GetSystemMetrics, GetWindowRect, SetWindowPos};

/// What the launch prompt shows besides the game's name.
pub(super) struct PromptContent<'a>
{
    /// The active profile's display name, when one is selected.
    pub(super) profile: Option<&'a str>,
    /// A native run is still applied to the game folder, so "no mods" does
    /// not start the game unmodded.
    pub(super) is_run_pending: bool,
}

/// Ask how to launch: in the manager's launch window, drawn like the manager
/// itself, or in the built-in dialog when that window cannot be shown.
pub(super) fn show_dialog(configuration: &Configuration, content: &PromptContent<'_>) -> Option<Choice>
{
    match choose_in_manager(configuration, content)
    {
        Ok(choice) => return choice,
        Err(reason) => append_log(&format!(
            "the manager's launch window could not be used ({reason}); showing the built-in prompt"
        )),
    }
    return show_native_dialog(&configuration.display_name, content);
}

/// Run `launch-dialog choose` and read back the choice it printed.
pub(super) fn choose_in_manager(
    configuration: &Configuration,
    content: &PromptContent<'_>,
) -> Result<Option<Choice>, String>
{
    let mut command = Command::new(&configuration.manager);
    command
        .args(["launch-dialog", "choose", "--name"])
        .arg(&configuration.display_name)
        .arg("--game")
        .arg(&configuration.game_root);
    if let Some(profile) = content.profile
    {
        command.arg("--profile").arg(profile);
    }
    if content.is_run_pending
    {
        command.arg("--run-pending");
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    let output = command
        .output()
        .map_err(|error| format!("could not start it: {error}"))?;
    if !output.status.success()
    {
        return Err(format!(
            "it ended with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    return window_choice(&String::from_utf8_lossy(&output.stdout));
}

/// The choice the launch window printed: nothing when it was closed without
/// one. It is the last line: a profile that was made active in the window is
/// told before it.
pub(super) fn window_choice(output: &str) -> Result<Option<Choice>, String>
{
    let word = output.lines().map(str::trim).rfind(|line| return !line.is_empty()).unwrap_or_default();
    if word.is_empty()
    {
        return Ok(None);
    }
    return parse_choice(word).map(Some);
}

pub(super) const BUTTON_NO_MODS: i32 = 100;

pub(super) const BUTTON_MANAGER: i32 = 101;

pub(super) const BUTTON_LAST: i32 = 102;

pub(super) const BUTTON_NO_MODS_MAP: i32 = 103;

pub(super) const BUTTON_LAST_PHONE: i32 = 104;

pub(super) const BUTTON_NO_MODS_PHONE: i32 = 105;

pub(super) struct DialogState
{
    pub(super) has_profile: bool,
}

/// The built-in three-button dialog.
pub(super) fn show_native_dialog(display_name: &str, content: &PromptContent<'_>) -> Option<Choice>
{
    let profile = content.profile;
    let pending_journal = content.is_run_pending;
    let title = format!("SA Mod Manager - {display_name}");
    let mut body = match profile
    {
        Some(profile) => format!(
            "Choose how to launch {display_name}.\n\nActive profile: {profile}"
        ),
        None => format!(
            "Choose how to launch {display_name}.\n\nNo active profile is selected."
        ),
    };
    if pending_journal
    {
        body.push_str(
            "\n\nA previous native run is still applied; No mods cleans it up first, \
                 and does not start the game if it cannot.",
        );
    }
    let words = dialog_template(&title, &body, profile.is_some());
    // `DLGTEMPLATE` requires DWORD alignment; `Vec<u16>` is only word
    // aligned by contract. Keep the bytes in a `Vec<u32>` backing store.
    let aligned: Vec<u32> = words
        .chunks(2)
        .map(|pair| {
            let low = pair.first().copied().map_or(0, u32::from);
            let high = pair.get(1).copied().map_or(0, u32::from);
            return low | (high << 16);
        })
        .collect();
    let mut state = DialogState {
        has_profile: profile.is_some(),
    };
    let instance = unsafe { GetModuleHandleW(null()) };
    let result = unsafe {
        DialogBoxIndirectParamW(
            instance,
            aligned.as_ptr().cast(),
            null_mut(),
            Some(dialog_procedure),
            (&mut state as *mut DialogState) as isize,
        )
    };
    if result == -1
    {
        let error = unsafe { GetLastError() };
        append_log(&format!("DialogBoxIndirectParamW failed with {error}"));
    }
    if result == BUTTON_NO_MODS as isize
    {
        return Some(Choice::NoMods);
    }
    if result == BUTTON_NO_MODS_MAP as isize
    {
        return Some(Choice::NoModsWithMap);
    }
    if result == BUTTON_NO_MODS_PHONE as isize
    {
        return Some(Choice::NoModsWithPhone);
    }
    if result == BUTTON_MANAGER as isize
    {
        return Some(Choice::Manager);
    }
    if result == BUTTON_LAST as isize
    {
        return Some(Choice::LastProfile);
    }
    if result == BUTTON_LAST_PHONE as isize
    {
        return Some(Choice::LastProfileWithPhone);
    }
    return None;
}

pub(super) unsafe extern "system" fn dialog_procedure(
    dialog: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize
{
    match message
    {
        WM_INITDIALOG =>
        {
            let state = unsafe { &*(lparam as *const DialogState) };
            if !state.has_profile
            {
                unsafe { EnableWindow(GetDlgItem(dialog, BUTTON_LAST), 0) };
                unsafe { EnableWindow(GetDlgItem(dialog, BUTTON_LAST_PHONE), 0) };
            }
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if unsafe { GetWindowRect(dialog, &mut rect) } != 0
            {
                let width = rect.right.saturating_sub(rect.left);
                let height = rect.bottom.saturating_sub(rect.top);
                let x = unsafe { GetSystemMetrics(SM_CXSCREEN) }.saturating_sub(width) / 2;
                let y = unsafe { GetSystemMetrics(SM_CYSCREEN) }.saturating_sub(height) / 2;
                unsafe {
                    SetWindowPos(dialog, null_mut(), x, y, 0, 0, 0x0001 | 0x0004);
                }
            }
            return 1;
        }
        WM_COMMAND =>
        {
            let id = (wparam & 0xffff) as i32;
            if id == BUTTON_NO_MODS
                || id == BUTTON_NO_MODS_MAP
                || id == BUTTON_NO_MODS_PHONE
                || id == BUTTON_MANAGER
                || id == BUTTON_LAST
                || id == BUTTON_LAST_PHONE
            {
                unsafe { EndDialog(dialog, id as isize) };
                return 1;
            }
            return 0;
        }
        WM_CLOSE =>
        {
            unsafe { EndDialog(dialog, 0) };
            return 1;
        }
        _ => return 0,
    }
}
