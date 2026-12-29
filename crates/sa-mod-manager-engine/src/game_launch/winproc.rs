use std::os::raw::c_void;

type Handle = *mut c_void;
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Bool(i32);

#[repr(transparent)]
#[derive(Clone, Copy, Default)]
struct Dword(u32);

// the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Filetime
{
    low_date_time: Dword,
    high_date_time: Dword,
}

// Enough access to read process timing; grantable for our own install
// processes without elevated rights (unlike PROCESS_QUERY_INFORMATION).
const PROGRAM_QUERY_LIMITED_INFORMATION: Dword = Dword(0x1000);

unsafe extern "system" {
    #[link_name = "OpenProcess"]
    fn open_program_handle(desired_access: Dword, inherit_handle: Bool, process_id: Dword) -> Handle;
    fn CloseHandle(object: Handle) -> Bool;
    #[link_name = "GetCurrentProcess"]
    fn current_program_handle() -> Handle;
    fn GetModuleHandleA(module_name: *const u8) -> Handle;
    fn GetProcAddress(module: Handle, proc_name: *const u8) -> *const c_void;
}

unsafe extern "system" {
    fn SetHandleInformation(object: Handle, mask: Dword, flags: Dword) -> Bool;
}

const INHERITED: Dword = Dword(1);

/// Do not let programs that are started from here inherit what this one prints to. They would hold on to
/// it, and whoever reads the words of a command would wait until they end. A program that is to print to
/// the same place still gets that when it is started.
pub(super) fn keep_own_output()
{
    use std::os::windows::io::AsRawHandle;
    for handle in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()]
    {
        // SAFETY: the handle is one of this program, or null, which is refused without harm.
        unsafe { SetHandleInformation(handle.cast(), INHERITED, Dword(0)) };
    }
}

type GetProgramTimesFn = unsafe extern "system" fn(
    Handle,
    *mut Filetime,
    *mut Filetime,
    *mut Filetime,
    *mut Filetime,
) -> Bool;

/// `GetExitCodeProcess`'s code for a process that has not exited.
const STILL_ACTIVE: u32 = 259;

unsafe extern "system" {
    #[link_name = "GetExitCodeProcess"]
    fn exit_code_of(program: Handle, exit_code: *mut u32) -> Bool;
}

/// The creation fingerprint of a running process; `None` once it has exited.
/// An exited process stays openable while anything holds a handle to it (its
/// console host, a launcher, the program that started it), so opening it is
/// no proof it runs: a lock or a build folder naming it read as live.
pub fn program_start_ticks(pid: u32) -> Option<u64>
{
    // SAFETY: FFI call taking a plain PID; returns a null handle on failure.
    let handle = unsafe { open_program_handle(PROGRAM_QUERY_LIMITED_INFORMATION, Bool(0), Dword(pid)) };
    if handle.is_null()
    {
        return None;
    }
    let mut code = 0u32;
    // SAFETY: `handle` is a valid process handle and `code` is storage we own.
    let has_exited = unsafe { exit_code_of(handle, &mut code) } != Bool(0) && code != STILL_ACTIVE;
    let ticks = if has_exited { None } else { creation_ticks(handle) };
    // SAFETY: `handle` came from the `OpenProcess` above and is closed once.
    unsafe { CloseHandle(handle) };
    return ticks;
}

type QueryImageNameFn = unsafe extern "system" fn(Handle, Dword, *mut u16, *mut Dword) -> Bool;

/// kernel32 `PROCESSENTRY32W`.
// the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
#[repr(C)]
struct ProgramEntry
{
    size: u32,
    usage: u32,
    program_id: u32,
    default_heap_id: usize,
    module_id: u32,
    threads: u32,
    parent_program_id: u32,
    priority_class_base: i32,
    flags: u32,
    exe_file: [u16; EXECUTABLE_PATH_CHARS],
}

/// The Win32 `MAX_PATH` character count, as PROCESSENTRY32W spells it.
const EXECUTABLE_PATH_CHARS: usize = 260;

const SNAPSHOT_PROGRAMS: Dword = Dword(0x2);

unsafe extern "system" {
    #[link_name = "CreateToolhelp32Snapshot"]
    fn create_snapshot(flags: Dword, program_id: Dword) -> Handle;
    #[link_name = "Process32FirstW"]
    fn first_program(snapshot: Handle, entry: *mut ProgramEntry) -> Bool;
    #[link_name = "Process32NextW"]
    fn next_program(snapshot: Handle, entry: *mut ProgramEntry) -> Bool;
}

