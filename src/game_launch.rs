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

/// Best-effort check for whether a process id is currently alive.
///
/// Used to tell an install that is genuinely still running from one whose
/// process died mid-transaction (leaving an interrupted install to recover).
/// Non-Windows targets conservatively report `false`.
pub(crate) fn is_child_program_running(pid: u32) -> bool
{
    if pid == 0
    {
        return false;
    }
    return program_start_ticks(pid).is_some();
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

    fn creation_ticks(handle: Handle) -> Option<u64>
    {
        let get_program_times = get_program_times_fn()?;
        let mut creation = Filetime::default();
        let mut exit = Filetime::default();
        let mut kernel = Filetime::default();
        let mut user = Filetime::default();
        // SAFETY: `handle` is a valid process handle for the call's duration and
        // every out-pointer references distinct stack storage we own.
        let ok = unsafe {
            // unsafe: allow FFI call uses a valid process handle and distinct out-pointers
            get_program_times(handle, &mut creation, &mut exit, &mut kernel, &mut user)
        };
        if ok == Bool(0)
        {
            return None;
        }
        const FILETIME_LOW_WORD_BITS: u32 = 32;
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
        for exe in ["gta_sa.exe", "gta-sa.exe"]
        {
            let root = temporary_root(&format!("ensure_gta_{exe}"));
            fs::write(root.join(exe), b"")
                .expect("the test fixture is created before this assertion reads it");
            assert!(ensure_gta_install(&root).is_ok());
            fs::remove_dir_all(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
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
