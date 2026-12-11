/// Byte sizes a CLI size accepts, and a percentage scale for confidence.
const KIB: u64 = 1024;
const MIB: u64 = KIB * 1024;
const GIB: u64 = MIB * 1024;
const TIB: u64 = GIB * 1024;
const PERCENT: f32 = 100.0;
/// Argument-count and index vocabulary for the save-set verbs.
const TWO_ARGUMENTS: usize = 2;
const THREE_ARGUMENTS: usize = 3;
const THIRD_ARGUMENT_INDEX: usize = 2;
fn handle_garbage_collection_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut options = GcOptions::default();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--keep" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep requires a count"))?;
                options.keep = value
                    .parse::<usize>()
                    .map_err(|_| usage_error("--keep requires a non-negative integer"))?;
            }
            "--max-bytes" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--max-bytes requires a size (e.g. 20gb)"))?;
                options.max_bytes = Some(parse_size(&value)?);
            }
            "--max-age-days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--max-age-days requires a number"))?;
                options.max_age_days = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| usage_error("--max-age-days requires a number"))?,
                );
            }
            "--trash-retention-days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--trash-retention-days requires a number"))?;
                options.trash_retention_days = value
                    .parse::<u64>()
                    .map_err(|_| usage_error("--trash-retention-days requires a number"))?;
            }
            "--permanent" => options.trash = false,
            "--dry-run" => options.dry_run = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let _run_lock = if options.dry_run {
        None
    } else {
        Some(acquire_run_lock(&game_root)?)
    };
    let report = run_gc_with(&game_root, &options)?;
    if json
    {
        let document = serde_json::json!({
            "dry_run": options.dry_run,
            "keep": options.keep,
            "max_bytes": options.max_bytes,
            "max_age_days": options.max_age_days,
            "trash": options.trash,
            "journals": report.journals.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "backups": report.backups.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "staging": report.staging.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "orphan_sources": report.orphan_sources.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "local_packages": report.local_packages.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "backup_store": report.backup_store.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "trash_batches": report.trash_batches.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "freed_bytes": report.freed_bytes,
            "expired_trash_bytes": report.expired_trash_bytes,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize gc: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if report.is_empty()
    {
        println!("nothing to collect");
    }
    else
    {
        println!(
            "{}: {}",
            if options.dry_run { "would free" } else { "freed" },
            report.summary()
        );
        for path in &report.journals
        {
            println!("  journal {}", path.display());
        }
        for path in &report.backups
        {
            println!("  backup  {}", path.display());
        }
        for path in &report.staging
        {
            println!("  staging {}", path.display());
        }
        for path in &report.orphan_sources
        {
            println!("  source  {}", path.display());
        }
        for path in &report.local_packages
        {
            println!("  local   {}", path.display());
        }
        for path in &report.backup_store
        {
            println!("  store   {}", path.display());
        }
        for batch in &report.trash_batches
        {
            println!("  trash   {}", batch.display());
        }
        if options.trash && !options.dry_run && !report.trash_batches.is_empty()
        {
            println!("restore with `trash restore <batch>`; old trash expires after {} day(s)", options.trash_retention_days);
        }
    }
    return Ok(());
}

/// Parse `10`, `512mb`, `20gb`, or `1tb` (case-insensitive) into bytes.
fn parse_size(value: &str) -> Result<u64, AppError>
{
    let lower = value.trim().to_ascii_lowercase();
    let (number, multiplier) = if let Some(number) = lower.strip_suffix("tb")
    {
        (number, TIB)
    }
    else if let Some(number) = lower.strip_suffix("gb")
    {
        (number, GIB)
    }
    else if let Some(number) = lower.strip_suffix("mb")
    {
        (number, MIB)
    }
    else if let Some(number) = lower.strip_suffix("kb")
    {
        (number, KIB)
    }
    else
    {
        (lower.as_str(), 1u64)
    };
    let parsed = number
        .trim()
        .parse::<f64>()
        .map_err(|_| usage_error("--max-bytes requires a size such as 20gb"))?;
    if !parsed.is_finite() || parsed < 0.0
    {
        return Err(usage_error("--max-bytes requires a non-negative size"));
    }
    return Ok((parsed * multiplier as f64) as u64);
}

fn handle_wrap_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("wrap needs a subcommand; try `wrap export <mod-id>`"))?;
    if subcommand != "export"
    {
        return Err(usage_error(&format!(
            "unknown wrap subcommand `{subcommand}`; expected export"
        )));
    }
    let mut id: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a path"))?,
                ));
            }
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
                    return Err(usage_error("wrap export takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("wrap export needs a mod id"))?;
    let path = export_wrap(&game_root, &id, output.as_deref())?;
    println!("wrap: {}", path.display());
    return Ok(());
}

fn handle_mod_list_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let mods = list_imported_mods(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&mods)
            .map_err(|err| AppError::Tool(format!("serialize mods: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if mods.is_empty()
    {
        println!("no imported mods");
        return Ok(());
    }
    for item in mods
    {
        println!(
            "{:<64} {:<16} {:<10} {} root(s)  {}",
            format!("{} [{}]", item.display.title, item.id),
            item.shape.as_deref().unwrap_or("-"),
            item.review.as_deref().unwrap_or("-"),
            item.roots.len(),
            if item.profiles.is_empty() {
                "(no profile)".to_string()
            } else {
                item.profiles.join(", ")
            }
        );
        if let Some(summary) = item.display.summary.as_deref()
        {
            println!("    {summary}");
        }
    }
    return Ok(());
}

fn handle_mod_info_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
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
                    return Err(usage_error("mod info takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod info needs a mod id"))?;
    let Some(item) = inspect_imported_mod(&game_root, &id)? else {
        return Err(AppError::Usage(format!("no imported mod `{id}`")));
    };
    if json
    {
        let text = serde_json::to_string_pretty(&item)
            .map_err(|err| AppError::Tool(format!("serialize mod: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("name    : {}", item.display.title);
    println!("id      : {}", item.id);
    if let Some(author) = item.display.author.as_deref()
    {
        println!("author  : {author}");
    }
    if let Some(version) = item.display.version.as_deref()
    {
        println!("version : {version}");
    }
    if let Some(page) = item.display.page_url.as_deref()
    {
        println!("page    : {page}");
    }
    if let Some(summary) = item.display.summary.as_deref()
    {
        println!("summary : {summary}");
    }
    println!("package : {}", item.package);
    if let Some(source) = &item.source_root
    {
        println!("library : {source}");
    }
    println!("shape   : {}", item.shape.as_deref().unwrap_or("(unknown)"));
    println!("review  : {}", item.review.as_deref().unwrap_or("(none)"));
    if let Some(files) = item.import_files
    {
        println!(
            "import  : {files} file(s), {}",
            item.import_bytes
                .map(human_bytes)
                .unwrap_or_else(|| "unknown".to_string())
        );
    }
    println!(
        "profiles: {}",
        if item.profiles.is_empty() {
            "(none)".to_string()
        } else {
            item.profiles.join(", ")
        }
    );
    for metadata in &item.package_metadata
    {
        let screenshot = metadata
            .screenshot
            .as_deref()
            .map(|screenshot| format!(" screenshot={screenshot}"))
            .unwrap_or_default();
        println!(
            "metadata: {} id={} version={}{screenshot} ({} declared dependency/ordering entr(y/ies))",
            metadata.format,
            metadata.id.as_deref().unwrap_or("unknown"),
            metadata.version.as_deref().unwrap_or("unknown"),
            metadata.dependencies.len()
        );
    }
    if !item.available_options.is_empty()
    {
        println!(
            "option groups (choose one with `option {} <option> on`, or `--include` at import):",
            item.id
        );
        for line in option_tree_lines(&item.available_options)
        {
            println!("  {line}");
        }
        if item.included_options.is_empty()
        {
            println!("selected: none");
        }
        else
        {
            println!("selected: {}", item.included_options.join(", "));
        }
    }
    if !item.notes.is_empty()
    {
        println!("notes:");
        for note in item.notes.iter().take(MOD_INFO_NOTE_LIMIT)
        {
            println!("  {note}");
        }
        if item.notes.len() > MOD_INFO_NOTE_LIMIT
        {
            println!("  ... and {} more", item.notes.len() - MOD_INFO_NOTE_LIMIT);
        }
    }
    if !item.readme_conflicts.is_empty()
    {
        println!("readme-declared incompatibilities:");
        for conflict in &item.readme_conflicts
        {
            println!("  {} ({})", conflict.text, conflict.evidence);
        }
    }
    if !item.manual_payloads.is_empty()
    {
        println!("manual steps:");
        for payload in &item.manual_payloads
        {
            println!("  {} [{}] — {}", payload.path, payload.tool, payload.reason);
            if let Some(group) = &payload.choice_group
            {
                println!("    choice: {group} (apply one)");
            }
            if let Some(evidence) = &payload.readme_evidence
            {
                println!("    readme: {evidence}");
            }
            print_manual_step_targets(&item, &payload.path);
        }
    }
    if !item.unreadable_manual_steps.is_empty()
    {
        println!("unreadable external-tool manifests:");
        for path in &item.unreadable_manual_steps
        {
            println!("  {path}");
        }
    }
    for root in &item.roots
    {
        println!(
            "  {} -> {} ({}; {}{})",
            root.source,
            root.target,
            root.kind,
            if root.enabled { "enabled" } else { "disabled" },
            if root.optional { ", optional" } else { "" }
        );
    }
    return Ok(());
}

const MOD_INFO_NOTE_LIMIT: usize = 20;
/// How many declared game files the text mod-info prints per OpenIV step.
const MOD_INFO_TARGET_LIMIT: usize = 8;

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

/// Report emulator profiles and detected cores.
fn print_emulator_status(game_root: &Path, json: bool) -> Result<(), AppError>
{
    let profiles = read_emulator_profiles(&state_directory(game_root));
    let detected = detect_emulators();
    if json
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
                if profile.passes_state() { " (passes {state})" } else { "" }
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
    Ok(())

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
    Ok(())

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
    return match subcommand.as_str()
    {
        "status" => print_emulator_status(&game_root, json),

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

/// List Vortex downloads, optionally filtered to one game bucket.
fn print_vortex_downloads(
    game_root: &Path,
    json: bool,
    include_extensions: bool,
    vortex_game: Option<String>,
) -> Result<(), AppError>
{
    let downloads = list_vortex_downloads(include_extensions)?;
    let wanted = vortex_game
        .clone()
        .or_else(|| vortex_game_for_root(game_root).map(str::to_string));
    let downloads: Vec<VortexDownload> = downloads
        .into_iter()
        .filter(|download| {
            wanted
                .as_deref()
                .is_none_or(|wanted| vortex_game_matches(&download.game_id, wanted))
        })
        .collect();
    if json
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
    Ok(())
}

fn handle_vortex_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("vortex needs status, list or import"))?;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut vortex_game: Option<String> = None;
    let mut include_extensions = false;
    let mut dry_run = false;
    let mut fetch_metadata = true;
    let mut match_text: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--extensions" => include_extensions = true,
            "--dry-run" => dry_run = true,
            "--no-metadata" => fetch_metadata = false,
            "--vortex-game" =>
            {
                vortex_game =
                    Some(iter.next().ok_or_else(|| usage_error("--vortex-game needs an id"))?);
            }
            "--match" =>
            {
                match_text =
                    Some(iter.next().ok_or_else(|| usage_error("--match needs text"))?);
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
                return Err(usage_error(&format!(
                    "unexpected argument `{other}`; vortex takes status, list or import"
                )));
            }
        }
    }
    return match subcommand.as_str()
    {
        "status" =>
        {
            let status = vortex_status();
            if json
            {
                print_json_report(&status)?;
            }
            else
            {
                println!("Vortex data : {}", status.root);
                println!("downloads   : {}", status.downloads_root);
                println!("present     : {}", status.exists);
                println!("archives    : {}", status.downloads);
                for (game, count) in &status.by_game
                {
                    println!("  {game:<28} {count}");
                }
            }
            Ok(())
        }
        "list" => print_vortex_downloads(&game_root, json, include_extensions, vortex_game),

        "import" =>
        {
            let report = import_vortex_downloads(
                &game_root,
                &VortexImportOptions {
                    vortex_game,
                    include_extensions,
                    dry_run,
                    fetch_metadata,
                    match_text,
                },
            )?;
            if json
            {
                print_json_report(&report)?;
            }
            else
            {
                print_vortex_import(&report, if dry_run { " (dry run)" } else { "" });
            }
            Ok(())
        }
        other =>
        {
            Err(usage_error(&format!(
                "unknown vortex subcommand `{other}`; expected status, list or import"
            )))
        }
    };
}

/// Print a Vortex import report for humans.
fn print_vortex_import(report: &VortexImportReport, suffix: &str)
{
    println!(
        "Vortex import: {} imported, {} skipped, {} failed{suffix}",
        report.imported, report.skipped, report.failed
    );
    for entry in &report.entries
    {
        println!("  [{}] {} — {}", entry.status, entry.game_id, entry.display_name);
        if let Some(error) = entry.error.as_deref()
        {
            println!("    {error}");
        }
    }
}

/// A `mod display backfill` invocation.
struct DisplayBackfillRequest<'a>
{
    game_root: &'a Path,
    json: bool,
    network: bool,
}

/// A `mod display show` invocation.
struct DisplayShowRequest<'a>
{
    game_root: &'a Path,
    json: bool,
    id: Option<String>,
}

/// A `mod display set` invocation.
struct DisplaySetRequest<'a>
{
    game_root: &'a Path,
    json: bool,
    id: Option<String>,
    name: Option<String>,
    author: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    thumbnail: Option<String>,
    clear: bool,
}

/// Write manual display overrides for one mod.
fn set_mod_display(request: DisplaySetRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let id = request.id;
    let name = request.name;
    let author = request.author;
    let summary = request.summary;
    let description = request.description;
    let thumbnail = request.thumbnail;
    let clear = request.clear;
    let id = id.ok_or_else(|| usage_error("mod display set needs a mod id"))?;
    set_mod_display_override(
        game_root,
        &id,
        ModDisplayOverride {
            display_name: name.as_deref(),
            author: author.as_deref(),
            summary: summary.as_deref(),
            description: description.as_deref(),
            thumbnail: thumbnail.as_deref(),
            clear,
        },
    )?;
    if json
    {
        print_json_report(&serde_json::json!({
            "mod": id,
            "updated": true,
            "cleared": clear,
        }))?;
    }
    else
    {
        println!("display metadata updated for {id}");
    }
    Ok(())

}

/// Print one mod's effective display fields.
fn show_mod_display(request: DisplayShowRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let id = request.id;
    let id = id.ok_or_else(|| usage_error("mod display show needs a mod id"))?;
    let state_root = state_directory(game_root);
    let config_path = state_root.join("mods").join(&id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let records = read_display_meta(&state_root);
    let meta = read_mod_meta(&state_root);
    let display =
        effective_display(&state_root, &config, records.get(&id), meta.get(&id));
    if json
    {
        print_json_report(&display)?;
    }
    else
    {
        println!("{}  [{}]", display.title, id);
        if let Some(author) = display.author.as_deref()
        {
            println!("author: {author}");
        }
        if let Some(version) = display.version.as_deref()
        {
            println!("version: {version}");
        }
        if let Some(page) = display.page_url.as_deref()
        {
            println!("page: {page}");
        }
        if let Some(summary) = display.summary.as_deref()
        {
            println!("summary: {summary}");
        }
        if let Some(description) = display.description.as_deref()
        {
            println!();
            println!("{description}");
        }
        if let Some(thumbnail) = display.thumbnail_path.as_deref()
        {
            println!();
            println!("thumbnail: {}", thumbnail.display());
        }
    }
    Ok(())

}

/// Update every mod's display record from local package/readme metadata,
/// optionally refreshing hosted metadata for confirmed sources.
fn backfill_mod_display(request: DisplayBackfillRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let network = request.network;
    let report = backfill_display_metadata(game_root)?;
    if network
    {
        let _ = refresh_display_metadata(
            game_root,
            None,
            DisplayRefreshOptions {
                network: true,
                require_confirmed: false,
                force: false,
            },
        );
    }
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!(
            "display metadata: {} updated, {} pruned, {} error(s)",
            report.updated,
            report.skipped,
            report.errors.len()
        );
        for error in report.errors
        {
            println!("  error: {error}");
        }
    }
    Ok(())

}

fn handle_mod_display_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("mod display needs show, set or backfill"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut network = false;
    let mut clear = false;
    let mut name: Option<String> = None;
    let mut author: Option<String> = None;
    let mut summary: Option<String> = None;
    let mut description: Option<String> = None;
    let mut thumbnail: Option<String> = None;
    let mut id: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--network" => network = true,
            "--clear" => clear = true,
            "--name" =>
            {
                name = Some(iter.next().ok_or_else(|| usage_error("--name needs text"))?);
            }
            "--author" =>
            {
                author = Some(iter.next().ok_or_else(|| usage_error("--author needs text"))?);
            }
            "--summary" =>
            {
                summary = Some(iter.next().ok_or_else(|| usage_error("--summary needs text"))?);
            }
            "--description" =>
            {
                description =
                    Some(iter.next().ok_or_else(|| usage_error("--description needs text"))?);
            }
            "--thumbnail" =>
            {
                thumbnail =
                    Some(iter.next().ok_or_else(|| usage_error("--thumbnail needs a path or URL"))?);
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
                if id.is_some()
                {
                    return Err(usage_error("mod display takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    return match subcommand.as_str()
    {
        "backfill" => backfill_mod_display(DisplayBackfillRequest {
            game_root: &game_root,
            json,
            network,
        }),

        "show" => show_mod_display(DisplayShowRequest {
            game_root: &game_root,
            json,
            id,
        }),

        "set" => set_mod_display(DisplaySetRequest {
            game_root: &game_root,
            json,
            id,
            name,
            author,
            summary,
            description,
            thumbnail,
            clear,
        }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown mod display subcommand `{other}`; expected show, set or backfill"
            )))
        }
    };
}

fn handle_mod_refresh_metadata_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut ids: Vec<String> = Vec::new();
    let mut all = false;
    let mut no_network = false;
    let mut force = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--no-network" => no_network = true,
            "--force" => force = true,
            "--json" => json = true,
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
            other => ids.push(other.to_string()),
        }
    }
    if !all && ids.is_empty()
    {
        return Err(usage_error(
            "mod refresh-metadata needs a mod id or --all",
        ));
    }
    let report = refresh_display_metadata(
        &game_root,
        if all { None } else { Some(&ids) },
        DisplayRefreshOptions {
            network: !no_network,
            require_confirmed: false,
            force,
        },
    )?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!(
            "metadata: {} refreshed, {} skipped, {} error(s)",
            report.refreshed.len(),
            report.skipped.len(),
            report.errors.len()
        );
        for error in report.errors
        {
            println!("  error: {error}");
        }
    }
    return Ok(());
}

fn handle_review_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let mod_id = cursor.required("mod id")?;
    let state = cursor.required("review state (approved, needs-review, or auto)")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let review = match state.to_ascii_lowercase().as_str()
    {
        "approved" | "approve" => "approved".to_string(),
        "needs-review" | "needs_review" | "review" => "needs-review".to_string(),
        "auto" => review_state_for_shape(&game_root, &mod_id),
        other => {
            return Err(usage_error(&format!(
                "unknown review state `{other}`; use approved, needs-review, or auto"
            )));
        }
    };
    let path = set_mod_config_review(&game_root, &mod_id, &review)?;
    println!("review: {review}");
    println!("mod json: {}", path.display());
    return Ok(());
}

