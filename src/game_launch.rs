use crate::prelude::*;

/// Launch with an explicit launcher preference (profile > CLI > config is
/// resolved by the caller). The launcher may be an absolute path or a name under
/// the install/game root, e.g. `PlayGTAIV.exe`.
/// One game launch: the install root, the variant and launcher to use, and the
/// arguments and environment to pass.
pub(crate) struct GameLaunch<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) variant: Option<&'a str>,
    pub(crate) launcher: Option<&'a str>,
    pub(crate) args: &'a [String],
    pub(crate) env: &'a BTreeMap<String, String>,
}

pub(crate) fn launch_game_executable_with_launcher(
    request: GameLaunch<'_>,
) -> Result<std::process::Child, AppError>
{
    let GameLaunch {
        game_root,
        variant,
        launcher,
        args,
        env,
    } = request;
    let executable = game_executable_path_for_launch(game_root, variant, launcher)?.ok_or_else(|| {
        AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        ))
    })?;
    let child = Command::new(&executable)
        .current_dir(game_root)
        .args(args)
        .envs(env)
        .spawn()?;
    return Ok(child);
}

/// Launch a user-configured external tool (MO2's "executables"): spawn it from
/// its own directory so relative resources resolve, and detach — unlike the
/// game, tools are not materialized, watched, or cleaned up.
pub(crate) fn launch_external_tool_from_arguments(
    path: &Path,
    args: &[String],
) -> Result<std::process::Child, AppError>
{
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "tool executable not found: {}",
            path.display()
        )));
    }
    let working_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let child = Command::new(path)
        .current_dir(working_dir)
        .args(args)
        .spawn()?;
    return Ok(child);
}

/// Guard destructive/state-creating operations against a wrong `game_root`.
///
/// Refuses to scaffold manager state or copy files into a directory that does
/// not look like a GTA San Andreas install (no `gta_sa.exe`/`gta-sa.exe`), so a
/// mistyped `--game <path>` or UI game-folder field cannot write into an
/// unrelated directory.
pub(crate) fn ensure_gta_install(game_root: &Path) -> Result<(), AppError>
{
    if crate::game::discover_install_at(game_root).is_some()
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "`{}` does not look like a supported game install (no GTA SA, GTA IV/EFLC, GTA V or Saints Row executable); point --game or the game folder at the real install",
        game_root.display()
    )));
}

pub(crate) fn game_executable_path(game_root: &Path) -> Option<PathBuf>
{
    return game_executable_path_for_variant(game_root, crate::settings::selected_variant())
        .ok()
        .flatten();
}

/// Resolve the executable to launch, honoring an explicit launcher preference.
/// A launcher name is searched under the install root first, then the selected
/// game root; an absolute path must exist as given.
pub(crate) fn game_executable_path_for_launch(
    game_root: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    if let Some(launcher) = launcher.map(str::trim).filter(|value| !value.is_empty())
    {
        let as_path = Path::new(launcher);
        if as_path.is_absolute()
        {
            if as_path.is_file()
            {
                return Ok(Some(as_path.to_path_buf()));
            }
            return Err(AppError::Usage(format!(
                "configured launcher does not exist: {}",
                as_path.display()
            )));
        }
        let mut roots = vec![game_root.to_path_buf()];
        if let Some(install) = crate::game::discover_install_at(game_root)
        {
            let install_root = PathBuf::from(&install.root);
            if install_root != game_root
            {
                roots.insert(0, install_root);
            }
        }
        for root in roots
        {
            let candidate = root.join(launcher);
            if candidate.is_file()
            {
                return Ok(Some(candidate));
            }
        }
        return Err(AppError::Usage(format!(
            "configured launcher `{launcher}` was not found under {}",
            game_root.display()
        )));
    }
    return game_executable_path_for_variant(game_root, variant);
}

/// Resolve the executable for a specific variant. When `variant` is given but
/// the install does not expose it, this is an error naming the available ids
/// rather than a silent fallback to a different executable.
pub(crate) fn game_executable_path_for_variant(
    game_root: &Path,
    variant: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    return game_executable_path_for_variant_impl(game_root, variant);
}

fn game_executable_path_for_variant_impl(
    game_root: &Path,
    variant: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    if let Some(install) = crate::game::discover_install_at(game_root)
    {
        let install_root = PathBuf::from(&install.root);
        let selected: Vec<&GameVariant> = match variant
        {
            Some(id) => {
                let matched: Vec<&GameVariant> = install
                    .variants
                    .iter()
                    .filter(|candidate| candidate.id == id)
                    .collect();
                if matched.is_empty()
                {
                    let available: Vec<&str> = install
                        .variants
                        .iter()
                        .map(|candidate| candidate.id.as_str())
                        .collect();
                    return Err(AppError::Usage(format!(
                        "variant `{id}` is not available for {} (known: {})",
                        install.display_name,
                        available.join(", ")
                    )));
                }
                matched
            }
            None => install.variants.iter().collect(),
        };
        if let Some(path) = first_existing_executable(&install_root, &selected)
        {
            return Ok(Some(path));
        }
        if variant.is_some()
        {
            return Err(AppError::Usage(format!(
                "variant `{}` has no executable under {}",
                variant.unwrap_or_default(),
                install_root.display()
            )));
        }
    }
    return Ok(first_executable_named(
        game_root,
        &["gta_sa.exe".to_string(), "gta-sa.exe".to_string()],
    ));
}

