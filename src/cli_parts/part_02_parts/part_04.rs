
fn foreign_scan_report(directory: &Path, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    let archives = scan_foreign_archives(directory)?;
    if json
    {
        let text = serde_json::to_string_pretty(&archives)
            .map_err(|err| AppError::Tool(format!("serialize foreign scan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "{} archive(s) in {}",
        archives.len(),
        directory.display()
    );
    for archive in &archives
    {
        let name = Path::new(&archive.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if let Some(error) = &archive.error
        {
            println!("  {name}: error: {error}");
            continue;
        }
        let metadata = archive
            .metadata
            .iter()
            .find(|metadata| metadata.name.is_some())
            .map(|metadata| {
                format!(
                    " [{}: {}]",
                    metadata.format,
                    metadata.name.as_deref().unwrap_or("")
                )
            })
            .unwrap_or_default();
        println!(
            "  {name}: {} entries, shape {}{metadata}",
            archive.entries,
            archive.shape.as_deref().unwrap_or("unknown")
        );
    }
    return Ok(());
}

fn foreign_state_report(path: &Path, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    let mods = read_installed_ini(path)?;
    if json
    {
        let text = serde_json::to_string_pretty(&mods)
            .map_err(|err| AppError::Tool(format!("serialize foreign state: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} installed mod(s) in {}", mods.len(), path.display());
    for installed in &mods
    {
        let name = installed.name.as_deref().unwrap_or(&installed.section);
        let install_type = installed
            .install_type
            .as_deref()
            .map(|install_type| format!(" [{install_type}]"))
            .unwrap_or_default();
        println!(
            "  {name}: {} file(s){install_type}",
            installed.files.len()
        );
    }
    return Ok(());
}

/// How many differing paths the text report shows before summarizing.
const FOREIGN_DIFF_SAMPLE: usize = 20;

fn foreign_diff_report(diff: &ForeignStateDiff, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    if json
    {
        let text = serde_json::to_string_pretty(diff)
            .map_err(|err| AppError::Tool(format!("serialize foreign diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "installed files: {}; plan targets: {}",
        diff.installed_files, diff.plan_targets
    );
    if diff.profile.is_empty()
    {
        println!("(no --profile given: every installed file is reported as only-installed)");
    }
    print_foreign_paths("only installed", &diff.only_installed);
    print_foreign_paths("only plan", &diff.only_plan);
    return Ok(());
}

fn print_foreign_paths(label: &str, paths: &[String])
{
    for path in paths.iter().take(FOREIGN_DIFF_SAMPLE)
    {
        println!("  {label}: {path}");
    }
    if paths.len() > FOREIGN_DIFF_SAMPLE
    {
        println!(
            "  {label}: … and {} more",
            paths.len() - FOREIGN_DIFF_SAMPLE
        );
    }
}


/// Print or serialize the per-game Special K log inventory.
fn special_k_logs_report(
    json: OutputMode,
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<(), AppError>
{
    let games = collect_special_k_logs(special_k_root, instances)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&games)
            .map_err(|err| AppError::Tool(format!("serialize Special K logs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_special_k_logs(&games));
    return Ok(());
}


/// Write a read-only support bundle: state, doctor, environment, log tail.
fn handle_support_bundle_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a folder"))?;
                output = Some(PathBuf::from(value));
            }
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => return Err(usage_error(&format!("unexpected argument `{other}`"))),
        }
    }
    let Some(output) = output
    else
    {
        return Err(usage_error("support-bundle needs --output <folder>"));
    };
    let report = write_support_bundle(&game_root, &output)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize support bundle: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("support bundle: {}", report.output);
    for file in &report.files
    {
        println!("  {file}");
    }
    return Ok(());
}

/// Print or serialize Steam app/manifest state for registered installs.
fn steam_status_report(json: bool) -> Result<(), AppError>
{
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
    if roots.is_empty()
    {
        return Err(no_instances_error());
    }
    let statuses = collect_steam_status(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&statuses)
            .map_err(|err| AppError::Tool(format!("serialize steam status: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_steam_status(&statuses));
    return Ok(());
}

/// Whether a selector is a bare numeric Steam app id.
fn looks_like_app_id(selector: &str) -> bool
{
    return selector
        .chars()
        .all(|character| character.is_ascii_digit());
}


/// Which way a bootstrap command runs.
#[derive(Clone, Copy)]
enum BootstrapAction
{
    Install,
    Uninstall,
}

impl BootstrapAction
{
    fn is_uninstall(self) -> bool
    {
        return matches!(self, BootstrapAction::Uninstall);
    }
}

/// Install or uninstall one mod's bootstrap roots as a reversible runtime
/// layer. Individual runtime files inside ordinary roots are not installed
/// here; this command is for a provider the user chose.
fn handle_bootstrap_install_command(
    arguments: Vec<String>,
    action: BootstrapAction,
) -> Result<(), AppError>
{
    let uninstall = action.is_uninstall();
    let mut dry_run = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut mod_id: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if mod_id.is_some()
                {
                    return Err(usage_error("bootstrap install takes one mod id"));
                }
                mod_id = Some(other.to_string());
            }
        }
    }
    let Some(mod_id) = mod_id
    else
    {
        return Err(usage_error("bootstrap-install needs a mod id"));
    };
    let report = if uninstall
    {
        uninstall_bootstrap(&game_root, &mod_id, DryRun::from_dry_run(dry_run))?
    }
    else
    {
        install_bootstrap(&game_root, &mod_id, DryRun::from_dry_run(dry_run))?
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap install: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let verb = if uninstall { "uninstall" } else { "install" };
    let suffix = if report.dry_run { " (dry run)" } else { "" };
    println!(
        "bootstrap {verb} `{}`{suffix}: {} action(s)",
        report.mod_id,
        report.actions.len()
    );
    for action in &report.actions
    {
        let backup = action
            .backup
            .as_deref()
            .map(|backup| format!(" (backup {backup})"))
            .unwrap_or_default();
        println!("  {}: {}{backup}", action.action, action.destination);
    }
    for skipped in &report.skipped
    {
        println!("  skipped (game executable): {skipped}");
    }
    return Ok(());
}

/// Report the health of recorded bootstrap installs: whether each file still
/// matches what the install wrote, is missing, or was changed by something else.
fn handle_bootstrap_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
        }
    }
    let installs = collect_bootstrap_installs(&game_root);
    if json
    {
        let text = serde_json::to_string_pretty(&installs)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap installs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} bootstrap install(s)", installs.len());
    for install in &installs
    {
        println!(
            "  {}: {} file(s), installed unix {}, {} changed, {} missing",
            install.mod_id,
            install.files.len(),
            install.installed_unix,
            install.changed,
            install.missing
        );
        for file in &install.files
        {
            println!("    {}: {}", file.state, file.destination);
        }
    }
    return Ok(());
}