/// The review state a fresh import would have written, based on the recorded
/// shape. A shape requiring review restores `needs-review`; anything else is
/// `auto`.
fn review_state_for_shape(game_root: &Path, mod_id: &str) -> String
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
        return "needs-review".to_string();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return "needs-review".to_string();
    };
    let shape = value
        .get("shape")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    return match shape
    {
        "direct-game-tree" | "img-pack" | "installer-payload" => "needs-review".to_string(),
        _ => "auto".to_string(),
    };
}

fn handle_deps_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut declared = false;
    let mut satisfy = false;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut write_catalog: Option<PathBuf> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--declared" => declared = true,
            "--satisfy" =>
            {
                satisfy = true;
                declared = true;
            }
            "--profile" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--profile requires a name"))?;
                profile = Some(safe_name(&value));
            }
            "--write-catalog" => {
                write_catalog = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--write-catalog requires a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if let Some(path) = write_catalog
    {
        write_catalog_template(&path)?;
        println!("wrote dependency catalog template: {}", path.display());
        println!("fill in source.url and source.sha256, then set `dependency_catalog` to this path");
    }
    if declared
    {
        let profile_name = profile.unwrap_or_else(|| read_active_profile(&game_root));
        if satisfy
        {
            let report = satisfy_declared_dependencies(&game_root, &profile_name)?;
            return print_satisfy_report(&report, OutputMode::from_json(json));
        }
        let requirements = collect_declared_requirements(&game_root, &profile_name)?;
        return print_declared_requirements(&profile_name, &requirements, OutputMode::from_json(json));
    }
    let statuses = collect_dependency_status(&game_root);
    return print_dependencies(&statuses, OutputMode::from_json(json));
}

