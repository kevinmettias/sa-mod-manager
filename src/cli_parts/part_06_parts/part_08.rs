/// Read-only Steam state for registered installs: app ids, library roots,
/// manifest names and workshop item counts. Steam owns this data; the manager
/// only reports it.
/// Read-only Special K state: the install folder, blacklist/whitelist counts
/// and which registered games are matched or have a local profile.
fn handle_special_k_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut root_override: Option<PathBuf> = None;
    let mut subcommand: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--root" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--root needs a path"))?;
                root_override = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if subcommand.is_some()
                {
                    return Err(usage_error("sk takes one subcommand: status or logs"));
                }
                subcommand = Some(other.to_string());
            }
        }
    }
    let subcommand = subcommand.unwrap_or_else(|| "status".to_string());
    if subcommand != "status" && subcommand != "logs"
    {
        return Err(usage_error("sk supports only `status` and `logs`"));
    }
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
    let steam = collect_steam_status(&roots);
    let instances = steam_instance_names(&steam);
    let special_k_root = match root_override
    {
        Some(root) => root,
        None =>
        {
            default_special_k_roots()
                .into_iter()
                .find(|path| path.is_dir())
                .ok_or_else(|| usage_error("Special K not found; pass --root <folder>"))?
        }
    };
    if subcommand == "logs"
    {
        return special_k_logs_report(OutputMode::from_json(json), &special_k_root, &instances);
    }
    let status = collect_special_k_status(&special_k_root, &instances)?;
    if json
    {
        let text = serde_json::to_string_pretty(&status)
            .map_err(|err| AppError::Tool(format!("serialize Special K status: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_special_k_status(&status));
    return Ok(());
}

fn handle_steam_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if arguments.first().map(String::as_str) == Some("intercept")
    {
        return handle_steam_intercept_command(arguments.into_iter().skip(1).collect());
    }
    let mut json = false;
    let mut library: Option<PathBuf> = None;
    let mut subcommand: Option<String> = None;
    let mut selector: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--library" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--library needs a path"))?;
                library = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if subcommand.is_none()
                {
                    subcommand = Some(other.to_string());
                }
                else if selector.is_none()
                {
                    selector = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("steam takes at most one selector"));
                }
            }
        }
    }
    let subcommand = subcommand.unwrap_or_else(|| "status".to_string());
    return match subcommand.as_str()
    {
        "status" =>
        {
            if selector.is_some()
            {
                return Err(usage_error("steam status takes no selector"));
            }
            steam_status_report(json)
        }
        "libraries" =>
        {
            if selector.is_some()
            {
                return Err(usage_error("steam libraries takes no selector"));
            }
            steam_libraries_report(json)
        }
        "workshop" =>
        {
            let Some(selector) = selector else
            {
                return Err(usage_error(
                    "steam workshop needs an app id or registered instance id",
                ));
            };
            steam_workshop_report(OutputMode::from_json(json), &selector, library.as_deref())
        }
        _ => Err(usage_error("steam supports `status`, `libraries` and `workshop`")),
    };
}

