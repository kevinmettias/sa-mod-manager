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
                    .map_err(|err| usage_error(&format!("--keep requires a non-negative integer: {err}")))?;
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
                        .map_err(|err| usage_error(&format!("--max-age-days requires a number: {err}")))?,
                );
            }
            "--trash-retention-days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--trash-retention-days requires a number"))?;
                options.trash_retention_days = value
                    .parse::<u64>()
                    .map_err(|err| usage_error(&format!("--trash-retention-days requires a number: {err}")))?;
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
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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
        .map_err(|err| usage_error(&format!("--max-bytes requires a size such as 20gb: {err}")))?;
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

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