const CROSS_KIND_ROWS_SHOWN: usize = 20;

/// Per-mod wins and losses across the profile's conflicting files, ordered by
/// who loses most, then the winner/loser pairs those losses come from.
fn print_mod_conflict_summary(profile: &str, report: &ModConflictReport)
{
    println!("profile: {profile}");
    if report.mods.is_empty()
    {
        println!("no file conflicts in this profile");
    }
    else
    {
        println!(
            "{} mod(s) share file targets (wins = this mod's copy lands; losses = another mod's copy lands; `conflicts --diff` separates byte-identical copies):",
            report.mods.len()
        );
    }
    for entry in &report.mods
    {
        let undecided = if entry.undecided > 0
        {
            format!(", {} undecided", entry.undecided)
        }
        else
        {
            String::new()
        };
        println!(
            "  {}: wins {}, loses {}{undecided}",
            entry.mod_id, entry.wins, entry.losses
        );
    }
    if !report.shadowed.is_empty()
    {
        println!(
            "{} mod(s) install no copyable file (every target they provide is won by another mod):",
            report.shadowed.len()
        );
        for shadowed in &report.shadowed
        {
            println!(
                "  {}: {} target(s), {} wins {}",
                shadowed.mod_id, shadowed.provided, shadowed.winner, shadowed.won_by_winner
            );
        }
    }
    if !report.pairs.is_empty()
    {
        println!(
            "{} mod-vs-mod pair(s) set which copy lands (swap the pair to flip the landing; `--diff` shows which copies actually differ):",
            report.pairs.len()
        );
        for pair in &report.pairs
        {
            println!(
                "  {} lands over {} for {} shared file(s)",
                pair.winner, pair.loser, pair.files
            );
        }
    }
    if report.steps.shared > 0
    {
        println!(
            "{} shared external-tool target(s): {} decided, {} undecided (apply one per target; `step-suggest --apply` records the load-order default):",
            report.steps.shared, report.steps.decided, report.steps.undecided
        );
        for provider in &report.steps.suggested_providers
        {
            println!(
                "  {} would be applied for {} undecided target(s)",
                provider.mod_id, provider.targets
            );
        }
    }
    if !report.cross_kind.is_empty()
    {
        println!(
            "{} file(s) are both copied by a mod and written by another mod's external-tool step (the step overwrites the copy; apply one):",
            report.cross_kind.len()
        );
        for collision in report.cross_kind.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
        if report.cross_kind.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                report.cross_kind.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
    if !report.bootstrap.is_empty()
    {
        println!(
            "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy them; install one provider):",
            report.bootstrap.len()
        );
        for collision in report.bootstrap.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
    }
}

fn print_declared_requirements(
    profile: &str,
    requirements: &[DeclaredRequirement],
    json: OutputMode,
) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(requirements)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if requirements.is_empty()
    {
        println!("profile `{profile}`: no package-declared dependencies");
        return Ok(());
    }
    println!("declared dependencies for profile `{profile}`:");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for requirement in requirements
    {
        *counts.entry(requirement.status.as_str()).or_default() += 1;
        print_declared_line(requirement);
    }
    let summary: Vec<String> = counts
        .iter()
        .map(|(status, count)| format!("{count} {status}"))
        .collect();
    println!(
        "{} requirement(s): {}",
        requirements.len(),
        summary.join(", ")
    );
    return Ok(());
}

fn print_satisfy_report(report: &DeclaredSatisfyReport, json: OutputMode) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "profile `{}`: {} declared requirement(s); {} provider(s) enabled, {} missing, {} version-mismatched, {} held back by a declared conflict",
        report.profile,
        report.requirements,
        report.enabled.len(),
        report.missing.len(),
        report.refused.len(),
        report.conflicting.len()
    );
    for enabled in &report.enabled
    {
        println!(
            "  enabled `{}` for {} -> {}",
            enabled.provider, enabled.dependent, enabled.dependency
        );
    }
    for requirement in &report.missing
    {
        print_declared_line(requirement);
    }
    for requirement in &report.refused
    {
        print_declared_line(requirement);
    }
    for requirement in &report.conflicting
    {
        print_declared_line(requirement);
    }
    return Ok(());
}

fn print_declared_line(requirement: &DeclaredRequirement)
{
    let version = requirement
        .version
        .as_deref()
        .map(|version| format!(" {version}"))
        .unwrap_or_default();
    let provider = requirement
        .provider
        .as_deref()
        .map(|provider| {
            format!(
                "; provider `{provider}`{}",
                if requirement.provider_enabled {
                    ""
                } else {
                    " (disabled)"
                }
            )
        })
        .unwrap_or_default();
    println!(
        "  [{}] {} {} `{}{}`{} ({})",
        requirement.status,
        requirement.dependent,
        requirement.kind,
        requirement.dependency,
        version,
        provider,
        requirement.evidence
    );
}