/// `(image name, pid)` of every running process, from one Toolhelp
/// snapshot (milliseconds, where `tasklist` takes a second or more).
pub(super) fn running_programs() -> Vec<(String, u32)>
{
    // SAFETY: plain flags; returns INVALID_HANDLE_VALUE (-1) on failure.
    let snapshot = unsafe { create_snapshot(SNAPSHOT_PROGRAMS, Dword(0)) };
    if snapshot.is_null() || snapshot as isize == -1
    {
        return Vec::new();
    }
    let mut programs = Vec::new();
    let mut entry = ProgramEntry {
        size: std::mem::size_of::<ProgramEntry>() as u32,
        usage: 0,
        program_id: 0,
        default_heap_id: 0,
        module_id: 0,
        threads: 0,
        parent_program_id: 0,
        priority_class_base: 0,
        flags: 0,
        exe_file: [0; EXECUTABLE_PATH_CHARS],
    };
    // SAFETY: `snapshot` is a valid snapshot handle and `entry` is a
    // PROCESSENTRY32W with its size set, as the API requires.
    let mut more = unsafe { first_program(snapshot, &mut entry) } != Bool(0);
    while more
    {
        // The name runs to the first NUL, or fills the field when there is none.
        let name = entry.exe_file.split(|unit| *unit == 0).next().unwrap_or_default();
        programs.push((String::from_utf16_lossy(name), entry.program_id));
        // SAFETY: as above; the API overwrites `entry` with the next process.
        more = unsafe { next_program(snapshot, &mut entry) } != Bool(0);
    }
    // SAFETY: `snapshot` came from CreateToolhelp32Snapshot and is closed once.
    unsafe { CloseHandle(snapshot) };
    return programs;
}

const IMAGE_PATH_UNITS: usize = 32_768;
/// The full path of a running process's executable.
pub(super) fn program_image_path(pid: u32) -> Option<std::path::PathBuf>
{
    use std::os::windows::ffi::OsStringExt;
    // SAFETY: FFI call taking a plain PID; returns a null handle on failure.
    let handle = unsafe { open_program_handle(PROGRAM_QUERY_LIMITED_INFORMATION, Bool(0), Dword(pid)) };
    if handle.is_null()
    {
        return None;
    }
    let mut buffer = vec![0u16; IMAGE_PATH_UNITS];
    let mut size = Dword(IMAGE_PATH_UNITS as u32);
    // SAFETY: `handle` is a valid process handle, `buffer` holds `size` UTF-16 units and both out-pointers reference storage we own.
    let ok = unsafe {
        let query = query_image_name_fn()?;
        query(handle, Dword(0), buffer.as_mut_ptr(), &mut size)
    };
    // SAFETY: `handle` came from the `OpenProcess` above and is closed once.
    unsafe { CloseHandle(handle) };
    if ok == Bool(0)
    {
        return None;
    }
    buffer.truncate(size.0 as usize);
    return Some(std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer)));
}

fn query_image_name_fn() -> Option<QueryImageNameFn>
{
    // SAFETY: kernel32 is loaded in every normal Windows process; the symbol name is NUL-terminated.
    let module = unsafe { GetModuleHandleA(c"kernel32.dll".as_ptr().cast()) };
    if module.is_null()
    {
        return None;
    }
    // SAFETY: the lookup reads a static NUL-terminated symbol name and returns an opaque address.
    let proc = unsafe { GetProcAddress(module, c"QueryFullProcessImageNameW".as_ptr().cast()) };
    if proc.is_null()
    {
        return None;
    }
    // SAFETY: kernel32!QueryFullProcessImageNameW has the exact ABI represented by QueryImageNameFn.
    return Some(unsafe { std::mem::transmute::<*const c_void, QueryImageNameFn>(proc) });
}

pub fn current_program_start_ticks() -> Option<u64>
{
    // `GetCurrentProcess` returns a pseudo-handle that must NOT be closed.
    // SAFETY: the pseudo-handle is always valid for the current process.
    let handle = unsafe { current_program_handle() };
    return creation_ticks(handle);
}

fn get_program_times_fn() -> Option<GetProgramTimesFn>
{
    // SAFETY: kernel32 is loaded in every normal Windows process; the symbol name is NUL-terminated.
    let module = unsafe { GetModuleHandleA(c"kernel32.dll".as_ptr().cast()) };
    if module.is_null()
    {
        return None;
    }
    // SAFETY: the lookup reads a static NUL-terminated symbol name and returns an opaque address.
    let proc = unsafe { GetProcAddress(module, c"GetProcessTimes".as_ptr().cast()) };
    if proc.is_null()
    {
        return None;
    }
    // SAFETY: kernel32!GetProcessTimes has the exact ABI represented by GetProgramTimesFn.
    return Some(unsafe { std::mem::transmute::<*const c_void, GetProgramTimesFn>(proc) });
}

