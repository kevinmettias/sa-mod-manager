//! Whether a recorded process id still names the same live program, judged by its Windows creation-time fingerprint.

#[cfg(windows)]
use super::winproc;

/// Whether `pid` names a live program and, when the creation fingerprint taken
/// with the id was recorded, still that program. Windows gives a closed
/// program's id to programs it starts later, so an id alone can name an
/// unrelated program; every record that keeps a process id (the install and
/// run locks, a pending run) is judged here. It tells an install or run that
/// is genuinely still running from one whose process died part way. Off
/// Windows no fingerprint can be taken and it conservatively reports `false`.
pub(crate) fn is_program_running_as(pid: u32, start_ticks: Option<u64>) -> bool
{
    let Some(current) = program_start_ticks(pid) else {
        return false;
    };
    return start_ticks.is_none_or(|expected| expected == current);
}

/// A Windows creation-time fingerprint for `pid`, used to tell a live process
/// apart from a *different* process that later reused the same PID.
///
/// Returns `None` when the process cannot be opened (gone, or not ours to
/// query) and always `None` off Windows. This replaces spawning `tasklist`:
/// `OpenProcess` is cheaper, needs no output parsing, and cannot be fooled by a
/// PID's digits appearing in another column of a text table.
pub(crate) fn program_start_ticks(pid: u32) -> Option<u64>
{
    if pid == 0
    {
        return None;
    }
    #[cfg(windows)]
    {
        winproc::program_start_ticks(pid)
    }
    #[cfg(not(windows))]
    return {
        None;
    };
}

/// Creation-time fingerprint of the current process, recorded in the install
/// lock so a later PID reuse can be detected on recovery. `None` off Windows.
pub(crate) fn current_program_start_ticks() -> Option<u64>
{
    #[cfg(windows)]
    {
        winproc::current_program_start_ticks()
    }
    #[cfg(not(windows))]
    return {
        None;
    };
}

/// The file name of the program `pid` runs (`SR2_pc.exe`), while it runs.
/// `None` once it has exited, when it cannot be queried, and off Windows.
pub(crate) fn program_image_name(pid: u32) -> Option<String>
{
    #[cfg(windows)]
    {
        return winproc::program_image_path(pid)
            .and_then(|path| path.file_name().map(|name| name.to_string_lossy().to_string()));
    }
    #[cfg(not(windows))]
    return {
        let _ = pid;
        None
    };
}