fn handle_fetch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut confirmed = false;
    let mut allow_unverified = false;
    let mut url: Option<String> = None;
    let mut sha256: Option<String> = None;
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => confirmed = true,
            "--allow-unverified" => allow_unverified = true,
            "--url" => {
                url = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--url requires an https URL"))?,
                );
            }
            "--sha256" => {
                sha256 = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--sha256 requires a hex digest"))?,
                );
            }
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
                    return Err(usage_error("fetch takes exactly one dependency id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("fetch needs a dependency id; run `deps` to list ids"))?;
    let path = fetch_dependency(&game_root, &id, DependencyFetch {
        confirmed,
        allow_unverified,
        url_override: url.as_deref(),
        sha_override: sha256.as_deref(),
    })?;
    println!("downloaded: {}", path.display());
    return Ok(());
}

fn handle_games_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut register = false;
    let mut forget: Option<String> = None;
    let mut roots = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--register" => register = true,
            "--forget" => {
                forget = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--forget requires an instance id"))?,
                );
            }
            "--roots" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--roots requires a path-separated list"));
                };
                roots.extend(env::split_paths(&value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if let Some(id) = forget
    {
        if unregister_instance(&id)?
        {
            println!("forgot registered instance {id}");
        }
        else
        {
            println!("no registered instance {id}");
        }
        return Ok(());
    }
    if roots.is_empty()
    {
        roots = discovery_roots(&default_game_root_path(), &load_instances());
    }
    let installs = discover_installs(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&installs)
            .map_err(|err| AppError::Tool(format!("serialize game installs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if installs.is_empty()
    {
        println!("No supported game installs found. Pass --roots <steam common folder>.");
        return Ok(());
    }
    if register
    {
        match register_installs(&installs)? {
            Some(path) => println!("registered {} installs in {}", installs.len(), path.display()),
            None => println!("could not determine a registry location; set a config path"),
        }
    }
    for install in installs
    {
        println!(
            "{} [{}] {}",
            install.display_name,
            install.adapter.as_str(),
            install.root
        );
        println!("  instance id: {}", install.id);
        for variant in &install.variants
        {
            println!(
                "  {} ({}): {}",
                variant.display_name,
                variant.id,
                variant.executables.join(", ")
            );
            if !variant.episodes.is_empty()
            {
                println!("    episodes: {}", variant.episodes.join(", "));
            }
            println!(
                "    strategies: placement={} deployment={} load-order={} conflict={} launch={} saves={} bootstrap={}",
                variant.strategies.placement,
                variant.strategies.deployment,
                variant.strategies.load_order,
                variant.strategies.conflict,
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            );
        }
    }
    return Ok(());
}

fn handle_bootstrap_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut learn = false;
    let mut game_root = None;
    let mut subcommand = "verify".to_string();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--learn" => learn = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => subcommand = other.to_string(),
        }
    }
    if subcommand != "verify"
    {
        return Err(AppError::Usage(format!(
            "unknown bootstrap subcommand `{subcommand}`; expected verify"
        )));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let report = collect_bootstrap_report(&game_root);
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap report: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("bootstrap: {}", report.game_root);
        for check in &report.checks
        {
            let status = if check.ok { "ok" } else if check.required { "MISSING" } else { "warn" };
            println!("[{status}] {}: {}", check.label, check.detail);
            if !check.ok
            {
                println!("  path: {}", check.path);
            }
        }
        println!(
            "summary: {} required error(s), {} optional warning(s)",
            report.errors, report.warnings
        );
    }
    if learn
    {
        let path = learn_bootstrap_baseline(&game_root)?;
        println!("baseline: {}", path.display());
    }
    if report.errors > 0
    {
        std::process::exit(1);
    }
    return Ok(());
}

fn handle_adopt_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut activate = false;
    let mut merge = false;
    let mut profile_name: Option<String> = None;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--activate" => activate = true,
            "--merge" => merge = true,
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile_name = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if apply
    {
        let name = profile_name.unwrap_or_else(|| {
            format!("adopted-{}", human_datetime(unix_now()).replace([':', ' '], "-"))
        });
        let _lock = acquire_run_lock(&game_root)?;
        let result = apply_adopt(
            &game_root,
            &name,
            if activate
            {
                Activation::Activate
            }
            else
            {
                Activation::LeaveInactive
            },
            if merge
            {
                ProfileMerge::Merge
            }
            else
            {
                ProfileMerge::RefuseExisting
            },
        )?;
        println!("adopted profile: {}", result.profile);
        println!(
            "matched: {}, local packages: {}, bootstrap skipped: {}, direct changes skipped: {}",
            result.matched,
            result.local,
            result.skipped_bootstrap,
            result.skipped_direct
        );
        if result.skipped_existing > 0
        {
            println!("already in profile: {}", result.skipped_existing);
        }
        if result.identity_roots > 0
        {
            println!(
                "identity roots for matched live folders: {}",
                result.identity_roots
            );
        }
        if activate
        {
            println!("active profile: {}", result.profile);
        }
        return Ok(());
    }
    let report = collect_adopt_report(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize adopt report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("adopt: {}", report.game_root);
    println!("profile: {}", report.profile);
    println!("candidate folders: {}", report.candidates.len());
    for candidate in &report.candidates
    {
        let matched = candidate
            .matched_mod
            .as_deref()
            .unwrap_or("unmatched");
        println!(
            "  {} -> {matched} ({:.0}%) {} files / {} bytes",
            candidate.folder,
            candidate.confidence * PERCENT,
            candidate.files,
            candidate.bytes
        );
        for evidence in &candidate.evidence
        {
            println!("    {evidence}");
        }
    }
    println!("bootstrap:");
    for item in &report.bootstrap
    {
        println!("  {item}");
    }
    println!("root ASIs (unmanaged): {}", report.root_asis.len());
    for item in &report.root_asis
    {
        println!("  {item}");
    }
    println!("CLEO files: {}", report.cleo_files);
    println!("direct candidates: {}", report.direct_changes.len());
    for change in &report.direct_changes
    {
        println!("  {} ({} bytes, mtime={})", change.path, change.bytes, change.mtime_unix);
    }
    for warning in &report.warnings
    {
        println!("warning: {warning}");
    }
    return Ok(());
}

fn handle_save_inspect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves inspect takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves inspect needs a save file"))?;
    let info = inspect_save_file(&path)?;
    if json
    {
        print_json_report(&info)?;
        return Ok(());
    }
    println!("save: {}", info.file);
    if let Some(slot) = info.slot
    {
        println!("slot: {slot}");
    }
    if let Some(name) = &info.save_name
    {
        if !name.is_empty()
        {
            println!("name: {name}");
        }
    }
    println!(
        "size: {} byte(s), checksum: {}",
        info.bytes,
        if info.checksum_ok { "ok" } else { "mismatch" }
    );
    println!("version: {:#010x}", info.version);
    if let Some(money) = info.money
    {
        println!("money: ${money}");
    }
    if let Some(missions) = info.mission_count
    {
        println!("missions: {missions}");
    }
    if let Some(address) = info.on_mission_address
    {
        println!("on-mission variable address: {address:#010x}");
    }
    for note in &info.confidence
    {
        println!("  {note}");
    }
    return Ok(());
}

fn handle_save_edit_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut name: Option<String> = None;
    let mut money: Option<i64> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--name" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --name requires a value"));
                };
                name = Some(value);
            }
            "--money" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --money requires a value"));
                };
                money = Some(value.parse::<i64>().map_err(|_| {
                    usage_error("saves edit --money requires an integer")
                })?);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves edit takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves edit needs a save file"))?;
    let output = output.ok_or_else(|| {
        usage_error(
            "saves edit needs --output <new-file>; the original save is never modified",
        )
    })?;
    if name.is_none() && money.is_none()
    {
        return Err(usage_error("saves edit needs --name and/or --money"));
    }
    let mut document = open_save_document(&path)?;
    if let Some(name) = name.as_deref()
    {
        document.set_name(name)?;
    }
    if let Some(money) = money
    {
        document.set_money(money)?;
    }
    let report = document.write_derived(&output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("derived: {} ({})", report.output, report.output_sha256);
    for change in &report.changes
    {
        println!("  {change}");
    }
    return Ok(());
}

fn handle_save_replay_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut check: Option<String> = None;
    let mut json = false;
    let mut simulate = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--simulate" => simulate = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
            "--check" =>
            {
                check = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--check needs a digest"))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves replay takes one trace path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves replay needs a trace path"))?;
    let trace = read_replay_trace(&path)?;
    if let Some(expected) = check.as_deref()
    {
        let normalize = |digest: &str| {
            digest
                .trim()
                .trim_start_matches("sha256:")
                .to_ascii_lowercase()
        };
        if normalize(expected) != normalize(&trace.digest)
        {
            return Err(AppError::Tool(format!(
                "replay digest mismatch: expected {expected}, found {}",
                trace.digest
            )));
        }
    }
    if let Some(output) = output.as_deref()
    {
        write_replay_jsonl(&trace, output)?;
    }
    let simulated = if simulate
    {
        Some(simulate_replay(&trace)?)
    }
    else
    {
        None
    };
    let report = replay_report(&trace, output.as_deref(), simulated);
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("trace   : {}", report.path);
        println!("profile : {}", report.profile);
        println!("events  : {}", report.events);
        println!("arrivals: {}", report.arrivals);
        println!("sticks  : {}", report.sticks);
        println!("triggers: {}", report.triggers);
        println!("pointers: {}", report.pointers);
        println!("clicks  : {}", report.clicks);
        println!("duration: {} ms", report.duration_millis);
        println!("digest  : {}", report.digest);
        if let Some(output) = report.output.as_deref()
        {
            println!("stream  : {output}");
        }
        if let Some(state) = report.simulated.as_ref()
        {
            let held = if state.held.is_empty()
            {
                "-".to_string()
            }
            else
            {
                state.held.iter().cloned().collect::<Vec<_>>().join(", ")
            };
            println!("held    : {held}");
            println!(
                "inputs  : {} sticks, {} triggers, {} clicks, {} unresolved arrivals",
                state.sticks.len(),
                state.triggers.len(),
                state.clicks,
                state.unresolved_arrivals
            );
        }
    }
    return Ok(());
}

