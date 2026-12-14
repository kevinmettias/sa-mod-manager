const CAP_WRITE_ISOLATION: u32 = 1 << 2;
/// Launch a profile through the VFS provider: mount the overlay plan, add a
/// per-profile overwrite mount for new files, and start the game. Waits for the
/// game process. When the profile binds a save set, the launch runs inside a
/// managed save session.
#[cfg(windows)]
pub(crate) fn launch_profile_via_vfs(
    game_root: &Path,
    profile_name: &str,
    options: VfsLaunchOptions,
) -> Result<VfsLaunchReport, AppError>
{
    // The mounts serve the same content a native run copies, so the profile
    // a run refuses (a library that lost files, a mod awaiting review, an
    // unmet requirement) is refused here too, before anything is mounted.
    let preflight = super::preflight_profile(game_root, profile_name, options.force)?;
    if preflight.is_blocked()
    {
        return Err(AppError::Usage(preflight.blocker_message()));
    }
    let api = super::vfs_provider::api::open()?;
    if api.capabilities & (CAP_MOUNT | CAP_LAUNCH) != (CAP_MOUNT | CAP_LAUNCH)
    {
        return Err(AppError::Usage(
            "the VFS provider does not report mount and launch capabilities".to_string(),
        ));
    }
    let write_isolation_supported = api.capabilities & CAP_WRITE_ISOLATION != 0;
    if !write_isolation_supported && !options.allow_existing_writes
    {
        return Err(AppError::Usage(
            "the VFS provider does not isolate writes to existing files, so the game \
             could modify the base install or a library source in place; pass \
             --allow-existing-writes to launch anyway, or use an environment when \
             write isolation is required"
                .to_string(),
        ));
    }
    let plan = super::vfs_plan::collect_vfs_mount_plan(game_root, profile_name)?;

    let unique = format!("vfs-launch-{}-{}", std::process::id(), unix_now());
    let staging = state_directory(game_root).join("tmp").join(unique);
    let overwrite = vfs_overwrite_root(game_root, profile_name);
    fs::create_dir_all(&staging)?;
    fs::create_dir_all(&overwrite)?;

    // File-level overlays are staged into one tree and mounted at the game
    // root after directory mounts; later mounts win.
    for file in &plan.files
    {
        if !is_safe_relative(&file.target)
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(AppError::Usage(format!(
                "unsafe VFS file target: {}",
                file.target
            )));
        }
        let destination = staging.join(&file.target);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(Path::new(&file.source), &destination)?;
    }

    let executable = vfs_launch_executable(
        game_root,
        profile_name,
        crate::settings::selected_variant(),
    )?;
    let (mut arguments, environment) = profile_launch_settings(game_root, profile_name)?;
    let policy = profile_online_policy(game_root, profile_name)?;
    let online_launch_gate_value_3 = online_launch_gate(game_root, profile_name, policy);
    arguments.extend(online_launch_gate_value_3?);
    let arguments = provider_arguments(&arguments);
    let mut notes = super::vfs_plan::settings_a_mount_leaves_out(game_root, profile_name);
    if !environment.is_empty()
    {
        notes.push(
            "the profile's launch environment is not applied by the VFS engine yet"
                .to_string(),
        );
    }
    if !write_isolation_supported
    {
        notes.push(
            "the provider does not advertise write isolation: new files go to the \
             overwrite mount, but in-place writes to existing base or mod-source \
             files are not redirected; mounted library sources are verified after \
             the session and reported as drift"
                .to_string(),
        );
    }

    // Like environment launches, a VFS launch is vaulted by default: a bound
    // set wins; otherwise the first-use default vault is created from the live
    // saves once and bound. Without a resolvable save root the launch stays
    // unmanaged.
    let save_roots = save_roots_for_profile(game_root, profile_name);
    let mut vault_note: Option<String> = None;
    let bound = if options.manage_saves && options.save_set.is_none()
    {
        read_profile_json(
            &state_directory(game_root)
                .join("profiles")
                .join(format!("{}.json", safe_name(profile_name))),
        )
        .ok()
        .and_then(|profile| profile_save_set(&profile))
    }
    else
    {
        None
    };
    let mut save_set =
        pick_save_set(
            if options.manage_saves
            {
                SaveManagement::Managed
            }
            else
            {
                SaveManagement::Unmanaged
            },
            options.save_set.as_deref(),
            bound,
        );
    if let Some(name) = save_set.as_deref()
        && !is_save_set_present(game_root, name)
    {
        return Err(AppError::Usage(format!(
            "save set `{name}` does not exist"
        )));
    }
    if options.manage_saves
        && save_set.is_none()
        && let Some(roots) = &save_roots
    {
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match super::save_sets::ensure_environment_vault(game_root, profile_name, &sources)
        {
            Ok((set, created)) =>
            {
                if created
                {
                    vault_note = Some(format!(
                        "created and bound default save vault {set} from the live saves"
                    ));
                }
                save_set = Some(set);
            }
            Err(err) =>
            {
                notes.push(format!(
                    "could not create the default save vault, so this launch is unmanaged: {err}"
                ));
            }
        }
    }

    // Hash file overlays before launching so changes during the game are
    // detectable even though the provider cannot prevent in-place writes.

    let log_path = state_directory(game_root)
        .join("logs")
        .join(format!("vfs-launch-{}-{}.log", std::process::id(), unix_now()));
    if let Some(parent) = log_path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let handle = match api.create(game_root, Some(&log_path))
    {
        Ok(handle) => handle,
        Err(err) =>
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(err);
        }
    };
    let result = (|| -> Result<VfsLaunchCore, AppError> {
        for mount in &plan.mounts
        {
            api.mount(handle, Path::new(&mount.source), &mount.target, 0)?;
        }
        if !plan.files.is_empty()
        {
            api.mount(handle, &staging, "", 0)?;
        }
        api.mount(
            handle,
            &overwrite,
            "",
            super::vfs_provider::VFS_MOUNT_CREATE_TARGET,
        )?;


        let mut managed_save_revision = None;
        let mut live_restored = None;
        let (pid, exit_code) = if let Some(set) = save_set.as_deref()
        {
            let Some(roots) = save_roots.as_ref() else {
                return Err(AppError::Usage(
                    "the profile binds a save set but no save root resolved".to_string(),
                ));
            };
            let sources: Vec<SaveRootSource<'_>> = roots
                .iter()
                .map(|(label, path)| SaveRootSource {
                    label: label.as_str(),
                    path: path.as_path(),
                })
                .collect();
            let adapter = discover_install_at(game_root)
                .map(|install| install.adapter.as_str().to_string());
            let outcome = run_managed_save_session(
                BeginSaveSession {
                    game_root,
                    save_set: set,
                    revision: None,
                    profile: profile_name,
                    adapter: adapter.as_deref(),
                    backend: "vfs",
                    roots: &sources,
                    accept_external: options.accept_live,
                    allow_cloud: options.allow_cloud,
                },
                |session_id| {
                    let pid = api.launch_from_arguments(
                        handle,
                        &executable,
                        arguments.as_deref(),
                        game_root,
                    )?;
                    if let Err(err) = record_session_game_pid(game_root, session_id, pid)
                    {
                        // No durable ownership evidence: stop the game rather
                        // than leave an untracked process writing saves.
                        let start = super::transaction::process_start_ticks(pid);
                        super::transaction::try_terminate_process(pid, start);
                        return Err(err);
                    }
                    let exit_code = wait_for_process(pid, u32::MAX)?;
                    record_session_game_exit(
                        game_root,
                        session_id,
                        Some(i64::from(exit_code)),
                    );
                    Ok((pid, exit_code))
                },
            )?;
            let run = outcome.run;
            let ended = outcome.ended;
            let (pid, exit_code) = match run
            {
                Ok(result) => result,
                Err(err) =>
                {
                    if let Err(end_err) = &ended
                    {
                        return Err(AppError::Tool(format!(
                            "launch failed: {err}; the save session also failed to finalize: {end_err}"
                        )));
                    }
                    return Err(err);
                }
            };
            let ended = ended?;
            managed_save_revision = Some(ended.captured_revision.clone());
            live_restored = Some(ended.live_restored);
            (pid, exit_code)
        }
        else
        {
            let launch = |handle: *mut std::ffi::c_void| -> Result<(u32, u32), AppError> {
                let pid = api.launch_from_arguments(
                    handle,
                    &executable,
                    arguments.as_deref(),
                    game_root,
                )?;
                let exit_code = wait_for_process(pid, u32::MAX)?;
                return Ok((pid, exit_code));
            };
            launch(handle)?
        };

        return Ok(VfsLaunchCore {
            pid,
            exit_code,
            managed_save_revision,
            live_restored,
        });
    })();
    api.destroy(handle);
    let _ = fs::remove_dir_all(&staging);
    let core = result?;
    if let Some(note) = vault_note
    {
        notes.insert(0, note);
    }

    let drift = if options.verify
    {
        let overlay_hashes: Vec<(String, String)> = if options.verify
        {
            let mut hashes = Vec::new();
            for file in &plan.files
            {
                let Ok(sha256) = sha256_file(Path::new(&file.source)) else {
                    continue;
                };
                hashes.push((file.target.clone(), sha256));
            }
            hashes
        }
        else
        {
            Vec::new()
        };
        verify_vfs_drift(game_root, &plan, &overlay_hashes)
    }
    else
    {
        Vec::new()
    };
    if !drift.is_empty()
    {
        notes.push(
            "drift was detected after the session; re-import the affected mods or \
             restore them before using them again"
                .to_string(),
        );
    }

    return Ok(VfsLaunchReport {
        provider: api.path.clone(),
        profile: profile_name.to_string(),
        pid: core.pid,
        exit_code: core.exit_code,
        directory_mounts: plan.mounts.len(),
        file_overlays: plan.files.len(),
        overwrite_root: overwrite.display().to_string(),
        write_isolation_supported,
        provider_log: log_path.display().to_string(),
        managed_save_revision: core.managed_save_revision,
        live_restored: core.live_restored,
        drift,
        notes,
    });
}

