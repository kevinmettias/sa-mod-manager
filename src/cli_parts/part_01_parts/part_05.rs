
fn handle_report_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
    let mut output = None;
    let mut positionals: Vec<String> = Vec::new();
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
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positionals.push(other.to_string()),
        }
    }
    if positionals.len() > MAX_POSITIONALS
    {
        return Err(usage_error("report takes a subcommand and at most one profile"));
    }
    let subcommand = positionals
        .first()
        .cloned()
        .unwrap_or_else(|| "state".to_string());
    let profile = positionals.get(1).cloned();
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let text = match subcommand.as_str()
    {
        "state" =>
        {
            if profile.is_some()
            {
                return Err(usage_error("report state takes no profile"));
            }
            let report = collect_state_report(&game_root)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize state report: {err}")))?
            }
            else
            {
                render_state_report_markdown(&report)
            }
        }
        "provenance" =>
        {
            if profile.is_some()
            {
                return Err(usage_error("report provenance takes no profile"));
            }
            let report = collect_provenance_report(&game_root)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize provenance: {err}")))?
            }
            else
            {
                render_provenance_markdown(&report)
            }
        }
        "gate" =>
        {
            let profile_name = profile
                .map(|name| safe_name(&name))
                .unwrap_or_else(|| read_active_profile(&game_root));
            let report = collect_completion_gate(&game_root, &profile_name)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize completion gate: {err}")))?
            }
            else
            {
                render_completion_gate_markdown(&report)
            }
        }
        other => {
            return Err(AppError::Usage(format!(
                "unknown report subcommand `{other}`; expected state, provenance or gate"
            )));
        }
    };
    if let Some(path) = output
    {
        write_text_atomic(&path, &format!("{text}\n"))
            .with_context(|| format!("write report {}", path.display()))?;
        println!("report: {}", path.display());
        return Ok(());
    }
    println!("{text}");
    return Ok(());
}


/// List the runtime/bootstrap files a run will not copy, with their exact
/// source and destination, so the manual layer can be installed deliberately.
fn handle_bootstrap_plan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut profile: Option<String> = None;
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
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("bootstrap-plan takes at most one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = collect_bootstrap_plan(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&plan)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap plan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", plan.profile);
    println!(
        "{} runtime/bootstrap file(s): {} present ({} identical), {} missing",
        plan.files.len(),
        plan.present,
        plan.identical,
        plan.missing
    );
    for file in &plan.files
    {
        let state = if file.identical
        {
            "identical"
        }
        else if file.exists
        {
            "present, differs"
        }
        else
        {
            "missing"
        };
        let install_note = if file.installable
        {
            ""
        }
        else
        {
            " [not installed by bootstrap-install]"
        };
        println!(
            "  {}: {} [{state}] <- {} ({}){install_note}",
            file.mod_id, file.destination, file.source, file.reason
        );
    }
    return Ok(());
}
