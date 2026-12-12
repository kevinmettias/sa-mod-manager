#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main()
{
    eprintln!("the Steam launch shim is Windows-only");
    std::process::exit(1);
}

#[cfg(windows)]
fn main()
{
    std::process::exit(shim::run());
}

#[cfg(windows)]
mod shim
{
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use std::ptr::{null, null_mut};

    type Hwnd = *mut std::ffi::c_void;
    type Handle = *mut std::ffi::c_void;

    const WM_INITDIALOG: u32 = 0x0110;
    const WM_COMMAND: u32 = 0x0111;
    const WM_CLOSE: u32 = 0x0010;
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONERROR: u32 = 0x0000_0010;
    const MB_SETFOREGROUND: u32 = 0x0001_0000;
    const MB_TOPMOST: u32 = 0x0004_0000;
    /// What `sa-mod-manager ui --steam-prompt` exits with when its Play was
    /// used: launch the active profile. Equal to the manager's
    /// `STEAM_PROMPT_PLAY_EXIT_CODE`.
    const PLAY_ACTIVE_PROFILE_EXIT_CODE: i32 = 0x5341;
    /// The launch log is rotated to `.old` past this size.
    const LOG_ROTATE_BYTES: u64 = 512 * 1024;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: u32 = 9;
    const PROCESS_SET_QUOTA: u32 = 0x0100;
    const PROCESS_TERMINATE: u32 = 0x0001;

    const BUTTON_NO_MODS: i32 = 100;
    const BUTTON_MANAGER: i32 = 101;
    const BUTTON_LAST: i32 = 102;

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_TABSTOP: u32 = 0x0001_0000;
    const DS_MODALFRAME: u32 = 0x0000_0080;
    const SS_LEFT: u32 = 0x0000_0000;
    const BS_PUSHBUTTON: u32 = 0x0000_0000;