fn steam_libraries_report(json: bool) -> Result<(), AppError>
{
    let roots: Vec<PathBuf> = load_instances()
        .into_iter()
        .map(|instance| PathBuf::from(instance.root))
        .collect();
    let inventory = collect_steam_library_inventory(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&inventory)
            .map_err(|err| AppError::Tool(format!("serialize steam libraries: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_steam_libraries(&inventory));
    return Ok(());
}

/// Print or serialize Steam's installed workshop items for one app, resolved
/// either from a registered instance id or from a numeric app id plus
/// `--library`.
fn steam_workshop_report(
    json: OutputMode,
    selector: &str,
    library_override: Option<&Path>,
) -> Result<(), AppError>
{
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
    let statuses = collect_steam_status(&roots);
    let mut library = library_override.map(Path::to_path_buf);
    let mut app_id: Option<String> = None;
    if let Some(status) = statuses
        .iter()
        .find(|status| status.instance_id.eq_ignore_ascii_case(selector))
    {
        app_id = status.app_id.clone();
        if library.is_none()
        {
            library = status.library.clone().map(PathBuf::from);
        }
    }
    let app_id_from_selector = looks_like_app_id(selector).then(|| selector.to_string());
    if app_id.is_none()
    {
        app_id = app_id_from_selector;
    }
    let Some(app_id) = app_id
    else
    {
        return Err(usage_error(
            "selector is neither a registered instance id nor a numeric app id",
        ));
    };
    // The install's own Steam library wins over an arbitrary registered one:
    // a game installed in G:/SteamLibrary may have its workshop manifest there
    // even when no registered instance points at that drive.
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path) = library
    {
        candidates.push(path);
    }
    if let Some(path) = steam_library_root_for_game(&default_game_root_path())
    {
        candidates.push(path);
    }
    for status in statuses
        .iter()
        .filter(|status| status.app_id.as_deref() == Some(app_id.as_str()))
    {
        if let Some(path) = &status.library
        {
            candidates.push(PathBuf::from(path));
        }
    }
    for status in &statuses
    {
        if let Some(path) = &status.library
        {
            candidates.push(PathBuf::from(path));
        }
    }
    let mut seen = BTreeSet::new();
    candidates.retain(|path| seen.insert(path.clone()));
    let manifest_for = |library: &Path| {
        library
            .join("steamapps")
            .join("workshop")
            .join(format!("appworkshop_{app_id}.acf"))
            .is_file()
    };
    let library = candidates
        .iter()
        .find(|library| manifest_for(library))
        .cloned()
        .or_else(|| candidates.into_iter().next())
        .ok_or_else(|| usage_error("no Steam library known; pass --library <path>"))?;
    let inventory = collect_workshop_inventory(&library, &app_id)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&inventory)
            .map_err(|err| AppError::Tool(format!("serialize workshop inventory: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_workshop_inventory(&inventory));
    return Ok(());
}

/// Print the profile-wide line evidence behind text conflicts: one header per
/// target, then each provider's role, comparison and keyed line differences.
fn print_conflict_differences(report: &ConflictDifferenceReport, line_limit: Option<usize>)
{
    println!("profile: {}", report.profile);
    let cap_note = if report.truncated > 0
    {
        format!(" ({} not shown; raise --limit)", report.truncated)
    }
    else
    {
        String::new()
    };
    println!(
        "{} file conflict(s); {} with line-level differences; {} byte-identical (providers ship the same file); {} protected (a run never copies them); {} documentation-only; {} undecided (conflicting winner claims); {} without line review (binary or unreadable copies){cap_note}",
        report.conflicts,
        report.with_differences,
        report.identical,
        report.protected,
        report.documentation,
        report.undecided.len(),
        report.without_line_review
    );
    for entry in &report.undecided
    {
        println!(
            "  {} (providers: {}) undecided by winner claims: {}; no mod would copy it",
            entry.target,
            entry.providers.join(", "),
            entry.claims.join(", ")
        );
    }
    for entry in &report.entries
    {
        println!(
            "{} winner={} (providers: {})",
            entry.target,
            entry.winner,
            entry.providers.join(", ")
        );
        for difference in &entry.differences
        {
            let source = difference
                .source
                .as_deref()
                .unwrap_or("(source not found)");
            println!(
                "  [{}] {} ({}) {source}",
                difference.role, difference.mod_id, difference.comparison
            );
            print_line_differences(&difference.winner_lines, &difference.loser_lines, line_limit);
            let no_keyed_lines = difference.comparison == "text"
                && difference.winner_lines.is_empty()
                && difference.loser_lines.is_empty();
            if no_keyed_lines
            {
                println!("    (no setting lines differ; comments, blank lines or ordering only)");
            }
        }
    }
}

/// Print keyed line differences: a record on both sides reads as one override
/// with both line numbers; one-sided lines are labelled as added or omitted.
/// `line_limit` caps the pairs printed per provider comparison (the JSON report
/// stays complete) and says how many were left out.
fn print_line_differences(
    winner_lines: &[LineAt],
    loser_lines: &[LineAt],
    line_limit: Option<usize>,
)
{
    let pairs = pair_lines_by_key(winner_lines, loser_lines);
    let shown = line_limit.map_or(pairs.len(), |limit| limit.min(pairs.len()));
    for pair in pairs.iter().take(shown)
    {
        print_line_pair(pair);
    }
    if shown < pairs.len()
    {
        println!(
            "    ... {} more difference(s); raise --lines or use --json",
            pairs.len() - shown
        );
    }
}

fn print_line_pair(pair: &LinePair)
{
    match (&pair.winner, &pair.loser)
    {
        (Some(winner), Some(loser)) =>
        {
            println!(
                "    override `{}`: winner L{}: {}",
                pair.key, winner.line, winner.text
            );
            println!("                      loser  L{}: {}", loser.line, loser.text);
        }
        (Some(winner), None) => {
            println!("    winner adds L{}: {}", winner.line, winner.text);
        }
        (None, Some(loser)) => {
            println!(
                "    loser only L{} (not in the winner): {}",
                loser.line, loser.text
            );
        }
        (None, None) =>
        {}
    }
}

fn handle_option_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let mod_id = cursor.required("mod id")?;
    let option = cursor.required("option")?;
    let state = cursor.required("on or off")?;
    let enabled = parse_on_off(&state)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let report: OptionSelectionReport = set_mod_option(
        &game_root,
        &mod_id,
        &option,
        if enabled
        {
            ProfileModActivation::Enabled
        }
        else
        {
            ProfileModActivation::Disabled
        },
    )?;
    let state = if report.enabled { "selected" } else { "cleared" };
    let selected = if report.included_options.is_empty()
    {
        String::new()
    }
    else
    {
        format!("; selected: {}", report.included_options.join(", "))
    };
    println!(
        "{} option `{}` {state} ({} install root(s)){selected}",
        report.mod_id, report.option, report.install_root_count
    );
    return Ok(());
}
