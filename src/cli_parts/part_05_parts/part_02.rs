
/// Print the game files an external step declares it writes, capped so a large
/// package (they commonly declare a hundred targets) stays readable.
fn print_manual_step_targets(item: &ImportedMod, payload_path: &str)
{
    let step_targets: Vec<_> = item
        .step_targets
        .iter()
        .filter(|target| target.file == payload_path)
        .collect();
    if step_targets.is_empty()
    {
        return;
    }
    println!("    writes {} game file(s):", step_targets.len());
    for target in step_targets.iter().take(MOD_INFO_TARGET_LIMIT)
    {
        println!(
            "      {}",
            oiv_target_label(&target.archive, &target.destination)
        );
    }
    if step_targets.len() > MOD_INFO_TARGET_LIMIT
    {
        println!(
            "      ... and {} more",
            step_targets.len() - MOD_INFO_TARGET_LIMIT
        );
    }
}

fn handle_mod_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("mod needs a subcommand; try `mod list`"))?;
    match subcommand.as_str()
    {
        "list" => return handle_mod_list_command(iter.collect()),
        "info" => return handle_mod_info_command(iter.collect()),
        "version" => return handle_mod_version_command(iter.collect()),
        "versions" => return handle_mod_versions_command(iter.collect()),
        "rollback" => return handle_mod_rollback_command(iter.collect()),
        "compat" => return handle_mod_compat_command(iter.collect()),
        "repair-package" => return handle_mod_repair_package_command(iter.collect()),
        "display" => return handle_mod_display_command(iter.collect()),
        "refresh-metadata" => return handle_mod_refresh_metadata_command(iter.collect()),
        "remove" => {}
        other => {
            return Err(usage_error(&format!(
                "unknown mod subcommand `{other}`; expected list, info, or remove"
            )));
        }
    }
    let mut id: Option<String> = None;
    let mut yes = false;
    let mut dry_run = false;
    let mut keep_library = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--keep-library" => keep_library = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod remove takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod remove needs a mod id"))?;
    let plan = plan_mod_removal(&game_root, &id)?;
    println!("mod: {}", plan.id);
    if let Some(path) = &plan.config_dir
    {
        println!("  config : {}", path.display());
    }
    if let Some(path) = &plan.library_dir
    {
        println!(
            "  library: {}{}",
            path.display(),
            if keep_library { " (kept)" } else { "" }
        );
    }
    if !plan.profiles.is_empty()
    {
        println!("  profiles: {}", plan.profiles.join(", "));
    }
    println!("  bytes  : {}", human_bytes(plan.bytes));
    if let Some(files) = &plan.bootstrap_files
    {
        println!(
            "  bootstrap: {} file(s) installed in the game folder; `bootstrap-uninstall {}` must remove them first",
            files.len(),
            plan.id
        );
    }
    if !plan.unreadable_profiles.is_empty()
    {
        println!(
            "  warning: profile(s) {} could not be read; once repaired, remove `{}` from them if they list it",
            plan.unreadable_profiles.join(", "),
            plan.id
        );
    }
    if dry_run
    {
        println!("dry run: nothing removed");
        return Ok(());
    }
    if !yes
    {
        return Err(usage_error(
            "mod remove is destructive; re-run with --yes (or --dry-run to preview)",
        ));
    }
    let _run_lock = acquire_run_lock(&game_root)?;
    let removal = remove_mod(
        &game_root,
        &id,
        if keep_library
        {
            LibraryRetention::Keep
        }
        else
        {
            LibraryRetention::Discard
        },
    )?;
    println!("removed mod: {}", removal.id);
    return Ok(());
}

fn handle_emulator_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("emulator needs status, register or launch"))?;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut id: Option<String> = None;
    let mut core_id: Option<String> = None;
    let mut executable: Option<String> = None;
    let mut launch_arguments: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut profile: Option<String> = None;
    let mut dry_run = false;
    let mut state: Option<PathBuf> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--id" =>
            {
                id = Some(iter.next().ok_or_else(|| usage_error("--id needs a value"))?);
            }
            "--core" =>
            {
                core_id = Some(iter.next().ok_or_else(|| usage_error("--core needs a value"))?);
            }
            "--executable" =>
            {
                executable =
                    Some(iter.next().ok_or_else(|| usage_error("--executable needs a path"))?);
            }
            "--arg" =>
            {
                launch_arguments
                    .push(iter.next().ok_or_else(|| usage_error("--arg needs a value"))?);
            }
            "--note" =>
            {
                notes.push(iter.next().ok_or_else(|| usage_error("--note needs text"))?);
            }
            "--profile" =>
            {
                profile =
                    Some(iter.next().ok_or_else(|| usage_error("--profile needs an id"))?);
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if state.is_some()
                {
                    return Err(usage_error("emulator takes one positional argument"));
                }
                state = Some(PathBuf::from(other));
            }
        }
    }
    // Only launch previews. `register` took the flag and ignored it,
    // replacing the profile registered under the same id.
    if dry_run && subcommand != "launch"
    {
        return Err(usage_error(&format!(
            "emulator {subcommand} has no --dry-run; only `emulator launch` previews"
        )));
    }
    return match subcommand.as_str()
    {
        "status" => print_emulator_status(&game_root, OutputMode::from_json(json)),

        "register" =>
        {
            let profile = register_emulator(
                &game_root,
                EmulatorProfile {
                    id: id.ok_or_else(|| usage_error("emulator register needs --id"))?,
                    core_id: core_id
                        .ok_or_else(|| usage_error("emulator register needs --core"))?,
                    executable: executable
                        .ok_or_else(|| usage_error("emulator register needs --executable"))?,
                    arguments: launch_arguments,
                    notes,
                },
            )?;
            if json
            {
                print_json_report(&profile)?;
            }
            else
            {
                println!(
                    "registered emulator profile {} (core {})",
                    profile.id, profile.core_id
                );
            }
            Ok(())
        }
        "launch" => launch_emulator_command(EmulatorLaunchOptions {
            game_root: &game_root,
            json,
            state,
            profile,
            dry_run,
        }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown emulator subcommand `{other}`; expected status, register or launch"
            )))
        }
    };
}