const FILETIME_LOW_WORD_BITS: u32 = 32;
fn creation_ticks(handle: Handle) -> Option<u64>
{
    let mut creation = Filetime::default();
    // SAFETY: `handle` is a valid process handle for the call's duration and
    // every out-pointer references distinct stack storage we own.
    let ok = unsafe {
        let get_program_times = get_program_times_fn()?;
        let mut exit = Filetime::default();
        let mut kernel = Filetime::default();
        let mut user = Filetime::default();
        // unsafe: allow FFI call uses a valid process handle and distinct out-pointers
        get_program_times(handle, &mut creation, &mut exit, &mut kernel, &mut user)
    };
    if ok == Bool(0)
    {
        return None;
    }
    return Some(
        (u64::from(creation.high_date_time.0) << FILETIME_LOW_WORD_BITS)
            | u64::from(creation.low_date_time.0),
    );
}

/// Access to wait on a process (`SYNCHRONIZE`) and to end one (`PROCESS_TERMINATE`).
const SYNCHRONIZE: Dword = Dword(0x0010_0000);
const PROGRAM_TERMINATE: Dword = Dword(0x0001);
const WAIT_FOREVER: Dword = Dword(u32::MAX);

unsafe extern "system" {
    #[link_name = "WaitForSingleObject"]
    fn wait_for_object(object: Handle, milliseconds: Dword) -> Dword;
    #[link_name = "TerminateProcess"]
    fn terminate_program_handle(program: Handle, exit_code: u32) -> Bool;
}

/// `(pid, parent pid)` of every running process, from one Toolhelp snapshot.
pub(super) fn running_program_parents() -> Vec<(u32, u32)>
{
    // SAFETY: plain flags; returns INVALID_HANDLE_VALUE (-1) on failure.
    let snapshot = unsafe { create_snapshot(SNAPSHOT_PROGRAMS, Dword(0)) };
    if snapshot.is_null() || snapshot as isize == -1
    {
        return Vec::new();
    }
    let mut programs = Vec::new();
    let mut entry = ProgramEntry {
        size: std::mem::size_of::<ProgramEntry>() as u32,
        usage: 0,
        program_id: 0,
        default_heap_id: 0,
        module_id: 0,
        threads: 0,
        parent_program_id: 0,
        priority_class_base: 0,
        flags: 0,
        exe_file: [0; EXECUTABLE_PATH_CHARS],
    };
    // SAFETY: `snapshot` is a valid snapshot handle and `entry` is a
    // PROCESSENTRY32W with its size set, as the API requires.
    let mut more = unsafe { first_program(snapshot, &mut entry) } != Bool(0);
    while more
    {
        programs.push((entry.program_id, entry.parent_program_id));
        // SAFETY: as above; the API overwrites `entry` with the next process.
        more = unsafe { next_program(snapshot, &mut entry) } != Bool(0);
    }
    // SAFETY: `snapshot` came from CreateToolhelp32Snapshot and is closed once.
    unsafe { CloseHandle(snapshot) };
    return programs;
}

/// Block until the process exits. `false` when it could not be opened (it
/// has already exited, or the id was never a process).
pub(super) fn wait_for_program_exit(pid: u32) -> bool
{
    // SAFETY: FFI call taking a plain PID; returns a null handle on failure.
    let handle = unsafe { open_program_handle(SYNCHRONIZE, Bool(0), Dword(pid)) };
    if handle.is_null()
    {
        return false;
    }
    // SAFETY: `handle` is a valid process handle opened with SYNCHRONIZE.
    unsafe { wait_for_object(handle, WAIT_FOREVER) };
    // SAFETY: `handle` came from the `OpenProcess` above and is closed once.
    unsafe { CloseHandle(handle) };
    return true;
}

/// End a process with exit code 1. `false` when it could not be opened or ended.
pub(super) fn terminate_program(pid: u32) -> bool
{
    // SAFETY: FFI call taking a plain PID; returns a null handle on failure.
    let handle = unsafe { open_program_handle(PROGRAM_TERMINATE, Bool(0), Dword(pid)) };
    if handle.is_null()
    {
        return false;
    }
    // SAFETY: `handle` is a valid process handle opened with PROCESS_TERMINATE.
    let ended = unsafe { terminate_program_handle(handle, 1) } != Bool(0);
    // SAFETY: `handle` came from the `OpenProcess` above and is closed once.
    unsafe { CloseHandle(handle) };
    return ended;
}