    #[repr(C)]
    struct Rect
    {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct SystemTime
    {
        year: u16,
        month: u16,
        /// Filled by `GetLocalTime`; the log has no use for it.
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[repr(C)]
    struct IoCounters
    {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    struct JobBasicLimitInformation
    {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    struct JobExtendedLimitInformation
    {
        basic_limit_information: JobBasicLimitInformation,
        io_info: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn CreateJobObjectW(attributes: *mut std::ffi::c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(
            job: Handle,
            info_class: u32,
            info: *mut std::ffi::c_void,
            length: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetLastError() -> u32;
        fn GetLocalTime(time: *mut SystemTime);
    }

    #[link(name = "user32")]
    unsafe extern "system"
    {
        fn DialogBoxIndirectParamW(
            instance: Handle,
            template: *const std::ffi::c_void,
            parent: Hwnd,
            procedure: Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>,
            parameter: isize,
        ) -> isize;
        fn EndDialog(dialog: Hwnd, result: isize) -> i32;
        fn GetDlgItem(dialog: Hwnd, id: i32) -> Hwnd;
        fn EnableWindow(window: Hwnd, enable: i32) -> i32;
        fn GetWindowRect(window: Hwnd, rect: *mut Rect) -> i32;
        fn SetWindowPos(
            window: Hwnd,
            after: Hwnd,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn MessageBoxW(
            parent: Hwnd,
            text: *const u16,
            caption: *const u16,
            buttons: u32,
        ) -> i32;
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Choice
    {
        NoMods,
        Manager,
        LastProfile,
    }

    struct Configuration
    {
        game_root: PathBuf,
        manager: PathBuf,
        display_name: String,
        command: Vec<String>,
        choice: Option<Choice>,
        dry_run: bool,
    }

    struct DialogState
    {
        has_profile: bool,
    }

    pub(super) fn run() -> i32
    {
        let configuration = match parse_configuration(std::env::args().skip(1).collect())
        {
            Ok(configuration) => configuration,
            Err(error) => return fail(&error),
        };
        let resolved = match resolve_command(&configuration)
        {
            Ok(resolved) => resolved,
            Err(error) => return fail(&error),
        };
        let active_profile = read_active_profile(&configuration.game_root);
        let active_profile_label = active_profile
            .as_deref()
            .map(|profile| profile_display_name(&configuration.game_root, profile));
        if configuration.dry_run
        {
            print_plan(&configuration, &resolved, active_profile.as_deref());
            return 0;
        }
        // Steam counts this process and everything it starts as the game; the
        // log shows which process ran when, for a session Steam did not end.
        append_log(&format!(
            "started for {} with `{}`",
            configuration.game_root.display(),
            configuration.command.join(" ")
        ));
        let choice = match configuration.choice
        {
            Some(choice) => choice,
            None =>
            {
                match show_dialog(
                    &configuration.display_name,
                    active_profile_label.as_deref(),
                    has_pending_journal(&configuration.game_root),
                )
                {
                    Some(choice) => choice,
                    None =>
                    {
                        append_log("the dialog was closed; nothing launched");
                        return 0;
                    }
                }
            }
        };
        append_log(&format!("choice: {choice:?}"));
        let code = match choice
        {
            Choice::NoMods => run_vanilla(&configuration, &resolved),
            Choice::Manager => run_manager(&configuration),
            Choice::LastProfile if active_profile.is_none() => run_manager(&configuration),
            Choice::LastProfile => run_last_profile(&configuration),
        };
        append_log(&format!("exiting with {code}"));
        return code;
    }

    fn parse_configuration(arguments: Vec<String>) -> Result<Configuration, String>
    {
        let mut game_root: Option<PathBuf> = None;
        let mut manager: Option<PathBuf> = None;
        let mut display_name: Option<String> = None;
        let mut choice: Option<Choice> = None;
        let mut dry_run = false;
        let mut command: Vec<String> = Vec::new();
        let mut after_separator = false;
        let mut index = 0;
        while index < arguments.len()
        {
            let argument = &arguments[index];
            if after_separator
            {
                command.push(argument.clone());
                index += 1;
                continue;
            }
            match argument.as_str()
            {
                "--" =>
                {
                    after_separator = true;
                    index += 1;
                }
                "--game" =>
                {
                    index += 1;
                    game_root = Some(PathBuf::from(
                        arguments.get(index).ok_or("--game needs a path")?,
                    ));
                    index += 1;
                }
                "--manager" =>
                {
                    index += 1;
                    manager = Some(PathBuf::from(
                        arguments.get(index).ok_or("--manager needs a path")?,
                    ));
                    index += 1;
                }
                "--name" =>
                {
                    index += 1;
                    display_name =
                        Some(arguments.get(index).ok_or("--name needs text")?.clone());
                    index += 1;
                }
                "--choice" =>
                {
                    index += 1;
                    choice = Some(parse_choice(
                        arguments.get(index).ok_or("--choice needs a value")?,
                    )?);
                    index += 1;
                }
                "--dry-run" =>
                {
                    dry_run = true;
                    index += 1;
                }
                other =>
                {
                    return Err(format!("unexpected shim argument `{other}`"));
                }
            }
        }
        if command.is_empty()
        {
            return Err("no game command was supplied after `--`".to_string());
        }
        let executable = PathBuf::from(&command[0]);
        let derived_root = executable
            .parent()
            .map(Path::to_path_buf)
            .ok_or("the game command has no parent folder")?;
        let game_root = game_root.unwrap_or(derived_root);
        let manager = match manager
        {
            Some(manager) => manager,
            None =>
            {
                let current = std::env::current_exe()
                    .map_err(|error| format!("find the running shim: {error}"))?;
                current
                    .parent()
                    .map(|parent| parent.join("sa-mod-manager.exe"))
                    .ok_or("the shim has no parent folder")?
            }
        };
        let display = display_name.unwrap_or_else(|| {
            game_root
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "game".to_string())
        });
        return Ok(Configuration {
            game_root,
            manager,
            display_name: display,
            command,
            choice,
            dry_run,
        });
    }

    fn parse_choice(value: &str) -> Result<Choice, String>
    {
        return match value
        {
            "no-mods" | "vanilla" => Ok(Choice::NoMods),
            "manager" => Ok(Choice::Manager),
            "last" | "last-profile" => Ok(Choice::LastProfile),
            other => Err(format!("unknown shim choice `{other}`")),
        };
    }

    struct ResolvedCommand
    {
        executable: PathBuf,
        arguments: Vec<String>,
    }

    fn resolve_command(configuration: &Configuration) -> Result<ResolvedCommand, String>
    {
        let root = configuration
            .game_root
            .canonicalize()
            .map_err(|error| {
                format!(
                    "resolve game root {}: {error}",
                    configuration.game_root.display()
                )
            })?;
        let mut executable: Option<PathBuf> = None;
        let mut consumed = 0;
        for end in 1..=configuration.command.len()
        {
            let candidate = configuration.command[..end].join(" ");
            let mut path = PathBuf::from(&candidate);
            if !path.is_file()
            {
                // Steam may pass a path relative to the game folder even when
                // the shim inherited a different working directory.
                let rooted = configuration.game_root.join(&candidate);
                if rooted.is_file()
                {
                    path = rooted;
                }
            }
            if path.is_file()
            {
                executable = Some(path);
                consumed = end;
                break;
            }
        }
        let executable = executable.ok_or_else(|| {
            format!(
                "the Steam command executable was not found: {}",
                configuration.command[0]
            )
        })?;
        let canonical = executable.canonicalize().map_err(|error| {
            format!("resolve game executable {}: {error}", executable.display())
        })?;
        if !canonical.starts_with(&root)
        {
            return Err(format!(
                "refusing to launch {} outside the game root {}",
                canonical.display(),
                root.display()
            ));
        }
        if !configuration.manager.is_file()
        {
            return Err(format!(
                "mod manager not found: {}",
                configuration.manager.display()
            ));
        }
        return Ok(ResolvedCommand {
            executable: canonical,
            arguments: configuration.command[consumed..].to_vec(),
        });
    }

    /// Whether a native run is still applied to the game folder. Journals of
    /// finished runs and of permanent installs stay until gc, so their mere
    /// presence says nothing; the manager's deploy history records each run as
    /// `prepared` and, when cleaned up, `rolled-back`. A run whose last event is
    /// `prepared` and whose journal still exists is still applied.
    fn has_pending_journal(root: &Path) -> bool
    {
        let history = root.join(".sa-mod-manager").join("deploy-history.jsonl");
        let Ok(text) = std::fs::read_to_string(history) else {
            return false;
        };
        let mut last_kind: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for line in text.lines()
        {
            let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            let (Some(kind), Some(journal)) = (
                event.get("kind").and_then(serde_json::Value::as_str),
                event.get("journal").and_then(serde_json::Value::as_str),
            ) else {
                continue;
            };
            // Paired by transaction id, the journal's file name, as the
            // manager pairs them: a cleanup records the journal as it was
            // given (relative to the game folder, another spelling), which
            // the run's absolute path does not match.
            let name = journal.rsplit(['/', '\\']).next().unwrap_or(journal);
            let transaction = name.strip_suffix(".journal").unwrap_or(name);
            last_kind.insert(transaction.to_ascii_lowercase(), kind.to_string());
        }
        let journals = root.join(".sa-mod-manager").join("journals");
        return last_kind.iter().any(|(transaction, kind)| {
            let journal = journals.join(format!("{transaction}.journal"));
            return kind == "prepared" && journal.is_file();
        });
    }

    fn read_active_profile(root: &Path) -> Option<String>
    {
        let path = root.join(".sa-mod-manager").join("active-profile");
        let text = std::fs::read_to_string(path).ok()?;
        let name = text.trim();
        if name.is_empty()
        {
            return None;
        }
        return Some(name.to_string());
    }

    /// The active profile's owner-facing title, or its id when it has none.
    ///
    /// The dialog and the manager UI show the same name; the id stays the
    /// stable key on disk and in `active-profile`.
    fn profile_display_name(root: &Path, profile: &str) -> String
    {
        let Some(file) = Path::new(profile).file_name().and_then(OsStr::to_str)
        else
        {
            return profile.to_string();
        };
        let path = root
            .join(".sa-mod-manager")
            .join("profiles")
            .join(format!("{file}.json"));
        let Some(text) = std::fs::read_to_string(path).ok()
        else
        {
            return profile.to_string();
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        else
        {
            return profile.to_string();
        };
        return value
            .get("display_name")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| profile.to_string());
    }

    fn print_plan(
        configuration: &Configuration,
        resolved: &ResolvedCommand,
        profile: Option<&str>,
    )
    {
        let choice = match configuration.choice
        {
            Some(Choice::NoMods) => "no-mods",
            Some(Choice::Manager) => "manager",
            Some(Choice::LastProfile) => "last",
            None => "prompt",
        };
        println!("choice: {choice}");
        println!("game-root: {}", configuration.game_root.display());
        println!("executable: {}", resolved.executable.display());
        println!("arguments: {}", resolved.arguments.join(" "));
        println!("manager: {}", configuration.manager.display());
        println!("profile: {}", profile.unwrap_or(""));
    }

    fn run_vanilla(configuration: &Configuration, resolved: &ResolvedCommand) -> i32
    {
        let _job = JobGuard::new().ok();
        let mut command = Command::new(&resolved.executable);
        command
            .args(&resolved.arguments)
            .current_dir(&configuration.game_root);
        let mut child = match command.spawn()
        {
            Ok(child) => child,
            Err(error) => {
                return fail(&format!(
                    "could not start {}: {error}",
                    resolved.executable.display()
                ));
            }
        };
        if let Some(job) = _job.as_ref()
        {
            job.assign(child.id());
        }
        append_log(&format!("game started as process {}", child.id()));
        let started = std::time::Instant::now();
        return match child.wait()
        {
            Ok(status) =>
            {
                let code = status.code().unwrap_or(1);
                append_log(&format!(
                    "game exited with {code} after {}s",
                    started.elapsed().as_secs()
                ));
                code
            }
            Err(error) =>
            {
                fail(&format!("the game process could not be waited for: {error}"))
            }
        };
    }

    /// How the manager window the prompt opened was closed.
    #[derive(Debug, PartialEq, Eq)]
    enum WindowClosed
    {
        /// Closed with nothing to launch.
        Done,
        /// Its Play made a profile active: launch it.
        Play,
    }

    /// Open the manager window to choose what to play, then launch the active
    /// profile exactly as "Last profile" does if its Play was used. Steam
    /// counts every process this prompt starts as the game: a game started
    /// from the window itself left Steam showing the game as running until the
    /// window closed, and Steam's Stop on that window never finished.
    fn run_manager(configuration: &Configuration) -> i32
    {
        return match open_manager_window(configuration)
        {
            Ok(WindowClosed::Play) => run_last_profile(configuration),
            Ok(WindowClosed::Done) => 0,
            Err(message) => fail(&message),
        };
    }

    /// Run `ui --steam-prompt` and wait for the window to close. It runs
    /// outside the kill-on-close job, so a tool started from it outlives it.
    fn open_manager_window(configuration: &Configuration) -> Result<WindowClosed, String>
    {
        let mut command = Command::new(&configuration.manager);
        command
            .arg("ui")
            .arg("--game")
            .arg(&configuration.game_root)
            .arg("--steam-prompt")
            .creation_flags(CREATE_NO_WINDOW);
        let mut child = command
            .spawn()
            .map_err(|error| format!("could not open the mod manager: {error}"))?;
        append_log(&format!("manager window opened as process {}", child.id()));
        let started = std::time::Instant::now();
        let status = child
            .wait()
            .map_err(|error| format!("the mod manager window could not be waited for: {error}"))?;
        let code = status.code().unwrap_or(1);
        append_log(&format!(
            "manager window closed with {code} after {}s",
            started.elapsed().as_secs()
        ));
        return match code
        {
            PLAY_ACTIVE_PROFILE_EXIT_CODE => Ok(WindowClosed::Play),
            0 => Ok(WindowClosed::Done),
            other => Err(format!("the mod manager window closed with exit code {other}")),
        };
    }

    fn run_last_profile(configuration: &Configuration) -> i32
    {
        return match launch_active_profile(configuration)
        {
            Ok((0, _)) => 0,
            Ok((code, error_text)) =>
            {
                if error_text.trim().is_empty()
                {
                    // The manager launched the game and returned its exit code;
                    // no stderr means the launch itself worked and the game
                    // died. Saying "could not be launched" sends the user to
                    // the wrong place.
                    show_error(
                        "The game exited unexpectedly",
                        &format!(
                            "The active profile was launched, but the game exited with code {code}.\n\nRun `{} last-run --game \"{}\"` for the latest session and log tails.",
                            configuration.manager.display(),
                            configuration.game_root.display()
                        ),
                    );
                }
                else
                {
                    show_error(
                        "The active profile could not be launched",
                        &truncate(&error_text, 4000),
                    );
                }
                code
            }
            Err(message) => fail(&message),
        };
    }

    /// Run the manager's `launch-active` for the game and wait for it: the
    /// exit code and what the manager wrote to stderr (its error report).
    fn launch_active_profile(configuration: &Configuration) -> Result<(i32, String), String>
    {
        let mut command = Command::new(&configuration.manager);
        command
            .arg("launch-active")
            .arg("--game")
            .arg(&configuration.game_root)
            // Captured for the error dialog; wait_with_output drains it while
            // waiting, so a long session cannot fill the pipe.
            .stderr(std::process::Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);
        let _job = JobGuard::new().ok();
        let child = command
            .spawn()
            .map_err(|error| format!("could not launch the active profile: {error}"))?;
        if let Some(job) = _job.as_ref()
        {
            job.assign(child.id());
        }
        append_log(&format!("launch-active started as process {}", child.id()));
        let started = std::time::Instant::now();
        let output = child
            .wait_with_output()
            .map_err(|error| format!("the manager process failed: {error}"))?;
        let code = output.status.code().unwrap_or(1);
        append_log(&format!(
            "launch-active exited with {code} after {}s",
            started.elapsed().as_secs()
        ));
        return Ok((code, String::from_utf8_lossy(&output.stderr).to_string()));
    }

    fn truncate(text: &str, limit: usize) -> String
    {
        if text.chars().count() <= limit
        {
            return text.to_string();
        }
        return text.chars().take(limit).collect::<String>() + "\n...";
    }

    fn fail(message: &str) -> i32
    {
        show_error("SA Mod Manager", message);
        eprintln!("{message}");
        return 1;
    }

    /// Steam counts the game as running until this box is dismissed, so it is
    /// raised above the windows a closing game leaves in front of it.
    fn show_error(title: &str, message: &str)
    {
        append_log(&format!("error shown: {title}"));
        let title = wide(title);
        let message = wide(message);
        // SAFETY: both strings are NUL-terminated UTF-16 that outlive the
        // call, and a null owner window is allowed.
        unsafe {
            MessageBoxW(
                null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND,
            );
        }
    }

    struct JobGuard
    {
        handle: Handle,
    }

    impl JobGuard
    {
        fn new() -> Result<Self, ()>
        {
            let handle = unsafe { CreateJobObjectW(null_mut(), null()) };
            if handle.is_null()
            {
                return Err(());
            }
            let mut information: JobExtendedLimitInformation = unsafe { std::mem::zeroed() };
            information.basic_limit_information.limit_flags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = unsafe {
                SetInformationJobObject(
                    handle,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                    (&mut information as *mut JobExtendedLimitInformation).cast(),
                    std::mem::size_of::<JobExtendedLimitInformation>() as u32,
                )
            };
            if ok == 0
            {
                unsafe { CloseHandle(handle) };
                return Err(());
            }
            return Ok(Self { handle });
        }

        fn assign(&self, process_id: u32)
        {
            let process = unsafe {
                OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, process_id)
            };
            if process.is_null()
            {
                return;
            }
            unsafe {
                AssignProcessToJobObject(self.handle, process);
                CloseHandle(process);
            }
        }
    }

    impl Drop for JobGuard
    {
        fn drop(&mut self)
        {
            unsafe { CloseHandle(self.handle) };
        }
    }

    fn show_dialog(
        display_name: &str,
        profile: Option<&str>,
        pending_journal: bool,
    ) -> Option<Choice>
    {
        let title = format!("SA Mod Manager - {display_name}");
        let mut body = match profile
        {
            Some(profile) => format!(
                "Choose how to launch {display_name}.\n\nActive profile: {profile}"
            ),
            None => format!(
                "Choose how to launch {display_name}.\n\nNo active profile is selected."
            ),
        };
        if pending_journal
        {
            body.push_str(
                "\n\nA previous native run is still journaled; No mods uses the game folder \
                 as it is now.",
            );
        }
        let words = dialog_template(&title, &body, profile.is_some());
        // `DLGTEMPLATE` requires DWORD alignment; `Vec<u16>` is only word
        // aligned by contract. Keep the bytes in a `Vec<u32>` backing store.
        let mut aligned = vec![0u32; words.len().div_ceil(2)];
        for (index, word) in words.into_iter().enumerate()
        {
            aligned[index / 2] |= (word as u32) << ((index % 2) * 16);
        }
        let mut state = DialogState {
            has_profile: profile.is_some(),
        };
        let instance = unsafe { GetModuleHandleW(null()) };
        let result = unsafe {
            DialogBoxIndirectParamW(
                instance,
                aligned.as_ptr().cast(),
                null_mut(),
                Some(dialog_procedure),
                (&mut state as *mut DialogState) as isize,
            )
        };
        if result == -1
        {
            let error = unsafe { GetLastError() };
            append_log(&format!("DialogBoxIndirectParamW failed with {error}"));
        }
        if result == BUTTON_NO_MODS as isize
        {
            return Some(Choice::NoMods);
        }
        if result == BUTTON_MANAGER as isize
        {
            return Some(Choice::Manager);
        }
        if result == BUTTON_LAST as isize
        {
            return Some(Choice::LastProfile);
        }
        return None;
    }

    unsafe extern "system" fn dialog_procedure(
        dialog: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize
    {
        match message
        {
            WM_INITDIALOG =>
            {
                let state = unsafe { &*(lparam as *const DialogState) };
                if !state.has_profile
                {
                    unsafe { EnableWindow(GetDlgItem(dialog, BUTTON_LAST), 0) };
                }
                let mut rect = Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if unsafe { GetWindowRect(dialog, &mut rect) } != 0
                {
                    let width = rect.right - rect.left;
                    let height = rect.bottom - rect.top;
                    let x = (unsafe { GetSystemMetrics(SM_CXSCREEN) } - width) / 2;
                    let y = (unsafe { GetSystemMetrics(SM_CYSCREEN) } - height) / 2;
                    unsafe {
                        SetWindowPos(dialog, null_mut(), x, y, 0, 0, 0x0001 | 0x0004);
                    }
                }
                return 1;
            }
            WM_COMMAND =>
            {
                let id = (wparam & 0xffff) as i32;
                if id == BUTTON_NO_MODS || id == BUTTON_MANAGER || id == BUTTON_LAST
                {
                    unsafe { EndDialog(dialog, id as isize) };
                    return 1;
                }
                return 0;
            }
            WM_CLOSE =>
            {
                unsafe { EndDialog(dialog, 0) };
                return 1;
            }
            _ => return 0,
        }
    }

    /// Build an in-memory `DLGTEMPLATE` with one static line and three buttons.
    /// This avoids an application manifest for ComCtl32 v6 custom task dialogs.
    fn dialog_template(title: &str, body: &str, has_profile: bool) -> Vec<u16>
    {
        let mut writer = TemplateWriter::default();
        writer.push_u32(
            WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME,
        );
        writer.push_u32(0);
        writer.push_u16(4);
        writer.push_i16(10);
        writer.push_i16(10);
        writer.push_i16(280);
        writer.push_i16(120);
        writer.push_u16(0);
        writer.push_u16(0);
        writer.push_wide_string(title);
        writer.align();

        writer.push_item(TemplateItem {
            style: WS_CHILD | WS_VISIBLE | SS_LEFT,
            x: 10,
            y: 10,
            width: 260,
            height: 40,
            id: 1000,
            class: 0x0082,
            text: body,
        });
        writer.push_item(TemplateItem {
            style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
            x: 10,
            y: 88,
            width: 80,
            height: 16,
            id: BUTTON_NO_MODS as u16,
            class: 0x0080,
            text: "No mods",
        });
        writer.push_item(TemplateItem {
            style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
            x: 96,
            y: 88,
            width: 86,
            height: 16,
            id: BUTTON_MANAGER as u16,
            class: 0x0080,
            text: "Open manager",
        });
        writer.push_item(TemplateItem {
            style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
            x: 188,
            y: 88,
            width: 82,
            height: 16,
            id: BUTTON_LAST as u16,
            class: 0x0080,
            text: if has_profile { "Last profile" } else { "No profile" },
        });
        return writer.words;
    }

    struct TemplateItem<'a>
    {
        style: u32,
        x: i16,
        y: i16,
        width: i16,
        height: i16,
        id: u16,
        class: u16,
        text: &'a str,
    }

    #[derive(Default)]
    struct TemplateWriter
    {
        words: Vec<u16>,
    }

    impl TemplateWriter
    {
        fn push_u16(&mut self, value: u16)
        {
            self.words.push(value);
        }

        fn push_i16(&mut self, value: i16)
        {
            self.words.push(value as u16);
        }

        fn push_u32(&mut self, value: u32)
        {
            self.words.push((value & 0xffff) as u16);
            self.words.push((value >> 16) as u16);
        }

        fn push_wide_string(&mut self, value: &str)
        {
            let mut units: Vec<u16> = OsStr::new(value).encode_wide().collect();
            units.push(0);
            self.words.extend(units);
        }

        fn align(&mut self)
        {
            if !self.words.len().is_multiple_of(2)
            {
                self.words.push(0);
            }
        }

        fn push_item(&mut self, item: TemplateItem<'_>)
        {
            self.align();
            self.push_u32(item.style);
            self.push_u32(0);
            self.push_i16(item.x);
            self.push_i16(item.y);
            self.push_i16(item.width);
            self.push_i16(item.height);
            self.push_u16(item.id);
            self.push_u16(0xffff);
            self.push_u16(item.class);
            self.push_wide_string(item.text);
            self.push_u16(0);
        }
    }

    /// Append a line, stamped with local time and this process id, to
    /// `%TEMP%\sa-mod-manager-shim.log`; past `LOG_ROTATE_BYTES` the log moves
    /// to `sa-mod-manager-shim.old.log`, replacing the previous one.
    fn append_log(message: &str)
    {
        let path = std::env::temp_dir().join("sa-mod-manager-shim.log");
        if std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > LOG_ROTATE_BYTES)
        {
            let _ = std::fs::rename(&path, path.with_extension("old.log"));
        }
        let mut now = SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        // SAFETY: `now` is a writable `SYSTEMTIME` the call fills in.
        unsafe { GetLocalTime(&mut now) };
        let line = format!(
            "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}] shim {}: {message}\n",
            now.year,
            now.month,
            now.day,
            now.hour,
            now.minute,
            now.second,
            now.milliseconds,
            std::process::id()
        );
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            use std::io::Write;
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn wide(value: &str) -> Vec<u16>
    {
        let mut units: Vec<u16> = value.encode_utf16().collect();
        units.push(0);
        return units;
    }

    #[cfg(test)]
    mod tests
    {
        use super::*;

        fn configuration(arguments: &[&str]) -> Result<Configuration, String>
        {
            return parse_configuration(arguments.iter().map(|arg| arg.to_string()).collect());
        }

        #[test]
        fn parses_the_steam_command_after_the_separator()
        {
            let parsed = configuration(&[
                "--game",
                r"C:\Games\SA",
                "--",
                r"C:\Games\SA\gta-sa.exe",
                "-windowed",
            ])
            .expect("parse");
            assert_eq!(parsed.command.len(), 2);
            assert_eq!(parsed.choice, None);
        }

        #[test]
        fn a_failed_launch_reports_the_managers_error_text()
        {
            // The error dialog shows what the manager wrote to stderr, but the
            // child's stderr was never captured, so a Steam-launched user saw
            // an empty "could not be launched" box. A stand-in manager writes
            // its error to stderr and exits 3.
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-shim-stderr-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&root).expect("create fixture");
            let manager = root.join("manager.bat");
            std::fs::write(&manager, "@echo profile `racing` is blocked by preflight 1>&2\r\n@exit /b 3\r\n")
                .expect("write the stand-in manager");
            let configuration = Configuration {
                game_root: root.clone(),
                manager,
                display_name: "test".to_string(),
                command: Vec::new(),
                choice: None,
                dry_run: false,
            };

            let (code, error_text) = launch_active_profile(&configuration).expect("run");
            assert_eq!(code, 3);
            assert!(
                error_text.contains("blocked by preflight"),
                "the manager's error reaches the dialog: {error_text:?}"
            );
            std::fs::remove_dir_all(&root).expect("remove fixture");
        }

        /// A stand-in manager in its own folder: it records each call in
        /// `calls.txt`, closes its window with `window_code`, and exits 0 for
        /// everything else.
        fn stand_in_manager(name: &str, window_code: i32) -> Configuration
        {
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-shim-{name}-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&root).expect("create fixture");
            let manager = root.join("manager.bat");
            std::fs::write(
                &manager,
                format!(
                    "@(echo %*)>>\"%~dp0calls.txt\"\r\n@if \"%1\"==\"ui\" exit /b {window_code}\r\n@exit /b 0\r\n"
                ),
            )
            .expect("write the stand-in manager");
            return Configuration {
                game_root: root,
                manager,
                display_name: "test".to_string(),
                command: Vec::new(),
                choice: None,
                dry_run: false,
            };
        }

        fn manager_calls(configuration: &Configuration) -> Vec<String>
        {
            let calls = std::fs::read_to_string(configuration.game_root.join("calls.txt"))
                .expect("read the stand-in's calls");
            return calls.lines().map(str::to_string).collect();
        }

        #[test]
        fn play_in_the_manager_window_launches_the_active_profile_from_the_prompt()
        {
            // The prompt opened the window and exited, so a game started from
            // the window ran under the window: Steam showed the game running
            // until the window closed, and Steam's Stop on it never finished.
            // Play now closes the window, and the prompt launches the active
            // profile itself, as "Last profile" does.
            let configuration = stand_in_manager("play", PLAY_ACTIVE_PROFILE_EXIT_CODE);

            assert_eq!(run_manager(&configuration), 0);

            let calls = manager_calls(&configuration);
            assert_eq!(calls.len(), 2, "{calls:?}");
            assert!(
                calls[0].starts_with("ui --game ") && calls[0].ends_with(" --steam-prompt"),
                "the window opens for the prompt: {calls:?}"
            );
            assert!(
                calls[1].starts_with("launch-active --game "),
                "the prompt launches the profile the window chose: {calls:?}"
            );
            std::fs::remove_dir_all(&configuration.game_root).expect("remove fixture");
        }

        #[test]
        fn a_manager_window_closed_without_play_launches_nothing()
        {
            let closed = stand_in_manager("closed", 0);
            assert_eq!(run_manager(&closed), 0);
            assert_eq!(manager_calls(&closed).len(), 1, "only the window ran");
            std::fs::remove_dir_all(&closed.game_root).expect("remove fixture");

            // A window that fails is reported, never taken for Play.
            let failed = stand_in_manager("failed", 1);
            assert_eq!(
                open_manager_window(&failed),
                Err("the mod manager window closed with exit code 1".to_string())
            );
            std::fs::remove_dir_all(&failed.game_root).expect("remove fixture");
        }

        #[test]
        fn the_leftover_run_warning_appears_only_while_a_run_is_still_applied()
        {
            // Journals of finished runs and permanent installs stay until gc,
            // so "a previous native run is still journaled" showed on every
            // launch. A run is still applied when its last deploy event is
            // `prepared` and its journal still exists.
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-shim-pending-{}",
                std::process::id()
            ));
            let state = root.join(".sa-mod-manager");
            let journals = state.join("journals");
            std::fs::create_dir_all(&journals).expect("create fixture");
            let journal = |name: &str| {
                let path = journals.join(name);
                std::fs::write(&path, "version=1\n").expect("write journal");
                return path.display().to_string().replace('\\', "/").to_ascii_lowercase();
            };
            let finished = journal("run-a-1.journal");
            journal("install-b-1.journal");
            let event = |kind: &str, journal: &str| {
                return serde_json::json!({"kind": kind, "profile": "p", "journal": journal, "unix": 1})
                    .to_string();
            };
            let history = state.join("deploy-history.jsonl");
            std::fs::write(
                &history,
                format!("{}\n{}\n", event("prepared", &finished), event("rolled-back", &finished)),
            )
            .expect("write history");
            assert!(!has_pending_journal(&root), "finished runs and installs do not warn");

            let applied = journal("run-c-2.journal");
            std::fs::write(
                &history,
                format!(
                    "{}\n{}\n{}\n",
                    event("prepared", &finished),
                    event("rolled-back", &finished),
                    event("prepared", &applied)
                ),
            )
            .expect("write history");
            assert!(has_pending_journal(&root), "a run still applied warns");
            std::fs::remove_dir_all(&root).expect("remove fixture");
        }

        #[test]
        fn a_run_cleaned_up_through_another_spelling_of_its_journal_does_not_warn()
        {
            // A run records its journal by absolute path; a cleanup records
            // the path it was given, such as one relative to the game folder.
            // Paired by the whole path, the cleaned-up run still read as
            // applied, and every launch warned about it.
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-shim-respelled-{}",
                std::process::id()
            ));
            let journals = root.join(".sa-mod-manager").join("journals");
            std::fs::create_dir_all(&journals).expect("create fixture");
            let journal = journals.join("run-p-1.journal");
            std::fs::write(&journal, "version=1\n").expect("write journal");
            let absolute = journal.display().to_string().replace('\\', "/").to_ascii_lowercase();
            let event = |kind: &str, journal: &str| {
                return serde_json::json!({"kind": kind, "profile": "p", "journal": journal, "unix": 1})
                    .to_string();
            };
            std::fs::write(
                root.join(".sa-mod-manager").join("deploy-history.jsonl"),
                format!(
                    "{}\n{}\n",
                    event("prepared", &absolute),
                    event("rolled-back", ".sa-mod-manager/journals/run-p-1.journal")
                ),
            )
            .expect("write history");

            assert!(!has_pending_journal(&root), "the cleaned-up run does not warn");
            std::fs::remove_dir_all(&root).expect("remove fixture");
        }

        #[test]
        fn accepts_the_three_choices()
        {
            assert_eq!(parse_choice("no-mods"), Ok(Choice::NoMods));
            assert_eq!(parse_choice("manager"), Ok(Choice::Manager));
            assert_eq!(parse_choice("last"), Ok(Choice::LastProfile));
        }
    }
}
