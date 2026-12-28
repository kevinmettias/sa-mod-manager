//! The Win32 types, constants, structures and kernel32/user32 imports the shim calls.


pub(super) type Hwnd = *mut std::ffi::c_void;

pub(super) type Handle = *mut std::ffi::c_void;

pub(super) const WM_INITDIALOG: u32 = 0x0110;

pub(super) const WM_COMMAND: u32 = 0x0111;

pub(super) const WM_CLOSE: u32 = 0x0010;

pub(super) const SM_CXSCREEN: i32 = 0;

pub(super) const SM_CYSCREEN: i32 = 1;

pub(super) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(super) const MB_OK: u32 = 0x0000_0000;

pub(super) const MB_ICONERROR: u32 = 0x0000_0010;

pub(super) const MB_SETFOREGROUND: u32 = 0x0001_0000;

pub(super) const MB_TOPMOST: u32 = 0x0004_0000;

pub(super) const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;

pub(super) const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: u32 = 9;

pub(super) const PROCESS_SET_QUOTA: u32 = 0x0100;

pub(super) const PROCESS_TERMINATE: u32 = 0x0001;

pub(super) const WS_POPUP: u32 = 0x8000_0000;

pub(super) const WS_CAPTION: u32 = 0x00C0_0000;

pub(super) const WS_SYSMENU: u32 = 0x0008_0000;

pub(super) const WS_CHILD: u32 = 0x4000_0000;

pub(super) const WS_VISIBLE: u32 = 0x1000_0000;

pub(super) const WS_TABSTOP: u32 = 0x0001_0000;

pub(super) const DS_MODALFRAME: u32 = 0x0000_0080;

pub(super) const SS_LEFT: u32 = 0x0000_0000;

pub(super) const BS_PUSHBUTTON: u32 = 0x0000_0000;