/// Access to read a process for a memory dump.
const PROGRAM_DUMP_ACCESS: Dword = Dword(0x0400 | 0x0010 | 0x0040);
/// The window that owns another (a dialog's parent); none for a main window.
const GW_OWNER: u32 = 4;
/// A message that does nothing, sent to see whether a window answers.
const WM_NULL: u32 = 0;
/// Return at once for a window Windows already judges hung.
const SMTO_ABORTIFHUNG: u32 = 0x0002;
/// Show a minimized window as large as it was.
const SW_RESTORE: i32 = 9;
/// How long a window has to answer.
const WINDOW_ANSWER_MS: u32 = 2000;

type WindowHandle = *mut c_void;
type EnumWindowsCallback = unsafe extern "system" fn(WindowHandle, isize) -> Bool;

#[link(name = "user32")]
unsafe extern "system" {
    #[link_name = "EnumWindows"]
    fn enum_windows(callback: EnumWindowsCallback, data: isize) -> Bool;
    #[link_name = "GetWindowThreadProcessId"]
    fn window_program_id(window: WindowHandle, program_id: *mut u32) -> u32;
    #[link_name = "IsWindowVisible"]
    fn is_window_visible(window: WindowHandle) -> Bool;
    #[link_name = "IsIconic"]
    fn is_window_minimized(window: WindowHandle) -> Bool;
    #[link_name = "SendMessageTimeoutW"]
    fn send_message_timeout(
        window: WindowHandle,
        message: u32,
        word: usize,
        long: isize,
        flags: u32,
        timeout_ms: u32,
        result: *mut usize,
    ) -> isize;
    #[link_name = "GetWindow"]
    fn related_window(window: WindowHandle, relation: u32) -> WindowHandle;
    #[link_name = "ShowWindowAsync"]
    fn show_window_async(window: WindowHandle, command: i32) -> Bool;
    #[link_name = "SetForegroundWindow"]
    fn set_foreground_window(window: WindowHandle) -> Bool;
}

#[link(name = "dbghelp")]
unsafe extern "system" {
    #[link_name = "MiniDumpWriteDump"]
    fn write_mini_dump(
        program: Handle,
        program_id: u32,
        file: Handle,
        dump_type: u32,
        exception: *const c_void,
        user_stream: *const c_void,
        callback: *const c_void,
    ) -> Bool;
}

/// What the window walk collects for one program.
struct WindowSurvey
{
    program_id: u32,
    visible: u32,
    hung: u32,
}

unsafe extern "system" fn survey_window(window: WindowHandle, data: isize) -> Bool
{
    // SAFETY: `data` is the address of the `WindowSurvey` `program_windows_hung` lends for this walk.
    let survey = unsafe { &mut *(data as *mut WindowSurvey) };
    let mut owner = 0u32;
    // SAFETY: `window` comes from EnumWindows and `owner` is storage we own.
    unsafe { window_program_id(window, &mut owner) };
    // SAFETY: plain window handle queries.
    let is_main = unsafe { is_window_visible(window) } != Bool(0) && unsafe { related_window(window, GW_OWNER) }.is_null();
    if owner == survey.program_id && is_main
    {
        survey.visible = survey.visible.saturating_add(1);
        // Ask the window to answer a message that does nothing, as Task
        // Manager does for "Not Responding": one that does not answer within
        // the timeout is stuck. (IsHungAppWindow only judges a window that
        // has a message waiting, so a frozen game with none read as fine.)
        let mut answer = 0usize;
        // SAFETY: a bounded call on a window handle EnumWindows gave; the answer is storage we own.
        let answered = unsafe {
            send_message_timeout(window, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, WINDOW_ANSWER_MS, &mut answer)
        };
        if answered == 0
        {
            survey.hung = survey.hung.saturating_add(1);
        }
    }
    return Bool(1);
}

/// Whether the program's main windows have stopped responding, as Windows
/// judges it for "(Not Responding)": `None` while it shows no main window.
pub(super) fn program_windows_hung(pid: u32) -> Option<bool>
{
    let mut survey = WindowSurvey { program_id: pid, visible: 0, hung: 0 };
    // SAFETY: the callback only reads windows and writes the survey, which outlives the walk.
    unsafe { enum_windows(survey_window, &mut survey as *mut WindowSurvey as isize) };
    if survey.visible == 0
    {
        return None;
    }
    return Some(survey.hung > 0);
}

