//! How the manager's window tells this launcher that Play was pressed, without
//! having to close for it: an event of Windows that has this process in its name.

use std::ptr::null_mut;
use super::outside_steam::OwnedHandle;
use super::win32::{CreateEventW, Handle, WaitForMultipleObjects};

const NO_LIMIT: u32 = u32::MAX;

/// The name of the event. The manager has the same words in its
/// `game_launch::play_signal`, which this binary cannot import.
fn name_of(launcher: u32) -> String
{
    return format!("Local\\sa-mod-manager-play-{launcher}");
}

/// The event for this launcher. It is there for as long as Play is waited for:
/// the window sees by it whether anybody would start the game.
pub(super) fn wait_for_play() -> Option<OwnedHandle>
{
    let name: Vec<u16> = name_of(std::process::id()).encode_utf16().chain([0]).collect();
    // SAFETY: the name ends with a null and outlives the call.
    let event = unsafe { CreateEventW(null_mut(), 0, 0, name.as_ptr()) };
    return (!event.is_null()).then(|| return OwnedHandle(event));
}

/// Wait until one of them is signalled or has ended, and tell which.
pub(super) fn wait_for_either(handles: &[Handle]) -> Option<usize>
{
    let count = u32::try_from(handles.len()).ok()?;
    // SAFETY: the list is as long as it says, and its handles are open.
    let which = unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, NO_LIMIT) };
    return usize::try_from(which).ok().filter(|which| return *which < handles.len());
}
