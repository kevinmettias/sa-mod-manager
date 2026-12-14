fn handle_save_copy_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut positional: Vec<PathBuf> = Vec::new();
    let mut output: Option<PathBuf> = None;
    let mut blocks: Vec<usize> = Vec::new();
    let mut prefixes: Vec<String> = Vec::new();
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--block" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --block requires a block number"));
                };
                let number = value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("saves copy --block requires a number: {err}"))
                })?;
                blocks.push(number);
            }
            "--address" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --address requires a prefix"));
                };
                prefixes.push(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(PathBuf::from(other)),
        }
    }
    if positional.len() != 2
    {
        return Err(usage_error("saves copy needs a source save and a target save"));
    }
    let output = output.ok_or_else(|| usage_error("saves copy needs --output <new>"))?;
    let (source, target) = match positional.as_slice()
    {
        [source, target] => (source.clone(), target.clone()),
        _ => return Err(usage_error("saves copy needs a source save and a target save")),
    };
    let report = copy_state(&source, &target, &output, &blocks, &prefixes)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("target: {} ({})", report.target, report.target_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    for item in &report.copied
    {
        println!("  copied {item}");
    }
    for note in &report.notes
    {
        println!("  note: {note}");
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}

fn handle_save_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut list = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--list" => list = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --backup-dir requires a path"));
                };
                backup_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => paths.push(PathBuf::from(other)),
        }
    }
    if list
    {
        let presets = preset_list();
        if json
        {
            print_json_report(&serde_json::json!(presets))?;
            return Ok(());
        }
        for preset in presets
        {
            println!("{:<24} {}", preset.name, preset.description);
        }
        return Ok(());
    }
    if paths.len() != 2
    {
        return Err(usage_error(
            "saves preset needs a save file and a preset name (or --list)",
        ));
    }
    let (path, name) = match paths.as_slice()
    {
        [path, name] => (
            path.clone(),
            name.to_string_lossy().trim_start_matches("--").to_string(),
        ),
        _ => return Err(usage_error("saves preset needs a save file and a preset name")),
    };
    let save = read_save(&path)?;
    let edits = preset_edits(&save, &name)?;
    let report = edit_save(&path, output.as_deref(), backup_dir.as_deref(), &edits)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "preset": name,
            "report": report,
        }))?;
        return Ok(());
    }
    println!("preset: {name}");
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    if let Some(backup) = &report.backup
    {
        println!("backup: {backup}");
    }
    for change in &report.changes
    {
        println!("  {}: {} -> {}", change.address, change.old, change.new);
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}
