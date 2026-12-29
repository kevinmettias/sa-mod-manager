//! The keyboard while a game is played. Only the keys that somebody chose are asked for, and only whether
//! they are down.

use crate::hotkey::Hotkey;
use windows_sys::Win32::System::Diagnostics::Debug::Beep;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// How high and how long the sounds are that say what a key did, in hertz and milliseconds.
const ON: u32 = 880;
const OFF: u32 = 440;
const LASTS: u32 = 70;

/// Whether the key is down now, with just those beside it that belong to it.
#[must_use]
pub fn is_down(key: Hotkey) -> bool
{
    // SAFETY: the call takes a number and gives one back.
    let held = |code: u16| return unsafe { GetAsyncKeyState(i32::from(code)) } < 0;
    let is_just_that = held(VK_CONTROL) == key.has_control && held(VK_SHIFT) == key.has_shift && held(VK_MENU) == key.has_alt;
    return is_just_that && held(u16::from(key.code));
}

/// Whether the window that is typed into belongs to this program.
#[must_use]
pub fn is_in_front(process_id: u32) -> bool
{
    let mut owner = 0;
    // SAFETY: a window that is gone is refused by the second call, and `owner` lives through it.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &raw mut owner) };
    return owner == process_id;
}

/// Say with a sound that something was switched on or off: the game covers every window that could.
pub fn sound(is_on: bool)
{
    // SAFETY: the call takes two numbers.
    unsafe { Beep(if is_on { ON } else { OFF }, LASTS) };
}