fn handle_save_artifact_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves artifact needs inspect"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown saves artifact subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut path: Option<PathBuf> = None;
    let mut provider = "input-lab".to_string();
    let mut format: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--provider" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--provider requires a kind"));
                };
                provider = value;
            }
            "--format" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--format requires a name"));
                };
                format = Some(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error(
                        "saves artifact inspect takes one artifact path",
                    ));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| {
        usage_error("saves artifact inspect needs an artifact path")
    })?;
    let inspection = inspect_artifact(&provider, format.as_deref(), &path)?;
    if json
    {
        print_json_report(&inspection)?;
        return Ok(());
    }
    println!("artifact: {}", inspection.path);
    println!(
        "provider: {}; format: {}; kind: {}; valid: {}",
        inspection.provider,
        inspection.format.as_deref().unwrap_or("unspecified"),
        inspection.kind,
        inspection.valid
    );
    if let Some(trace) = &inspection.trace
    {
        println!(
            "trace: profile {}; {} arrival(s), {} stick(s), {} trigger(s), {} pointer(s), {} click(s){}",
            trace.profile,
            trace.arrivals,
            trace.sticks,
            trace.triggers,
            trace.pointers,
            trace.clicks,
            trace
                .duration_millis
                .map(|millis| format!(", {millis} ms span"))
                .unwrap_or_default()
        );
    }
    if let Some(state) = &inspection.emulator
    {
        println!(
            "state: {} byte(s){}{}{}",
            state.bytes,
            state
                .container
                .as_deref()
                .map(|container| format!(", {container} container"))
                .unwrap_or_default(),
            state
                .core
                .as_deref()
                .map(|core| format!(", core {core}"))
                .unwrap_or_default(),
            state
                .entries
                .map(|entries| format!(", {entries} entry/entries"))
                .unwrap_or_default()
        );
        if let Some(marker) = &state.version_marker
        {
            println!("  version marker: {marker}");
        }
        if let Some(version) = &state.state_version
        {
            println!("  state version: {version}");
        }
        if let Some(layout) = &state.layout_sha256
        {
            println!("  layout: {layout}");
        }
        for memory in &state.memory_entries
        {
            println!("  memory: {} ({} bytes)", memory.name, memory.bytes);
        }
        if let Some(context) = &inspection.emulator_context
        {
            println!(
                "  context: core {}{}, system {}, determinism {}",
                context.core_id,
                context
                    .core_version
                    .as_deref()
                    .map(|version| format!(" {version}"))
                    .unwrap_or_default(),
                context.system.as_deref().unwrap_or("unknown"),
                context.determinism.as_deref().unwrap_or("unknown")
            );
            if let Some(image) = &context.image_sha256
            {
                println!("    image: {image}");
            }
            if let Some(config) = &context.config_sha256
            {
                println!("    config: {config}");
            }
        }
    }
    for note in &inspection.notes
    {
        println!("  {note}");
    }
    if !inspection.valid
    {
        return Err(AppError::Usage(format!(
            "artifact {} failed format validation",
            path.display()
        )));
    }
    return Ok(());
}

/// Report the runtime bridge's handshake state.
fn save_runtime_status(game_root: &Path, json: bool, profile: &str, positional: &[String]) -> Result<(), AppError>
{
    if !positional.is_empty()
    {
        return Err(usage_error("saves runtime status takes no positional argument"));
    }
    let status = runtime_bridge_status(game_root, Some(profile));
    if json
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("bridge: {}", status.path);
    println!(
        "present: {}; valid: {}; alive: {}; stale: {}; active: {}",
        status.present, status.valid, status.alive, status.stale, status.active
    );
    if let Some(adapter) = &status.adapter
    {
        println!(
            "adapter: {adapter}; pid: {}; heartbeat age: {}",
            status.pid.map(|pid| pid.to_string()).unwrap_or_else(|| "?".to_string()),
            status
                .heartbeat_age_secs
                .map(|age| format!("{age}s"))
                .unwrap_or_else(|| "?".to_string())
        );
    }
    if !status.capabilities.is_empty()
    {
        println!("capabilities: {}", status.capabilities.join(", "));
    }
    for note in &status.notes
    {
        println!("  {note}");
    }
    Ok(())

}

/// Ask the running game's bridge to capture its runtime state.
struct SaveRuntimeRequestOptions<'a>
{
    game_root: &'a Path,
    json: bool,
    profile: &'a str,
    reason: &'a str,
    make_active: bool,
    positional: &'a [String],
}

fn save_runtime_request(options: SaveRuntimeRequestOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let profile = options.profile;
    let reason = options.reason;
    let make_active = options.make_active;
    let positional = options.positional;
    if positional.len() != 1
    {
        return Err(usage_error(
            "saves runtime request needs one save-set name",
        ));
    }
    let report = request_runtime_capture(RuntimeCaptureSpec {
        game_root,
        profile,
        save_set: &positional[0],
        reason,
        make_active,
    })?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("runtime capture request: {}", report.request.id);
    println!("request file: {}", report.path);
    println!("staging directory: {}", report.request.artifact_root);
    println!(
        "the bridge must write its response to the runtime responses directory"
    );
    Ok(())

}

/// Ingest the bridge's response as a save-set revision.
fn save_runtime_ingest(game_root: &Path, json: bool, positional: &[String]) -> Result<(), AppError>
{
    if positional.len() != 1
    {
        return Err(usage_error("saves runtime ingest needs one request id"));
    }
    let report = ingest_runtime_response(game_root, &positional[0])?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "ingested runtime capture {} as revision {}{}",
        report.request_id,
        report.revision,
        if report.made_active { " (active)" } else { "" }
    );
    println!(
        "artifact: {} ({}); format: {}",
        report.artifact_root,
        report.sha256,
        report.format.as_deref().unwrap_or("unspecified")
    );
    Ok(())

}

fn handle_save_runtime_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter.next().ok_or_else(|| {
        usage_error("saves runtime needs status, request or ingest")
    })?;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut reason = "runtime bridge capture".to_string();
    let mut make_active = false;
    let mut json = false;
    let mut positional = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--active" => make_active = true,
            "--reason" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--reason requires text"));
                };
                reason = value;
            }
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    match subcommand.as_str()
    {
        "status" => save_runtime_status(&game_root, json, &profile, &positional),

        "request" => save_runtime_request(SaveRuntimeRequestOptions {
            game_root: &game_root,
            json,
            profile: &profile,
            reason: &reason,
            make_active,
            positional: &positional,
        }),

        "ingest" => save_runtime_ingest(&game_root, json, &positional),

        other =>
        {
            Err(usage_error(&format!(
                "unknown saves runtime subcommand `{other}`; expected status, request or ingest"
            )))
        }
    }
}

/// Restore a snapshot after the confirmation and lock, then report the result.
struct SaveRestoreCommandOptions<'a>
{
    game_root: &'a Path,
    policy: &'a ResolvedSavePolicy,
    positional: &'a [String],
    yes: bool,
    force: bool,
}

fn restore_saves_command(options: SaveRestoreCommandOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let policy = options.policy;
    let positional = options.positional;
    let yes = options.yes;
    let force = options.force;
    let selector = positional.get(1).ok_or_else(|| {
        usage_error("saves restore needs a snapshot id or directory")
    })?;
    if !yes
    {
        return Err(usage_error(
            "saves restore overwrites live saves; re-run with --yes (and --force if newer)",
        ));
    }
    let _lock = acquire_run_lock(game_root)?;
    let result = restore_save_snapshot(game_root, policy, selector, ForceMode::from_force(force))?;
    println!("restored snapshot: {}", result.snapshot);
    println!("files restored   : {}", result.restored);
    if let Some(safety) = &result.safety_snapshot
    {
        println!("pre-restore copy : {safety}");
    }
    return Ok(());
}

/// Print the resolved save policy for the active profile.
fn print_saves_policy(profile: &str, policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    println!("profile: {profile}");
    println!("mode: {}", policy.mode.label());
    println!(
        "save root: {}",
        policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(not found)".to_string())
    );
    println!("backup dir: {}", policy.backup_dir.display());
    println!("retention: {}", policy.retention);
    return Ok(());
}

fn handle_saves_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // Save sets and managed sessions have their own flag grammar; dispatch them
    // before the legacy save-policy parser so new flags are not rejected.
    if let Some(first) = arguments.first()
    {
        if first == "inspect"
        {
            return handle_save_inspect_command(arguments.into_iter().skip(1).collect());
        }
        if first == "edit"
        {
            return handle_save_edit_command(arguments.into_iter().skip(1).collect());
        }
        if first == "artifact"
        {
            return handle_save_artifact_command(arguments.into_iter().skip(1).collect());
        }
        if first == "runtime"
        {
            return handle_save_runtime_command(arguments.into_iter().skip(1).collect());
        }
        if first == "replay"
        {
            return handle_save_replay_command(arguments.into_iter().skip(1).collect());
        }
        if first == "set"
        {
            return handle_save_set_command(arguments.into_iter().skip(1).collect());
        }
        if first == "session"
        {
            return handle_save_session_command(arguments.into_iter().skip(1).collect());
        }
    }
    let mut subcommand = "history".to_string();
    let mut game_root = None;
    let mut profile = None;
    let mut overrides = SavePolicyOverrides::default();
    let mut positional = Vec::new();
    let mut force = false;
    let mut yes = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--yes" => yes = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile = Some(safe_name(&value));
            }
            "--save-root" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-root requires a path"));
                };
                overrides.save_root = Some(PathBuf::from(value));
            }
            "--save-backup" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup requires off|snapshot|prompt"));
                };
                overrides.mode = Some(SaveBackupMode::from_name(&value).ok_or_else(|| {
                    usage_error("--save-backup requires off|snapshot|prompt")
                })?);
            }
            "--save-backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup-dir requires a path"));
                };
                overrides.backup_dir = Some(PathBuf::from(value));
            }
            "--save-retention" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-retention requires a count"));
                };
                overrides.retention = Some(value.parse::<usize>().map_err(|_| {
                    usage_error("--save-retention requires a positive integer")
                })?);
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    if let Some(first) = positional.first()
    {
        subcommand = first.clone();
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let policy = resolve_save_policy(&game_root, &profile, &overrides);
    match subcommand.as_str()
    {
        "discover" => return print_saves_discovery(&policy),
        "snapshot" => {
            let snapshot = snapshot_saves(&game_root, &profile, &policy, "manual")?;
            match snapshot
            {
                Some(snapshot) => println!("snapshot: {}", snapshot.directory),
                None => println!("snapshot: none (disabled or no save files)"),
            }
            return Ok(());
        }
        "history" => return print_saves_history(&game_root),
        "record" => {
            let recorded = record_current_saves(&game_root, &profile, &policy)?;
            println!("recorded {recorded} save(s) for profile {profile}");
            return Ok(());
        }
        "restore" => restore_saves_command(SaveRestoreCommandOptions {
            game_root: &game_root,
            policy: &policy,
            positional: &positional,
            yes,
            force,
        }),

        "prune" => {
            prune_save_snapshots(&policy, &profile)?;
            println!("pruned profile {profile}: {}", policy.backup_dir.display());
            return Ok(());
        }
        "policy" => print_saves_policy(&profile, &policy),

        other => {
            return Err(AppError::Usage(format!(
                "unknown saves subcommand `{other}`; expected discover, snapshot, history, record, restore, prune, or policy"
            )));
        }
    }
}