/// The argument string the VFS provider starts the game with. The provider
/// takes the arguments as one string, so each is quoted the way Windows splits
/// a command line (`CommandLineToArgvW`): joined with spaces, `-mod` and
/// `Real Skybox` reached the game as three arguments.
#[cfg(windows)]
fn provider_arguments(arguments: &[String]) -> Option<String>
{
    if arguments.is_empty()
    {
        return None;
    }
    let quoted: Vec<String> = arguments.iter().map(|argument| quote_windows_argument(argument)).collect();
    return Some(quoted.join(" "));
}

/// One argument as Windows reads it back. An argument that is empty or holds
/// whitespace or a quote is wrapped in quotes; inside them a quote is escaped,
/// and the backslashes before a quote (or the closing quote) are doubled, since
/// only there do backslashes escape anything.
#[cfg(windows)]
fn quote_windows_argument(argument: &str) -> String
{
    let needs_quotes = argument.is_empty()
        || argument
            .chars()
            .any(|character| matches!(character, ' ' | '\t' | '\n' | '\u{b}' | '"'));
    if !needs_quotes
    {
        return argument.to_string();
    }
    let mut quoted = String::from("\"");
    let mut backslashes = String::new();
    for character in argument.chars()
    {
        match character
        {
            '\\' => backslashes.push('\\'),
            '"' => push_quoted_quote(&mut quoted, &mut backslashes),
            other =>
            {
                quoted.push_str(&backslashes);
                quoted.push(other);
                backslashes.clear();
            }
        }
    }
    quoted.push_str(&backslashes);
    quoted.push_str(&backslashes);
    quoted.push('"');
    return quoted;
}

/// Append the escaped form of a quote seen while quoting a Windows argument:
/// the backslashes before it double, then the quote itself is escaped.
fn push_quoted_quote(quoted: &mut String, backslashes: &mut String)
{
    quoted.push_str(backslashes);
    quoted.push_str(backslashes);
    quoted.push_str("\\\"");
    backslashes.clear();
}
