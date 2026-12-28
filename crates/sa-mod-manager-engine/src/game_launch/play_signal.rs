//! How the manager's window has the game started by the launcher that Steam ran,
//! without closing for it. The launcher waits on an event of Windows that has its
//! process id in the name, and drops the event as soon as it starts the game.

/// The launcher waits for Play to be pressed. Always false off Windows.
#[must_use]
pub fn is_play_awaited(launcher: u32) -> bool
{
    #[cfg(windows)]
    return self::windows_event::open(launcher).is_some();
    #[cfg(not(windows))]
    return {
        let _ = launcher;
        false
    };
}

/// Have the launcher start the game, and let the game take the screen from the
/// window that asks. False when no launcher waits for it.
#[must_use]
pub fn ask_launcher_to_play(launcher: u32) -> bool
{
    #[cfg(windows)]
    return self::windows_event::open(launcher).is_some_and(|event| return event.set());
    #[cfg(not(windows))]
    return {
        let _ = launcher;
        false
    };
}

#[cfg(windows)]
mod windows_event
{
    use std::os::raw::c_void;

    type Handle = *mut c_void;

    const EVENT_MODIFY_STATE: u32 = 0x0002;
    const ANY_PROCESS: u32 = u32::MAX;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        #[link_name = "OpenEventW"]
        fn open_event(access: u32, is_inherited: i32, name: *const u16) -> Handle;
        #[link_name = "SetEvent"]
        fn set_event(event: Handle) -> i32;
        #[link_name = "CloseHandle"]
        fn close_handle(handle: Handle) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        #[link_name = "AllowSetForegroundWindow"]
        fn allow_set_foreground_window(program_id: u32) -> i32;
    }

    pub(super) struct Event(Handle);

    /// The event of this launcher. The launcher has the same words in its
    /// `play_signal`; it cannot import them.
    pub(super) fn open(launcher: u32) -> Option<Event>
    {
        let name = format!("Local\\sa-mod-manager-play-{launcher}");
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the name ends with a null and outlives the call; a refused handle is null.
        let event = unsafe { open_event(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
        return (!event.is_null()).then_some(Event(event));
    }

    impl Event
    {
        pub(super) fn set(&self) -> bool
        {
            // SAFETY: a plain request with an open handle. Windows gives the screen to
            // a program that starts in the background only when the one in front allows it.
            return unsafe {
                allow_set_foreground_window(ANY_PROCESS);
                set_event(self.0) != 0
            };
        }
    }

    impl Drop for Event
    {
        fn drop(&mut self)
        {
            // SAFETY: the handle was opened for this owner and is closed once.
            unsafe { close_handle(self.0) };
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn nobody_is_asked_where_no_launcher_waits()
    {
        // No process has this id: Windows counts them in fours.
        const NO_PROCESS: u32 = 4_000_000_001;
        assert!(!is_play_awaited(NO_PROCESS));
        assert!(!ask_launcher_to_play(NO_PROCESS));
    }

    /// PowerShell waits here as the launcher does, on the name that the launcher's
    /// own tests signal.
    #[cfg(windows)]
    #[test]
    fn a_launcher_that_waits_is_asked_once()
    {
        use std::io::{BufRead, BufReader};
        let script = "$wait = [Threading.EventWaitHandle]::new($false, 'AutoReset', \"Local\\sa-mod-manager-play-$PID\"); \
                      'ready'; $was_asked = $wait.WaitOne(20000); $wait.Dispose(); $was_asked; [Console]::In.ReadLine()";
        let mut launcher = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("start PowerShell");
        let mut lines = BufReader::new(launcher.stdout.take().expect("its output")).lines().map(|line| return line.expect("a line"));
        assert_eq!(lines.next().as_deref(), Some("ready"));
        assert!(is_play_awaited(launcher.id()));
        assert!(ask_launcher_to_play(launcher.id()));
        assert_eq!(lines.next().as_deref(), Some("True"), "it was asked");
        assert!(!is_play_awaited(launcher.id()), "it starts the game now");
        drop(launcher.stdin.take());
        launcher.wait().expect("PowerShell ends");
    }
}