/// Resolve the live save roots for a profile or an explicit root. Save sets are
/// single-root for now, but the manifest format already carries a root list.
type ResolvedSaveRoots = (Vec<(String, PathBuf)>, Option<String>, String);

fn save_roots_for_command(
    game_root: &Path,
    profile: Option<&str>,
    save_roots: &[PathBuf],
) -> Result<ResolvedSaveRoots, AppError>
{
    let profile_name = profile
        .map(safe_name)
        .unwrap_or_else(|| read_active_profile(game_root));
    let policy = resolve_save_policy(game_root, &profile_name, &SavePolicyOverrides::default());
    let adapter = policy.adapter.map(|adapter| adapter.as_str().to_string());
    if !save_roots.is_empty()
    {
        // Roots are positional; labels are stable and only used for evidence.
        let roots = save_roots
            .iter()
            .enumerate()
            .map(|(index, path)| {
                (
                    if index == 0
                    {
                        "saves".to_string()
                    }
                    else
                    {
                        format!("saves-{}", index + 1)
                    },
                    path.clone(),
                )
            })
            .collect();
        return Ok((roots, adapter, profile_name));
    }
    let root = policy
        .save_root
        .clone()
        .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())
        .ok_or_else(|| {
            usage_error(
                "no save root resolved; pass --save-root or configure the save policy",
            )
        })?;
    return Ok((vec![("saves".to_string(), root)], adapter, profile_name));
}

fn save_root_sources(roots: &[(String, PathBuf)]) -> Vec<SaveRootSource<'_>>
{
    return roots
        .iter()
        .map(|(label, path)| SaveRootSource {
            label: label.as_str(),
            path: path.as_path(),
        })
        .collect();
}

/// The parsed options one save-set subcommand runs on.
struct SaveSetCommandOptions
{
    profile: Option<String>,
    save_roots: Vec<PathBuf>,
    description: Option<String>,
    label_text: Option<String>,
    tags: Vec<String>,
    capture_provider: Option<String>,
    capture_format: Option<String>,
    artifact_path: Option<PathBuf>,
    from_set: Option<String>,
    revision: Option<String>,
    positional: Vec<String>,
    game_root: PathBuf,
    json: bool,
    reason: String,
    from_live: bool,
    empty: bool,
    clear: bool,
    dry_run: bool,
}

/// One `saves set providers` invocation.
fn save_set_providers(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let json = options.json;

            let providers = capture_provider_descriptors();
            if json
            {
                print_json_report(&providers)?;
                return Ok(());
            }
            for provider in providers
            {
                let mut capabilities = Vec::new();
                if provider.file_state
                {
                    capabilities.push("file state");
                }
                if provider.transient_state
                {
                    capabilities.push("transient state");
                }
                if provider.machine_state
                {
                    capabilities.push("machine state");
                }
                if provider.restore
                {
                    capabilities.push("restorable");
                }
                println!(
                    "{:<10} {} [{}] — {}",
                    provider.kind,
                    provider.display,
                    capabilities.join(", "),
                    provider.notes
                );
            }
            Ok(())
        
}

/// One `saves set list` invocation.
fn save_set_list(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _description = options.description;
    let _revision = options.revision;
    let game_root = options.game_root;
    let json = options.json;

            let sets = list_save_sets(&game_root)?;
            if json
            {
                print_json_report(&sets)?;
                return Ok(());
            }
            if sets.is_empty()
            {
                println!("(no save sets)");
            }
            for set in sets
            {
                println!(
                    "{}: {} revision(s), active {}{}",
                    set.name,
                    set.revisions,
                    set.active.as_deref().unwrap_or("(none)"),
                    set.description
                        .as_deref()
                        .map(|description| format!(" — {description}"))
                        .unwrap_or_default()
                );
            }
            Ok(())
        
}

/// One `saves set create` invocation.
fn save_set_create(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let description = options.description;
    let from_set = options.from_set;
    let revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let from_live = options.from_live;
    let empty = options.empty;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set create needs a name"))?;
            if positional.len() > 1
            {
                return Err(usage_error("saves set create takes one name"));
            }
            if from_live && (from_set.is_some() || empty)
            {
                return Err(usage_error(
                    "--from-live cannot be combined with --from-set or --empty",
                ));
            }
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let source = if let Some(set) = from_set.as_deref()
            {
                NewSaveSetSource::FromSet {
                    set,
                    revision: revision.as_deref(),
                }
            }
            else if empty
            {
                NewSaveSetSource::Empty(&sources)
            }
            else
            {
                NewSaveSetSource::Live(&sources)
            };
            let created =
                create_save_set(&game_root, name, description.as_deref(), source)?;
            if json
            {
                print_json_report(&created)?;
                return Ok(());
            }
            println!(
                "created save set {} ({} revision(s))",
                created.name, created.revisions
            );
            Ok(())
        
}

/// One `saves set link` invocation.
fn save_set_link(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set link needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            }
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --artifact <path>")
            })?;
            let artifact = link_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &SaveArtifactLink {
                    provider,
                    format: capture_format.as_deref(),
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&artifact)?;
                return Ok(());
            }
            println!(
                "linked {} artifact {} ({}) to revision {}",
                artifact.provider,
                artifact.path,
                artifact.sha256,
                positional[1]
            );
            Ok(())
        
}

/// One `saves set unlink` invocation.
fn save_set_unlink(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set unlink needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            }
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --artifact <path>")
            })?;
            unlink_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &SaveArtifactKey {
                    provider,
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&serde_json::json!({
                    "unlinked": true,
                    "revision": positional[1],
                    "provider": provider,
                }))?;
                return Ok(());
            }
            println!(
                "unlinked {provider} artifact {} from revision {}",
                artifact_path.display(),
                positional[1]
            );
            Ok(())
        
}

/// One `saves set diff` invocation.
fn save_set_diff(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() < TWO_ARGUMENTS || positional.len() > THREE_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set diff needs <set> <revision> [revision]",
                ));
            }
            let name = &positional[0];
            let from = &positional[1];
            let to = if let Some(to) = positional.get(THIRD_ARGUMENT_INDEX)
            {
                to.clone()
            }
            else
            {
                read_save_set_index(&game_root, name)?
                    .active
                    .ok_or_else(|| usage_error("the set has no active revision to compare with"))?
            };
            let diff = diff_save_revisions(&game_root, name, from, &to)?;
            if json
            {
                print_json_report(&diff)?;
                return Ok(());
            }
            println!("diff {}: {} -> {}", diff.save_set, diff.from, diff.to);
            if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
            {
                let field = |label: &str, left: String, right: String| {
                    if left != right
                    {
                        println!("  {label}: {left} -> {right}");
                    }
                };
                field(
                    "money",
                    before
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                );
                field(
                    "missions",
                    before
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                );
            }
            for root in &diff.roots
            {
                println!(
                    "  root {}: +{} -{} ~{} ={}",
                    root.label,
                    root.added.len(),
                    root.removed.len(),
                    root.changed.len(),
                    root.unchanged
                );
                for file in &root.added
                {
                    println!("    + {}", file.path);
                }
                for file in &root.removed
                {
                    println!("    - {}", file.path);
                }
                for change in &root.changed
                {
                    println!(
                        "    ~ {} ({} -> {} bytes)",
                        change.path, change.from_bytes, change.to_bytes
                    );
                }
            }
            Ok(())
        
}

/// One `saves set import` invocation.
fn save_set_import(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;
    let clear = options.clear;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set import needs <set> <snapshot-directory>",
                ));
            }
            let source = std::path::PathBuf::from(&positional[1]);
            let imported = import_save_revision(ImportSaveRevision {
                game_root: &game_root,
                save_set: &positional[0],
                source_root: &source,
                reason: &reason,
                source_label: "import",
                label: label_text.as_deref(),
                tags: &tags,
                provider: capture_provider.as_deref(),
                format: capture_format.as_deref(),
                make_active: !clear,
            })?;
            if json
            {
                print_json_report(&imported)?;
                return Ok(());
            }
            println!(
                "imported {} into {} ({} file(s)){}{}",
                imported.id,
                positional[0],
                imported.file_count,
                imported
                    .label
                    .as_deref()
                    .map(|label| format!(" — {label}"))
                    .unwrap_or_default(),
                if imported.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", imported.tags.join(", "))
                }
            );
            Ok(())
        
}

/// One `saves set gc` invocation.
fn save_set_gc(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let dry_run = options.dry_run;

            if !positional.is_empty()
            {
                return Err(usage_error("saves set gc takes no arguments"));
            }
            let report = prune_save_objects(&game_root, DryRun::from_dry_run(dry_run))?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "save objects: {} total, {} byte(s) unreferenced, {} removed; orphan revision \
                 directories removed: {}{}",
                report.objects,
                report.bytes,
                report.removed,
                report.orphan_revisions,
                if report.dry_run { " (dry run)" } else { "" }
            );
            Ok(())
        
}

