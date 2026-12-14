//! The launch prompt: the three-button dialog and its window procedure.

use std::ptr::{null, null_mut};
use super::{Choice, dialog_template, append_log, Hwnd, WM_INITDIALOG, Rect, SM_CXSCREEN, SM_CYSCREEN, WM_COMMAND, WM_CLOSE};
use super::win32::{DialogBoxIndirectParamW, EnableWindow, EndDialog, GetDlgItem, GetLastError, GetModuleHandleW, GetSystemMetrics, GetWindowRect, SetWindowPos};

pub(super) const BUTTON_NO_MODS: i32 = 100;

pub(super) const BUTTON_MANAGER: i32 = 101;

pub(super) const BUTTON_LAST: i32 = 102;

pub(super) struct DialogState
{
    pub(super) has_profile: bool,
}

pub(super) fn show_dialog(
    display_name: &str,
    profile: Option<&str>,
    pending_journal: bool,
) -> Option<Choice>
{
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
            "\n\nA previous native run is still journaled; No mods uses the game folder \
                 as it is now.",
        );
    }
    let words = dialog_template(&title, &body, profile.is_some());
    // `DLGTEMPLATE` requires DWORD alignment; `Vec<u16>` is only word
    // aligned by contract. Keep the bytes in a `Vec<u32>` backing store.
    let mut aligned = vec![0u32; words.len().div_ceil(2)];
    for (index, word) in words.into_iter().enumerate()
    {
        aligned[index / 2] |= (word as u32) << ((index % 2) * 16);
    }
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
    if result == BUTTON_MANAGER as isize
    {
        return Some(Choice::Manager);
    }
    if result == BUTTON_LAST as isize
    {
        return Some(Choice::LastProfile);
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
            }
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if unsafe { GetWindowRect(dialog, &mut rect) } != 0
            {
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                let x = (unsafe { GetSystemMetrics(SM_CXSCREEN) } - width) / 2;
                let y = (unsafe { GetSystemMetrics(SM_CYSCREEN) } - height) / 2;
                unsafe {
                    SetWindowPos(dialog, null_mut(), x, y, 0, 0, 0x0001 | 0x0004);
                }
            }
            return 1;
        }
        WM_COMMAND =>
        {
            let id = (wparam & 0xffff) as i32;
            if id == BUTTON_NO_MODS || id == BUTTON_MANAGER || id == BUTTON_LAST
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