#[repr(C)]
pub(super) struct Rect
{
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

#[repr(C)]
pub(super) struct SystemTime
{
    pub(super) year: u16,
    pub(super) month: u16,
    /// Filled by `GetLocalTime`; the log has no use for it.
    pub(super) day_of_week: u16,
    pub(super) day: u16,
    pub(super) hour: u16,
    pub(super) minute: u16,
    pub(super) second: u16,
    pub(super) milliseconds: u16,
}

#[repr(C)]
pub(super) struct IoCounters
{
    pub(super) read_operation_count: u64,
    pub(super) write_operation_count: u64,
    pub(super) other_operation_count: u64,
    pub(super) read_transfer_count: u64,
    pub(super) write_transfer_count: u64,
    pub(super) other_transfer_count: u64,
}

#[repr(C)]
pub(super) struct JobBasicLimitInformation
{
    pub(super) per_process_user_time_limit: i64,
    pub(super) per_job_user_time_limit: i64,
    pub(super) limit_flags: u32,
    pub(super) minimum_working_set_size: usize,
    pub(super) maximum_working_set_size: usize,
    pub(super) active_process_limit: u32,
    pub(super) affinity: usize,
    pub(super) priority_class: u32,
    pub(super) scheduling_class: u32,
}

#[repr(C)]
pub(super) struct JobExtendedLimitInformation
{
    pub(super) basic_limit_information: JobBasicLimitInformation,
    pub(super) io_info: IoCounters,
    pub(super) process_memory_limit: usize,
    pub(super) job_memory_limit: usize,
    pub(super) peak_process_memory_used: usize,
    pub(super) peak_job_memory_used: usize,
}

/// `STARTUPINFOW`.
#[repr(C)]
pub(super) struct StartupInfo
{
    pub(super) size: u32,
    pub(super) reserved: *mut u16,
    pub(super) desktop: *mut u16,
    pub(super) title: *mut u16,
    pub(super) place_and_size: [u32; 7],
    pub(super) flags: u32,
    pub(super) show_window: u16,
    pub(super) reserved_length: u16,
    pub(super) reserved_bytes: *mut u8,
    pub(super) standard_handles: [Handle; 3],
}

impl Default for StartupInfo
{
    fn default() -> Self
    {
        let nothing = std::ptr::null_mut;
        return Self {
            size: 0,
            reserved: nothing(),
            desktop: nothing(),
            title: nothing(),
            place_and_size: [0; 7],
            flags: 0,
            show_window: 0,
            reserved_length: 0,
            reserved_bytes: std::ptr::null_mut(),
            standard_handles: [std::ptr::null_mut(); 3],
        };
    }
}

/// `STARTUPINFOEXW`.
#[repr(C)]
pub(super) struct StartupInfoEx
{
    pub(super) info: StartupInfo,
    pub(super) attributes: *mut std::ffi::c_void,
}

/// `PROCESS_INFORMATION`.
#[repr(C)]
pub(super) struct ProcessInformation
{
    pub(super) process: Handle,
    pub(super) thread: Handle,
    pub(super) process_id: u32,
    pub(super) thread_id: u32,
}

impl Default for ProcessInformation
{
    fn default() -> Self
    {
        return Self { process: std::ptr::null_mut(), thread: std::ptr::null_mut(), process_id: 0, thread_id: 0 };
    }
}

#[link(name = "kernel32")]
unsafe extern "system"
{
    pub(super) fn GetModuleHandleW(name: *const u16) -> Handle;
    pub(super) fn CreateJobObjectW(attributes: *mut std::ffi::c_void, name: *const u16) -> Handle;
    pub(super) fn SetInformationJobObject(
        job: Handle,
        info_class: u32,
        info: *mut std::ffi::c_void,
        length: u32,
    ) -> i32;
    pub(super) fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    pub(super) fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
    pub(super) fn CloseHandle(handle: Handle) -> i32;
    pub(super) fn GetLastError() -> u32;
    pub(super) fn GetLocalTime(time: *mut SystemTime);
    pub(super) fn CreateEventW(attributes: *mut std::ffi::c_void, stays_set: i32, is_set: i32, name: *const u16) -> Handle;
    pub(super) fn WaitForMultipleObjects(count: u32, handles: *const Handle, wait_for_all: i32, milliseconds: u32) -> u32;
    pub(super) fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    pub(super) fn InitializeProcThreadAttributeList(list: *mut std::ffi::c_void, count: u32, flags: u32, size: *mut usize) -> i32;
    pub(super) fn UpdateProcThreadAttribute(
        list: *mut std::ffi::c_void,
        flags: u32,
        attribute: usize,
        value: *mut std::ffi::c_void,
        size: usize,
        previous: *mut std::ffi::c_void,
        returned_size: *mut usize,
    ) -> i32;
    pub(super) fn DeleteProcThreadAttributeList(list: *mut std::ffi::c_void);
    pub(super) fn CreateProcessW(
        program: *const u16,
        command: *mut u16,
        process_attributes: *mut std::ffi::c_void,
        thread_attributes: *mut std::ffi::c_void,
        inherits_handles: i32,
        flags: u32,
        environment: *mut std::ffi::c_void,
        folder: *const u16,
        startup: *const StartupInfo,
        created: *mut ProcessInformation,
    ) -> i32;
}

#[link(name = "user32")]
unsafe extern "system"
{
    pub(super) fn DialogBoxIndirectParamW(
        instance: Handle,
        template: *const std::ffi::c_void,
        parent: Hwnd,
        procedure: Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>,
        parameter: isize,
    ) -> isize;
    pub(super) fn EndDialog(dialog: Hwnd, result: isize) -> i32;
    pub(super) fn GetDlgItem(dialog: Hwnd, id: i32) -> Hwnd;
    pub(super) fn EnableWindow(window: Hwnd, enable: i32) -> i32;
    pub(super) fn GetWindowRect(window: Hwnd, rect: *mut Rect) -> i32;
    pub(super) fn SetWindowPos(
        window: Hwnd,
        after: Hwnd,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    pub(super) fn GetSystemMetrics(index: i32) -> i32;
    pub(super) fn GetShellWindow() -> Hwnd;
    pub(super) fn GetWindowThreadProcessId(window: Hwnd, process_id: *mut u32) -> u32;
    pub(super) fn MessageBoxW(
        parent: Hwnd,
        text: *const u16,
        caption: *const u16,
        buttons: u32,
    ) -> i32;
}
