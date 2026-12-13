/// Minimal, dependency-free FFI to `kernel32` for process liveness and the
/// creation-time fingerprint used to detect PID reuse. Declared inline rather
/// than pulling in the `windows`/`winapi` crates, matching this project's
/// deliberately small dependency set.
#[cfg(windows)]
mod winproc
{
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

    type GetProgramTimesFn = unsafe extern "system" fn(
        Handle,
        *mut Filetime,
        *mut Filetime,
        *mut Filetime,
        *mut Filetime,
    ) -> Bool;

    pub(super) fn program_start_ticks(pid: u32) -> Option<u64>
    {
        // SAFETY: FFI call taking a plain PID; returns a null handle on failure.
        let handle = unsafe { open_program_handle(PROGRAM_QUERY_LIMITED_INFORMATION, Bool(0), Dword(pid)) };
        if handle.is_null()
        {
            return None;
        }
        let ticks = creation_ticks(handle);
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
            let length = entry.exe_file.iter().position(|unit| *unit == 0).unwrap_or(entry.exe_file.len());
            programs.push((String::from_utf16_lossy(&entry.exe_file[..length]), entry.program_id));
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
        let length = (size.0 as usize).min(buffer.len());
        return Some(std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length])));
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

    pub(super) fn current_program_start_ticks() -> Option<u64>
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
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn ensure_gta_install_rejects_directory_without_executable()
    {
        let root = temporary_root("ensure_gta_missing");
        let err = ensure_gta_install(&root).unwrap_err().to_string();
        assert!(err.contains("does not look like a supported game install"));
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }


    #[test]
    fn ensure_gta_install_accepts_either_executable_name()
    {
        for exe in ensure_gta_install_accepts_either_executable_name_cases()
        {
            let root = temporary_root(&format!("ensure_gta_{exe}"));
            fs::write(root.join(exe), b"")
                .expect("the test fixture is created before this assertion reads it");
            assert!(ensure_gta_install(&root).is_ok());
            fs::remove_dir_all(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
    }


    /// Cases for `ensure_gta_install_accepts_either_executable_name`, declared apart from the logic that reads them.
    fn ensure_gta_install_accepts_either_executable_name_cases() -> Vec<&'static str>
    {
        return vec!["gta_sa.exe", "gta-sa.exe"];
    }
    #[test]
    fn resolves_variant_executable_and_rejects_unknown_variant()
    {
        let root = temporary_root("variant_exec");
        let game = root.join("GTAIV");
        fs::create_dir_all(game.join("update")).expect("create fixture");
        fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        fs::write(game.join("EFLC.exe"), b"exe").expect("write fixture");
        fs::write(game.join("PlayGTAIV.exe"), b"exe").expect("write fixture");
        let install = crate::game::discover_install_at(&root).expect("GTA IV is detected");
        assert!(install.variants.iter().any(|variant| variant.id == "eflc"));

        let default = game_executable_path_for_variant(&root, None)
            .expect("default variant resolves")
            .expect("default executable exists");
        assert_eq!(default.file_name().and_then(OsStr::to_str), Some("GTAIV.exe"));
        let eflc = game_executable_path_for_variant(&root, Some("eflc"))
            .expect("eflc resolves")
            .expect("eflc executable exists");
        assert_eq!(eflc.file_name().and_then(OsStr::to_str), Some("EFLC.exe"));
        let err = game_executable_path_for_variant(&root, Some("bogus"))
            .expect_err("unknown variant is refused")
            .to_string();
        assert!(err.contains("known:"));

        let launcher = game_executable_path_for_launch(&root, Some("eflc"), Some("PlayGTAIV.exe"))
            .expect("launcher resolves")
            .expect("launcher exists");
        assert_eq!(launcher.file_name().and_then(OsStr::to_str), Some("PlayGTAIV.exe"));
        let missing = game_executable_path_for_launch(&root, None, Some("Nope.exe"))
            .expect_err("missing launcher is refused")
            .to_string();
        assert!(missing.contains("was not found"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn temporary_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
        fs::create_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
        return root;
    }
}