/// What the walk over the windows collects of several programs.
struct MainWindows<'a>
{
    programs: &'a [u32],
    /// The uppermost one first.
    found: Vec<MainWindow>,
}

struct MainWindow
{
    handle: WindowHandle,
    is_minimized: bool,
}

unsafe extern "system" fn note_main_window(window: WindowHandle, data: isize) -> Bool
{
    // SAFETY: `data` is the address of the `MainWindows` that `main_windows` lends for this walk.
    let walk = unsafe { &mut *(data as *mut MainWindows<'_>) };
    let mut owner = 0u32;
    // SAFETY: `window` comes from EnumWindows and `owner` is storage we own.
    unsafe { window_program_id(window, &mut owner) };
    // SAFETY: plain window handle queries.
    let is_main = unsafe { is_window_visible(window) } != Bool(0) && unsafe { related_window(window, GW_OWNER) }.is_null();
    if is_main && walk.programs.contains(&owner)
    {
        // SAFETY: as above.
        walk.found.push(MainWindow { handle: window, is_minimized: unsafe { is_window_minimized(window) } != Bool(0) });
    }
    return Bool(1);
}

fn main_windows(programs: &[u32]) -> Vec<MainWindow>
{
    let mut walk = MainWindows { programs, found: Vec::new() };
    // SAFETY: the callback only reads windows and writes to `walk`, which outlives it.
    unsafe { enum_windows(note_main_window, &mut walk as *mut MainWindows<'_> as isize) };
    return walk.found;
}

/// Of each main window that these programs show, whether it is minimized.
pub(super) fn main_windows_minimized(programs: &[u32]) -> Vec<bool>
{
    return main_windows(programs).into_iter().map(|window| return window.is_minimized).collect();
}

/// Bring the main window of these programs before all others, a minimized one as large as it
/// was. Says whether they have one. Windows allows it to the program in front, so while the
/// user has just clicked in it.
pub(super) fn bring_to_front(programs: &[u32]) -> bool
{
    let windows = main_windows(programs);
    let Some(window) = windows.iter().find(|window| return window.is_minimized).or(windows.first()) else
    {
        return false;
    };
    if window.is_minimized
    {
        // SAFETY: asks the window's own program, and does not wait for it. A handle that is
        // gone meanwhile is refused.
        unsafe { show_window_async(window.handle, SW_RESTORE) };
    }
    // SAFETY: as above.
    unsafe { set_foreground_window(window.handle) };
    return true;
}

/// Write a memory dump of a running program: its threads, stacks, modules,
/// handles and data segments, enough to see what it is stuck on.
pub(super) fn write_program_dump(pid: u32, destination: &std::path::Path) -> Result<(), String>
{
    use std::os::windows::io::AsRawHandle;
    /// MiniDumpWithDataSegs | WithHandleData | WithUnloadedModules |
    /// WithIndirectlyReferencedMemory | WithFullMemoryInfo | WithThreadInfo.
    const DUMP_TYPE: u32 = 0x0001 | 0x0004 | 0x0020 | 0x0040 | 0x0800 | 0x1000;
    // SAFETY: FFI call taking a plain PID; returns a null handle on failure.
    let handle = unsafe { open_program_handle(PROGRAM_DUMP_ACCESS, Bool(0), Dword(pid)) };
    if handle.is_null()
    {
        return Err(format!("process {pid} could not be opened"));
    }
    /// A busy system or a just-started process can fail a dump briefly; retry
    /// with a short pause before reporting the dump as unavailable.
    const DUMP_ATTEMPTS: usize = 5;
    const DUMP_RETRY_MS: u64 = 50;
    let mut written = Err("MiniDumpWriteDump failed".to_string());
    // unbounded-loop: allow: bounded by DUMP_ATTEMPTS
    for attempt in 0..DUMP_ATTEMPTS
    {
        let file = match std::fs::File::create(destination)
        {
            Ok(file) => file,
            Err(err) => return Err(err.to_string()),
        };
        // SAFETY: `handle` is a process handle with read access, and the file handle stays open for the call.
        let ok = unsafe {
            write_mini_dump(handle, pid, file.as_raw_handle(), DUMP_TYPE, std::ptr::null(), std::ptr::null(), std::ptr::null())
        };
        if ok != Bool(0)
        {
            written = Ok(());
            break;
        }
        if attempt.saturating_add(1) < DUMP_ATTEMPTS
        {
            std::thread::sleep(std::time::Duration::from_millis(DUMP_RETRY_MS));
        }
    }
    // SAFETY: `handle` came from the `OpenProcess` above and is closed once.
    unsafe { CloseHandle(handle) };
    return written;
}