/// One `saves set label` invocation.
fn save_set_label(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let clear = options.clear;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set label needs <set> <revision>",
                ));
            }
            let updated = label_save_revision(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &RevisionLabel {
                    label: label_text.as_deref(),
                    tags: &tags,
                    clear,
                },
            )?;
            if json
            {
                print_json_report(&updated)?;
                return Ok(());
            }
            println!(
                "{}: label {}{}",
                updated.id,
                updated.label.as_deref().unwrap_or("(none)"),
                if updated.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", updated.tags.join(", "))
                }
            );
            Ok(())
        
}

/// One `saves set capture` invocation.
fn save_set_capture(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set capture needs a name"))?;
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let captured = capture_save_set(CaptureRequest {
                game_root: &game_root,
                name,
                roots: &sources,
                reason: &reason,
                source: "live",
                make_active: true,
                options: CaptureOptions::default(),
            })?;
            if json
            {
                print_json_report(&captured)?;
                return Ok(());
            }
            println!(
                "captured {} ({} file(s))",
                captured.id, captured.file_count
            );
            Ok(())
        
}

/// One `saves set branch` invocation.
fn save_set_branch(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let description = options.description;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != THREE_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set branch needs <set> <revision> <new-name>",
                ));
            }
            let branched = branch_save_set(BranchSaveSet {
                game_root: &game_root,
                from: &positional[0],
                revision: &positional[1],
                new_name: &positional[THIRD_ARGUMENT_INDEX],
                description: description.as_deref(),
            })?;
            if json
            {
                print_json_report(&branched)?;
                return Ok(());
            }
            println!("branched into save set {}", branched.name);
            Ok(())
        
}

/// One `saves set bind` invocation.
fn save_set_bind(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _profile = options.profile;
    let positional = options.positional;
    let game_root = options.game_root;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error("saves set bind needs <profile> <set>"));
            }
            if !save_set_exists(&game_root, &positional[1])
            {
                return Err(usage_error(&format!(
                    "save set `{}` does not exist",
                    positional[1]
                )));
            }
            set_profile_save_set(
                &game_root,
                &safe_name(&positional[0]),
                Some(&positional[1]),
            )?;
            println!(
                "{} now uses save set {}",
                positional[0], positional[1]
            );
            Ok(())
        
}