/// The first executable one of the candidate variants names under `root`.
fn first_existing_executable(
    root: &Path,
    candidates: &[&GameVariant],
) -> Option<PathBuf>
{
    for candidate in candidates
    {
        if let Some(path) = first_executable_named(root, &candidate.executables)
        {
            return Some(path);
        }
    }
    return None;
}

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

/// How long a launch that ended quickly is given for the game it handed off to
/// to appear: Steam restarts a game started outside it, and the Rockstar
/// launcher signs in before it starts the game.
#[cfg(not(test))]
const HANDOFF_GRACE: Duration = Duration::from_secs(45);
#[cfg(test)]
const HANDOFF_GRACE: Duration = Duration::from_secs(3);
/// A launched process that ends sooner than this may have handed the game off;
/// one that ran longer was the game session itself.
#[cfg(not(test))]
const QUICK_EXIT: Duration = Duration::from_secs(90);
#[cfg(test)]
const QUICK_EXIT: Duration = Duration::from_secs(2);
const HANDOFF_POLL: Duration = Duration::from_millis(500);

/// Return once no game program of this install runs. The process a launch
/// started is not always the game: a launcher (`PlayGTAIV.exe`,
/// `PlayGTAV.exe`) starts it and exits, and a game started outside Steam or
/// the Rockstar launcher has them restart it and exits. A run must not be
/// rolled back until the game it handed off to has closed too.
pub(crate) fn wait_for_handed_off_game(game_root: &Path, launched_for: Duration)
{
    let waiting = Instant::now();
    let mut seen = false;
    // unbounded-loop: allow: it waits for a game session the user ends; with no game running it stops after the grace period
    loop
    {
        let running = running_install_programs(game_root);
        if running.is_empty()
        {
            // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
            if seen || launched_for >= QUICK_EXIT || waiting.elapsed() >= HANDOFF_GRACE
            {
                return;
            }
        }
        else if !seen
        {
            seen = true;
            log_info!(
                "the launched process exited but the game runs on (process {}); cleaning up once it closes",
                running.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
            );
        }
        std::thread::sleep(HANDOFF_POLL);
    }
}

/// Process ids running one of this install's game executables (by name, then
/// confirmed by the image's full path, so a copy of the game elsewhere does not
/// count). Always empty off Windows.
pub(crate) fn running_install_programs(game_root: &Path) -> Vec<u32>
{
    #[cfg(windows)]
    {
        let names: Vec<String> = crate::constants::game_executable_names()
            .iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        let root = comparable_path(&game_root.canonicalize().unwrap_or_else(|_| game_root.to_path_buf()));
        return winproc::running_programs()
            .into_iter()
            .filter(|(name, _)| names.contains(&name.to_ascii_lowercase()))
            .filter_map(|(_, pid)| {
                let image = comparable_path(&winproc::program_image_path(pid)?);
                return image.starts_with(&format!("{root}\\")).then_some(pid);
            })
            .collect();
    }
    #[cfg(not(windows))]
    return {
        let _ = game_root;
        Vec::new()
    };
}

/// A path as text for prefix comparison: no verbatim prefix, backslashes,
/// lowercase, no trailing separator.
fn comparable_path(path: &Path) -> String
{
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix("\\\\?\\").unwrap_or(&text);
    return text.trim_end_matches('\\').to_ascii_lowercase();
}

/// How long a launch that ended quickly is given for the game it handed off to.
pub(crate) fn handoff_grace() -> Duration
{
    return HANDOFF_GRACE;
}

/// Whether a launched process that ran this long may have handed the game off
/// rather than been the game session itself.
pub(crate) fn is_ended_quickly(launched_for: Duration) -> bool
{
    return launched_for < QUICK_EXIT;
}

/// How long a launch must run to count as the game session itself.
#[cfg(test)]
pub(crate) fn quick_exit_window() -> Duration
{
    return QUICK_EXIT;
}

/// The first of `names` that exists under `root`.
fn first_executable_named(root: &Path, names: &[String]) -> Option<PathBuf>
{
    for name in names
    {
        let path = root.join(name);
        if path.exists()
        {
            return Some(path);
        }
    }
    return None;
}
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
