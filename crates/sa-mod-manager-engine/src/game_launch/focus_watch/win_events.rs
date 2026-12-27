//! Windows' window events for the focus timeline: a thread that asks to be told when the foreground window changes or a window is minimized or restored, and passes each to the timeline.

use super::{FocusKind, observe};
use std::os::raw::c_void;

type Handle = *mut c_void;

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;
const EVENT_SYSTEM_MINIMIZEEND: u32 = 0x0017;
/// Call back on the listening thread, not inside the other program.
const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
/// The event concerns the window itself, not a part of it.
const OBJID_WINDOW: i32 = 0;

type WinEventProc = unsafe extern "system" fn(Handle, u32, Handle, i32, i32, u32, u32);

#[link(name = "user32")]
unsafe extern "system" {
    #[link_name = "SetWinEventHook"]
    fn set_win_event_hook(
        event_min: u32,
        event_max: u32,
        module: Handle,
        callback: WinEventProc,
        program_id: u32,
        thread_id: u32,
        flags: u32,
    ) -> Handle;
    #[link_name = "GetMessageW"]
    fn get_message(message: *mut c_void, window: Handle, filter_min: u32, filter_max: u32) -> i32;
    #[link_name = "GetWindowThreadProcessId"]
    fn window_program_id(window: Handle, program_id: *mut u32) -> u32;
}

/// Start the listening thread. Windows delivers out-of-context window events
/// to the thread that asked for them while it waits for messages, so the
/// thread does nothing else.
pub(super) fn listen()
{
    std::thread::spawn(|| {
        // SAFETY: plain FFI registrations with a callback that lives for the
        // whole program; a null handle means Windows refused one, and the
        // timeline then stays empty.
        let foreground = unsafe {
            set_win_event_hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, std::ptr::null_mut(), on_event, 0, 0, WINEVENT_OUTOFCONTEXT)
        };
        // SAFETY: as above.
        let minimize = unsafe {
            set_win_event_hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, std::ptr::null_mut(), on_event, 0, 0, WINEVENT_OUTOFCONTEXT)
        };
        if foreground.is_null() && minimize.is_null()
        {
            return;
        }
        // MSG is 48 bytes on 64-bit Windows and 28 on 32-bit; this holds either.
        let mut message = [0u64; 6];
        // SAFETY: `message` is storage of a MSG's size that this loop owns.
        // unbounded-loop: allow: the thread waits for window events for the whole life of the program
        while unsafe { get_message(message.as_mut_ptr().cast(), std::ptr::null_mut(), 0, 0) } > 0 {}
    });
}

unsafe extern "system" fn on_event(_hook: Handle, event: u32, window: Handle, object: i32, _child: i32, _thread: u32, _time: u32)
{
    if object != OBJID_WINDOW || window.is_null()
    {
        return;
    }
    let kind = match event
    {
        EVENT_SYSTEM_FOREGROUND => FocusKind::Foreground,
        EVENT_SYSTEM_MINIMIZESTART => FocusKind::Minimized,
        EVENT_SYSTEM_MINIMIZEEND => FocusKind::Restored,
        _ => return,
    };
    let mut pid = 0u32;
    // SAFETY: `window` is the handle Windows passed with the event, and `pid` is storage we own.
    unsafe { window_program_id(window, &mut pid) };
    if pid != 0
    {
        observe(kind, pid);
    }
}