fn handle_save_set_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves set needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut profile: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut description: Option<String> = None;
    let mut reason = "manual capture".to_string();
    let mut label_text: Option<String> = None;
    let mut tags: Vec<String> = Vec::new();
    let mut capture_provider: Option<String> = None;
    let mut capture_format: Option<String> = None;
    let mut artifact_path: Option<PathBuf> = None;
    let mut from_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut from_live = false;
    let mut empty = false;
    let mut clear = false;
    let mut dry_run = false;
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--from-live" => from_live = true,
            "--empty" => empty = true,
            "--clear" => clear = true,
            "--dry-run" => dry_run = true,
            "--description" => {
                description = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--description needs text"))?,
                );
            }
            "--reason" => {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--label" => {
                label_text = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--label needs text"))?,
                );
            }
            "--tag" => {
                tags.push(
                    iter.next()
                        .ok_or_else(|| usage_error("--tag needs text"))?,
                );
            }
            "--provider" => {
                capture_provider = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--provider needs a name"))?,
                );
            }
            "--format" => {
                capture_format = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--format needs a name"))?,
                );
            }
            "--artifact" => {
                artifact_path = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--artifact needs a path"))?,
                ));
            }
            "--from-set" => {
                from_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from-set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
            }
            "--save-root" => {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root needs a path"))?,
                ));
            }
            GAME_FLAG => {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            PROFILE_FLAG => {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?,
                ));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "providers" => save_set_providers(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "list" => save_set_list(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "create" => save_set_create(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "show" => {
            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set show needs a name"))?;
            return show_save_set(&game_root, name, OutputMode::from_json(json));
        }
        "link" => save_set_link(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unlink" => save_set_unlink(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "diff" => save_set_diff(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "import" => save_set_import(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "gc" => save_set_gc(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "label" => save_set_label(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "capture" => save_set_capture(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "branch" => save_set_branch(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "bind" => save_set_bind(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unbind" => {
            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set unbind needs a profile"))?;
            if clear || positional.len() == 1
            {
                set_profile_save_set(&game_root, &safe_name(name), None)?;
                println!("{name} no longer binds a save set");
                return Ok(());
            }
            Err(usage_error("saves set unbind takes one profile"))
        }
        other => Err(usage_error(&format!(
            "unknown saves set subcommand `{other}`; expected list, create, show, capture, import, branch, label, bind, unbind, or gc"
        ))),
    };
}

/// Print one save set's revisions, as JSON or as the human report.
fn show_save_set(game_root: &std::path::Path, name: &str, json: OutputMode) -> Result<(), AppError>
{
    let index = read_save_set_index(game_root, name)?;
    if json.is_json()
    {
        print_json_report(&index)?;
        return Ok(());
    }
    println!("save set: {}", index.name);
    println!("active: {}", index.active.as_deref().unwrap_or("(none)"));
    for revision in &index.revisions
    {
        let provider = revision
            .capture_provider
            .as_deref()
            .filter(|provider| *provider != "save-file")
            .map(|provider| {
                format!(
                    " via {provider}{}",
                    revision
                        .capture_format
                        .as_deref()
                        .map(|format| format!(" ({format})"))
                        .unwrap_or_default()
                )
            })
            .unwrap_or_default();
        println!(
            "  {} {} [{}] {} file(s) {}{}{}{}{}",
            revision.id,
            revision.reason,
            revision.source,
            revision.file_count,
            human_bytes(revision.total_bytes),
            revision
                .label
                .as_deref()
                .map(|label| format!(" — {label}"))
                .unwrap_or_default(),
            if revision.tags.is_empty()
            {
                String::new()
            }
            else
            {
                format!(" [{}]", revision.tags.join(", "))
            },
            provider,
            revision
                .parent
                .as_deref()
                .map(|parent| format!(" parent {parent}"))
                .unwrap_or_default()
        );
        if !revision.linked_artifacts.is_empty()
        {
            println!(
                "    artifacts: {}",
                revision
                    .linked_artifacts
                    .iter()
                    .map(|artifact| format!("{} ({})", artifact.provider, artifact.sha256))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        if let Some(metadata) = &revision.save_metadata
        {
            println!(
                "    save: {}{}{}{}",
                metadata
                    .name
                    .as_deref()
                    .map(|name| format!("{name}, "))
                    .unwrap_or_default(),
                metadata
                    .money
                    .map(|money| format!("${money}, "))
                    .unwrap_or_default(),
                metadata
                    .missions
                    .map(|missions| format!("{missions} mission(s)"))
                    .unwrap_or_default(),
                if metadata.checksum_ok {
                    ""
                } else {
                    " (checksum mismatch)"
                }
            );
        }
    }
    return Ok(());
}

/// The parsed options one save-session subcommand runs on.
struct SaveSessionCommandOptions
{
    save_set: Option<String>,
    revision: Option<String>,
    profile: Option<String>,
    session_id: Option<String>,
    save_roots: Vec<PathBuf>,
    game_root: PathBuf,
    json: bool,
    backend: String,
    accept_live: bool,
    allow_cloud: bool,
    keep_live: bool,
}

/// One `save_session begin` invocation.
fn save_session_begin(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let save_set = options.save_set;
    let revision = options.revision;
    let profile = options.profile;
    let _session_id = options.session_id;
    let save_roots = options.save_roots;
    let game_root = options.game_root;
    let json = options.json;
    let backend = options.backend;
    let accept_live = options.accept_live;
    let allow_cloud = options.allow_cloud;

            let set = save_set
                .as_deref()
                .ok_or_else(|| usage_error("saves session begin needs --set <name>"))?;
            let (roots, adapter, profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let session = begin_save_session(BeginSaveSession {
                game_root: &game_root,
                save_set: set,
                revision: revision.as_deref(),
                profile: &profile_name,
                adapter: adapter.as_deref(),
                backend: &backend,
                roots: &sources,
                accept_external: accept_live,
                allow_cloud,
            })?;
            if json
            {
                print_json_report(&session)?;
                return Ok(());
            }
            println!("session: {}", session.session_id);
            println!("save set: {}", session.save_set);
            println!("revision: {}", session.revision);
            println!("state: {}", session.state);
            for note in &session.notes
            {
                println!("note: {note}");
            }
            Ok(())
        
}

/// One `save_session end` invocation.
fn save_session_end(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let keep_live = options.keep_live;

            let ended = end_save_session(
                &game_root,
                session_id.as_deref(),
                if keep_live
                {
                    LiveSaves::Keep
                }
                else
                {
                    LiveSaves::Restore
                },
            )?;
            if json
            {
                print_json_report(&ended)?;
                return Ok(());
            }
            println!("session: {}", ended.session_id);
            println!("captured revision: {}", ended.captured_revision);
            if let Some(diff) = &ended.save_diff
            {
                println!(
                    "save changes: +{} -{} ~{} ({} unchanged)",
                    diff.added, diff.removed, diff.changed, diff.unchanged
                );
                if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
                {
                    println!(
                        "progress: money {} -> {}, missions {} -> {}",
                        before
                            .money
                            .map(|money| format!("${money}"))
                            .unwrap_or_else(|| "?".to_string()),
                        after
                            .money
                            .map(|money| format!("${money}"))
                            .unwrap_or_else(|| "?".to_string()),
                        before
                            .missions
                            .map(|missions| missions.to_string())
                            .unwrap_or_else(|| "?".to_string()),
                        after
                            .missions
                            .map(|missions| missions.to_string())
                            .unwrap_or_else(|| "?".to_string())
                    );
                }
            }
            if ended.live_restored
            {
                println!("restored {} live file(s)", ended.restored_files);
            }
            else
            {
                println!("left the save set materialized");
            }
            Ok(())
        
}

/// One `save_session recover` invocation.
fn save_session_recover(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;

            let reports = recover_save_sessions(&game_root)?;
            if json
            {
                print_json_report(&reports)?;
                return Ok(());
            }
            if reports.is_empty()
            {
                println!("no interrupted save session");
            }
            for report in reports
            {
                println!(
                    "{}: restored={} recovered={}{}",
                    report.session_id,
                    report.live_restored,
                    report.recovered_revision.as_deref().unwrap_or("(none)"),
                    if report.notes.is_empty()
                    {
                        String::new()
                    }
                    else
                    {
                        format!(" ({})", report.notes.join("; "))
                    }
                );
            }
            Ok(())
        
}

/// One `save_session list` invocation.
fn save_session_list(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _save_set = options.save_set;
    let _revision = options.revision;
    let _session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let _backend = options.backend;

            let sessions = list_sessions(&game_root);
            if json
            {
                print_json_report(&sessions)?;
                return Ok(());
            }
            if sessions.is_empty()
            {
                println!("(no save sessions)");
            }
            for session in sessions
            {
                println!(
                    "{} {} set={} revision={} state={}{}{}",
                    session.session_id,
                    session.backend,
                    session.save_set,
                    session.revision,
                    session.state,
                    session
                        .game.exit_code
                        .map(|code| format!(" exit={code}"))
                        .unwrap_or_default(),
                    session
                        .result_diff
                        .as_ref()
                        .map(|diff| format!(
                            " +{} ~{} -{} save file(s)",
                            diff.added, diff.changed, diff.removed
                        ))
                        .unwrap_or_default()
                );
            }
            Ok(())
        
}

fn handle_save_session_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves session needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut save_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut backend = "environment".to_string();
    let mut session_id: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut keep_live = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--keep-live" => keep_live = true,
            "--set" => {
                save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
            }
            "--session" => {
                session_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--session needs an id"))?,
                );
            }
            "--backend" => {
                backend = iter
                    .next()
                    .ok_or_else(|| usage_error("--backend needs a name"))?;
            }
            "--save-root" => {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root needs a path"))?,
                ));
            }
            GAME_FLAG => {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            PROFILE_FLAG => {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?,
                ));
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    return match subcommand.as_str()
    {
        "begin" => save_session_begin(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "end" => save_session_end(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "recover" => save_session_recover(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "list" => save_session_list(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        other => Err(usage_error(&format!(
            "unknown saves session subcommand `{other}`; expected begin, end, recover, or list"
        ))),
    };
}

fn print_saves_discovery(policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    let root = discover_save_root_for_adapter(policy.adapter, policy.save_root.as_deref())?;
    println!("save root: {}", root.display());
    let saves = scan_saves_for_adapter(&root, policy.adapter)?;
    if saves.is_empty()
    {
        println!("(no GTASAsf*.b saves)");
        return Ok(());
    }
    for save in saves
    {
        println!(
            "  {} slot={} {} bytes mtime={}",
            save.name,
            save.slot
                .map(|slot| slot.to_string())
                .unwrap_or_else(|| "?".to_string()),
            save.size,
            save.mtime_unix
        );
    }
    return Ok(());
}

fn print_saves_history(game_root: &Path) -> Result<(), AppError>
{
    let records = save_history(game_root);
    // Restores are their own append-only log; showing them with the snapshots
    // makes a restore (and the safety snapshot taken before it) auditable.
    let restores = restore_history(game_root);
    if records.is_empty() && restores.is_empty()
    {
        println!("(no save provenance recorded)");
        return Ok(());
    }
    let pruned = records
        .iter()
        .filter(|record| record.get("available") == Some(&serde_json::Value::Bool(false)))
        .count();
    for record in records
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    for record in restores
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    print_pruned_snapshot_note(pruned);
    return Ok(());
}

fn handle_last_run_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if json
    {
        let report = collect_doctor_report(&game_root)?;
        let value = serde_json::json!({
            "journal": report.latest_journal,
            "outcome": report.last_run,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize last run: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    return print_last_run(&game_root);
}

/// The parsed options one `backup` subcommand runs on.
struct BackupCommandRequest<'a>
{
    target: StateBackupTarget<'a>,
    json: bool,
    id: Option<String>,
    reason: String,
    yes: bool,
    keep: Option<usize>,
    orphans: bool,
}

/// One `backup create` invocation.
fn backup_create(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let _id = options.id;
    let reason = options.reason;
    let target = options.target;

            let reason = if reason.trim().is_empty()
            {
                "manual"
            }
            else
            {
                reason.as_str()
            };
            let entry = create_state_backup(target, reason, "manual")?;
            if json
            {
                print_json_report(&entry)?;
                return Ok(());
            }
            println!(
                "backup {}: {} file(s), {} byte(s), {}",
                entry.id, entry.files, entry.bytes, entry.reason
            );
            Ok(())
        
}

/// One `backup list` invocation.
fn backup_list(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let _reason = options.reason;
    let target = options.target;

            if id.is_some()
            {
                return Err(usage_error("backup list takes no snapshot id"));
            }
            let entries = list_state_backups(target)?;
            if json
            {
                print_json_report(&entries)?;
                return Ok(());
            }
            if entries.is_empty()
            {
                println!("no state backups");
                return Ok(());
            }
            for entry in entries
            {
                println!(
                    "{}  {}  {} file(s), {} byte(s)  {}",
                    entry.id,
                    if entry.in_progress { "INCOMPLETE" } else { "ok" },
                    entry.files,
                    entry.bytes,
                    entry.reason
                );
                if let Some(error) = entry.error
                {
                    println!("  error: {error}");
                }
            }
            Ok(())
        
}

/// One `backup verify` invocation.
fn backup_verify(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup verify needs a snapshot id"))?;
            let report = verify_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "backup {id}: {}{}",
                if report.ok { "ok" } else { "DAMAGED" },
                if report.in_progress { " (interrupted)" } else { "" }
            );
            for path in report.missing
            {
                println!("  missing: {path}");
            }
            for path in report.corrupt
            {
                println!("  corrupt: {path}");
            }
            Ok(())
        
}

/// One `backup restore` invocation.
fn backup_restore(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let yes = options.yes;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup restore needs a snapshot id"))?;
            if !yes
            {
                return Err(usage_error(
                    "backup restore replaces manager state; re-run with --yes",
                ));
            }
            let report = restore_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "restored {} file(s), removed {}{}; pre-restore backup {}",
                report.restored,
                report.removed,
                if report.removed == 1 { " file" } else { " files" },
                report.pre_restore
            );
            Ok(())
        
}

/// One `backup prune` invocation.
fn backup_prune(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let yes = options.yes;
    let keep = options.keep;
    let orphans = options.orphans;
    let target = options.target;

            if !yes
            {
                return Err(usage_error("backup prune moves old snapshots to trash; re-run with --yes"));
            }
            if orphans
            {
                let moved = prune_orphan_state_backups()?;
                if json
                {
                    print_json_report(&serde_json::json!({"orphan_stores_moved": moved}))?;
                    return Ok(());
                }
                println!("moved {moved} orphaned backup store(s) to backup trash");
                return Ok(());
            }
            let keep = keep.unwrap_or_else(crate::settings::state_backup_keep);
            let moved = prune_state_backups(target, keep)?;
            if json
            {
                print_json_report(&serde_json::json!({"moved": moved, "keep": keep}))?;
                return Ok(());
            }
            println!("pruned {moved} state backup(s), keeping {keep}");
            Ok(())
        
}

fn handle_backup_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "list".to_string();
    let mut id: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    let mut global = false;
    let mut json = false;
    let mut yes = false;
    let mut orphans = false;
    let mut reason = String::new();
    let mut keep: Option<usize> = None;
    let mut iter = arguments.into_iter();
    let mut first = true;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--global" => global = true,
            "--orphans" => orphans = true,
            "--json" => json = true,
            "--yes" => yes = true,
            "--reason" =>
            {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--keep" =>
            {
                keep = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--keep needs a number"))?
                        .parse::<usize>()
                        .map_err(|_| usage_error("--keep needs a positive number"))?,
                );
            }
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if first
                {
                    action = other.to_string();
                    first = false;
                }
                else if id.is_none()
                {
                    id = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("backup takes at most one snapshot id"));
                }
            }
        }
    }
    let root = game_root.unwrap_or_else(default_game_root_path);
    let target = if global
    {
        StateBackupTarget::Global
    }
    else
    {
        StateBackupTarget::Game(&root)
    };
    return match action.as_str()
    {
        "create" => backup_create(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "list" => backup_list(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "verify" => backup_verify(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "restore" => backup_restore(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "prune" => backup_prune(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        _ => Err(usage_error(
            "backup supports `create`, `list`, `verify`, `restore` and `prune`",
        )),
    };
}
