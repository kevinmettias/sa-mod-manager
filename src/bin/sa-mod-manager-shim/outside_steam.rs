//! A program that does not count as the game. Steam follows the processes of a game
//! by who started whom, from this one on, and shows the game as running until the
//! last of them ends. The desktop shell stands as the parent of what starts here, so
//! the manager's window can stay open while the game runs, and after it.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use super::win32::{
    CloseHandle, CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, GetLastError, GetShellWindow, GetWindowThreadProcessId, Handle,
    InitializeProcThreadAttributeList, OpenProcess, ProcessInformation, StartupInfo, StartupInfoEx, UpdateProcThreadAttribute, CREATE_NO_WINDOW,
};

const PROCESS_CREATE_PROCESS: u32 = 0x0080;
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
const PROC_THREAD_ATTRIBUTE_PARENT_PROCESS: usize = 0x0002_0000;
/// A console of its own, in which a console program shows its text.
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// A handle that is closed when it is no longer needed.
pub(super) struct OwnedHandle(pub(super) Handle);

impl Drop for OwnedHandle
{
    fn drop(&mut self)
    {
        // SAFETY: the handle was opened for this owner and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// A program that was started outside of Steam's count.
pub(super) struct Outsider
{
    pub(super) process: OwnedHandle,
    pub(super) id: u32,
}

impl Outsider
{
    /// What it ended with, once it has.
    pub(super) fn exit_code(&self) -> Option<i32>
    {
        let mut code = 0;
        // SAFETY: the handle is open, and `code` is this function's own.
        let is_known = unsafe { GetExitCodeProcess(self.process.0, &mut code) } != 0;
        return is_known.then_some(code.cast_signed());
    }
}

/// Start the program with the desktop shell as its parent.
pub(super) fn start_outside_steam(program: &Path, arguments: &[&OsStr]) -> Result<Outsider, String>
{
    return start_outside_steam_with(program, arguments, CREATE_NO_WINDOW);
}

/// The same, in a console window of its own, for a program that shows its text there.
pub(super) fn start_outside_steam_in_console(program: &Path, arguments: &[&OsStr]) -> Result<Outsider, String>
{
    return start_outside_steam_with(program, arguments, CREATE_NEW_CONSOLE);
}

fn start_outside_steam_with(program: &Path, arguments: &[&OsStr], flags: u32) -> Result<Outsider, String>
{
    let shell = shell_process()?;
    let mut command = command_line(program.as_os_str(), arguments);
    let mut size = 0;
    // SAFETY: without a list the call only tells how large one is.
    unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
    // The list has pointers inside, so it stands on their boundary.
    let mut list = vec![0usize; size.div_ceil(size_of::<usize>()).max(1)];
    let list_at = list.as_mut_ptr().cast();
    // SAFETY: the list is as large as Windows asked for.
    if unsafe { InitializeProcThreadAttributeList(list_at, 1, 0, &mut size) } == 0
    {
        return Err(last_error("prepare the start"));
    }
    let mut parent = shell.0;
    let mut created = ProcessInformation::default();
    // SAFETY: `parent`, the list and the command outlive the call, and the list is
    // taken down once.
    let is_started = unsafe {
        let is_set = UpdateProcThreadAttribute(
            list_at,
            0,
            PROC_THREAD_ATTRIBUTE_PARENT_PROCESS,
            (&raw mut parent).cast(),
            size_of::<Handle>(),
            null_mut(),
            null_mut(),
        ) != 0;
        let startup = StartupInfoEx {
            info: StartupInfo { size: size_of::<StartupInfoEx>() as u32, ..StartupInfo::default() },
            attributes: list_at,
        };
        let is_started = is_set
            && CreateProcessW(
                null(),
                command.as_mut_ptr(),
                null_mut(),
                null_mut(),
                0,
                flags | EXTENDED_STARTUPINFO_PRESENT,
                null_mut(),
                null(),
                (&raw const startup).cast(),
                &mut created,
            ) != 0;
        let error = last_error("start it");
        DeleteProcThreadAttributeList(list_at);
        if is_started { Ok(()) } else { Err(error) }
    };
    is_started?;
    drop(OwnedHandle(created.thread));
    return Ok(Outsider { process: OwnedHandle(created.process), id: created.process_id });
}

/// The process of the desktop: there is none on a computer that runs another shell.
fn shell_process() -> Result<OwnedHandle, String>
{
    let mut id = 0;
    // SAFETY: plain questions; the window may be null, and `id` then stays 0.
    unsafe {
        let window = GetShellWindow();
        if !window.is_null()
        {
            GetWindowThreadProcessId(window, &mut id);
        }
    }
    if id == 0
    {
        return Err("there is no desktop shell".to_string());
    }
    // SAFETY: a plain question; a refused handle is null.
    let process = unsafe { OpenProcess(PROCESS_CREATE_PROCESS, 0, id) };
    if process.is_null()
    {
        return Err(last_error("ask the desktop shell"));
    }
    return Ok(OwnedHandle(process));
}

fn last_error(what: &str) -> String
{
    // SAFETY: a plain question.
    return format!("could not {what}, error {}", unsafe { GetLastError() });
}

/// The words as a program takes them apart again, with a null at the end.
fn command_line(program: &OsStr, arguments: &[&OsStr]) -> Vec<u16>
{
    let mut line = Vec::new();
    for word in std::iter::once(&program).chain(arguments)
    {
        if !line.is_empty()
        {
            line.push(u16::from(b' '));
        }
        push_quoted(&mut line, word);
    }
    line.push(0);
    return line;
}

/// A word, in quotes where it needs them. Backslashes count for themselves, except
/// before a quote.
fn push_quoted(line: &mut Vec<u16>, word: &OsStr)
{
    const QUOTE: u16 = b'"' as u16;
    const BACKSLASH: u16 = b'\\' as u16;
    let is_plain = |unit: u16| return !matches!(char::from_u32(u32::from(unit)), Some(' ' | '\t' | '"'));
    if !word.is_empty() && word.encode_wide().all(is_plain)
    {
        line.extend(word.encode_wide());
        return;
    }
    line.push(QUOTE);
    let mut backslashes = 0_usize;
    for unit in word.encode_wide()
    {
        if unit == QUOTE
        {
            // Those before it once more, and one for the quote itself.
            line.extend(std::iter::repeat_n(BACKSLASH, backslashes.saturating_add(1)));
        }
        backslashes = if unit == BACKSLASH { backslashes.saturating_add(1) } else { 0 };
        line.push(unit);
    }
    line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
    line.push(QUOTE);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn line(words: &[&str]) -> String
    {
        let words: Vec<&OsStr> = words.iter().map(OsStr::new).collect();
        let (program, arguments) = words.split_first().expect("a program");
        let mut line = command_line(program, arguments);
        assert_eq!(line.pop(), Some(0));
        return String::from_utf16(&line).expect("text");
    }

    #[test]
    fn words_are_quoted_so_that_a_program_reads_them_back()
    {
        assert_eq!(line(&["C:/a b/m.exe", "ui", "--game", r"F:\Games\Some Game"]), r#""C:/a b/m.exe" ui --game "F:\Games\Some Game""#);
        assert_eq!(line(&["m", r"C:\my games\"]), r#"m "C:\my games\\""#, "the last quote stays one");
        assert_eq!(line(&["m", r#"say "hi""#, ""]), r#"m "say \"hi\"" """#);
    }

    #[test]
    fn a_program_of_the_shell_is_no_child_of_this_one()
    {
        let folder = std::env::temp_dir().join(format!("sa-mod-manager-outsider-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("create the folder");
        let told = folder.join("parent.txt");
        let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
        let powershell = Path::new(&system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let ask = format!("(Get-CimInstance Win32_Process -Filter \"ProcessId=$PID\").ParentProcessId | Out-File -Encoding ascii '{}'; exit 7", told.display());
        let arguments = ["-NoProfile", "-Command", &ask].map(OsStr::new);

        let Ok(outsider) = start_outside_steam(&powershell, &arguments) else
        {
            eprintln!("skipped: no desktop shell runs here");
            return;
        };
        super::super::play_signal::wait_for_either(&[outsider.process.0]);

        assert_eq!(outsider.exit_code(), Some(7));
        let parent = std::fs::read_to_string(&told).expect("it told its parent");
        assert_ne!(parent.trim(), std::process::id().to_string());
        std::fs::remove_dir_all(&folder).expect("remove the folder");
    }
}