/// Validate a state and launch its registered emulator.
struct EmulatorLaunchOptions<'a>
{
    game_root: &'a Path,
    json: bool,
    state: Option<PathBuf>,
    profile: Option<String>,
    dry_run: bool,
}

/// Report emulator profiles and detected cores.
fn print_emulator_status(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{
    let profiles = read_emulator_profiles(&state_directory(game_root));
    let detected = detect_emulators();
    if json.is_json()
    {
        print_json_report(&serde_json::json!({
            "profiles": profiles,
            "detected": detected,
        }))?;
    }
    else
    {
        if profiles.is_empty()
        {
            println!("emulator profiles: none registered");
        }
        for profile in profiles
        {
            println!(
                "{}  core={} executable={}{}",
                profile.id,
                profile.core_id,
                profile.executable,
                if profile.is_passing_state() { " (passes {state})" } else { "" }
            );
        }
        if detected.is_empty()
        {
            println!("detected emulators: none in common paths");
        }
        for candidate in detected
        {
            println!(
                "detected: {} {} ({})",
                candidate.core_id, candidate.executable, candidate.source
            );
        }
    }
    return Ok(());

}

fn launch_emulator_command(options: EmulatorLaunchOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let state = options.state;
    let profile = options.profile;
    let dry_run = options.dry_run;
    let state =
        state.ok_or_else(|| usage_error("emulator launch needs a state path"))?;
    let report =
        launch_emulator_state(game_root, &state, profile.as_deref(), DryRun::from_dry_run(dry_run))?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("emulator: {}", report.executable);
        println!("profile : {}", report.profile);
        println!("core    : {}", report.core_id);
        println!("state   : {}", report.state);
        println!("sha256  : {}", report.state_sha256);
        println!("state loaded: {}", report.state_loaded);
        if let Some(pid) = report.pid
        {
            println!("pid     : {pid}");
        }
        if let Some(session) = report.session.as_deref()
        {
            println!("session : {session}");
        }
        for note in report.notes
        {
            println!("note: {note}");
        }
    }
    return Ok(());

}

/// Whether the Vortex listing includes site-extension archives.
#[derive(Clone, Copy)]
enum ExtensionScope
{
    Include,
    GameOnly,
}

impl ExtensionScope
{
    fn is_inclusive(self) -> bool
    {
        return matches!(self, ExtensionScope::Include);
    }
}

/// List Vortex downloads, optionally filtered to one game bucket.
fn print_vortex_downloads(
    game_root: &Path,
    json: OutputMode,
    extensions: ExtensionScope,
    vortex_game: Option<String>,
) -> Result<(), AppError>
{
    let include_extensions = extensions.is_inclusive();
    let downloads = list_vortex_downloads(include_extensions)?;
    let wanted = vortex_game
        .clone()
        .or_else(|| vortex_game_for_root(game_root).map(str::to_string));
    let downloads: Vec<VortexDownload> = downloads
        .into_iter()
        .filter(|download| {
            wanted
                .as_deref()
                .is_none_or(|wanted| is_vortex_game_match(&download.game_id, wanted))
        })
        .collect();
    if json.is_json()
    {
        print_json_report(&downloads)?;
    }
    else
    {
        if downloads.is_empty()
        {
            println!("no Vortex downloads matched");
        }
        for download in downloads
        {
            let id = download
                .nexus_mod_id
                .map(|id| format!(" nexus:{id}"))
                .unwrap_or_default();
            println!(
                "{:<20} {:<58} {:>8}{id}",
                download.game_id,
                download.display_name,
                human_bytes(download.bytes)
            );
            println!("  {}", download.file_name);
        }
    }
    return Ok(());
}
