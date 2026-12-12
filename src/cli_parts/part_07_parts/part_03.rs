
fn handle_update_auth_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action: Option<String> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "status" | "set" | "clear" =>
            {
                if action.is_some()
                {
                    return Err(usage_error("update auth takes one action"));
                }
                action = Some(argument);
            }
            "--json" => json = true,
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let action = action.unwrap_or_else(|| "status".to_string());
    return match action.as_str()
    {
        "status" => report_auth_status(json),

        "set" => store_auth_key(json),

        "clear" =>
        {
            clear_nexus_api_key()?;
            if json
            {
                println!("{}", serde_json::json!({ "configured": false }));
            }
            else
            {
                println!(
                    "Nexus API key cleared; an environment fallback may still be configured"
                );
            }
            Ok(())
        }
        // rust-panic: allow: the caller dispatches only the three action words this match names
        _ => unreachable!("action is one of status, set, clear"),
    };
}

/// `update status` reads the last check's cache; it never queries a provider.
fn handle_update_status_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let cache = read_update_cache(&game_root);
    if json
    {
        let items: Vec<&UpdateCheckItem> = cache.values().collect();
        print_json_report(&items)?;
        return Ok(());
    }
    println!("cached: {} mod(s)", cache.len());
    for item in cache.values()
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    return Ok(());
}

fn handle_update_detect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut write = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--write" => write = true,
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("update detect takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update detect takes a mod id or --all, not both"));
    }
    if id.is_none() && !all
    {
        return Err(usage_error("update detect needs a mod id or --all"));
    }
    let report = detect_update_sources(
        &game_root,
        id.as_deref(),
        if write
        {
            DryRun::Apply
        }
        else
        {
            DryRun::Check
        },
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    if report.candidates.is_empty()
    {
        println!("no Nexus or GitHub update-source candidates found");
    }
    for candidate in &report.candidates
    {
        println!(
            "{}: {} source from {}",
            candidate.mod_id, candidate.source.kind, candidate.evidence
        );
        if !write
        {
            println!(
                "  store it unconfirmed with `update detect {} --write`",
                candidate.mod_id
            );
        }
    }
    for line in &report.skipped
    {
        println!("skipped: {line}");
    }
    if write
    {
        println!(
            "stored {} unconfirmed source(s); confirm with `update confirm <id>`",
            report.written.len()
        );
    }
    else if !report.candidates.is_empty()
    {
        println!("nothing written; add --write to store the candidates");
    }
    return Ok(());
}

fn handle_update_confirm_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("update confirm takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update confirm takes a mod id or --all, not both"));
    }
    let ids: Vec<String> = if all
    {
        let mods_root = state_directory(&game_root).join("mods");
        confirmed_source_ids(&mods_root)
    }
    else
    {
        vec![id.ok_or_else(|| usage_error("update confirm needs a mod id or --all"))?]
    };
    let mut confirmed: Vec<(String, ModUpdateSource)> = Vec::new();
    for mod_id in ids
    {
        match confirm_mod_update_source(&game_root, &mod_id)?
        {
            Some(source) =>
            {
                if !json
                {
                    println!("confirmed {mod_id}: {} source", source.kind);
                }
                confirmed.push((mod_id, source));
            }
            None =>
            {
                if !json
                {
                    println!("{mod_id}: no stored update source to confirm");
                }
            }
        }
    }
    if json
    {
        let rows: Vec<serde_json::Value> = confirmed
            .iter()
            .map(|(mod_id, source)| {
                serde_json::json!({
                    "mod_id": mod_id,
                    "kind": source.kind,
                    "page_url": source.page_url,
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&serde_json::json!({
            "confirmed": rows,
        }))
        .map_err(|err| AppError::Tool(format!("serialize confirm report: {err}")))?;
        println!("{text}");
    }
    return Ok(());
}

fn handle_update_source_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut kind: Option<String> = None;
    let mut page_url: Option<String> = None;
    let mut latest: Option<String> = None;
    let mut nexus_game: Option<String> = None;
    let mut nexus_id: Option<u64> = None;
    let mut github: Option<String> = None;
    let mut tag_pattern: Option<String> = None;
    let mut asset_pattern: Option<String> = None;
    let mut version_pattern: Option<String> = None;
    let mut policy: Option<String> = None;
    let mut clear = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--kind" => kind = iter.next(),
            "--url" => page_url = iter.next(),
            "--latest" => latest = iter.next(),
            "--nexus-game" => nexus_game = iter.next(),
            "--nexus-id" => {
                nexus_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--nexus-id needs a number"))?
                        .parse()
                        .map_err(|err| usage_error(&format!("--nexus-id needs a number: {err}")))?,
                );
            }
            "--github" => github = iter.next(),
            "--tag" => tag_pattern = iter.next(),
            "--asset" => asset_pattern = iter.next(),
            "--pattern" => version_pattern = iter.next(),
            "--policy" => policy = iter.next(),
            "--clear" => clear = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("update source takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("update source needs a mod id"))?;
    if clear
    {
        let path = set_mod_update_source(&game_root, &id, None)?;
        println!("cleared update source: {}", path.display());
        return Ok(());
    }
    let kind = kind.unwrap_or_else(|| "manual".to_string());
    if !matches!(kind.as_str(), "manual" | "nexus" | "github" | "page")
    {
        return Err(usage_error(
            "update source --kind must be manual, nexus, github or page",
        ));
    }
    if kind == "manual" && latest.is_none()
    {
        return Err(usage_error(
            "a manual source needs --latest VERSION (use `mod version --set` for the installed version)",
        ));
    }
    if kind == "nexus" && nexus_id.is_none()
    {
        return Err(usage_error("a Nexus source needs --nexus-id"));
    }
    if kind == "github" && github.is_none()
    {
        return Err(usage_error("a GitHub source needs --github owner/repo"));
    }
    if kind == "page" && page_url.is_none()
    {
        return Err(usage_error("a page source needs --url"));
    }
    let mut source = ModUpdateSource {
        kind: kind.clone(),
        page_url,
        manual_latest_version: latest,
        nexus_game,
        nexus_mod_id: nexus_id,
        tag_pattern,
        asset_pattern,
        version_pattern,
        confirmed: true,
        ..Default::default()
    };
    if let Some(github) = github
    {
        let (owner, repo) = github
            .split_once('/')
            .ok_or_else(|| usage_error("--github needs owner/repo"))?;
        source.github_owner = Some(owner.to_string());
        source.github_repo = Some(repo.to_string());
    }
    let path = set_mod_update_source(&game_root, &id, Some(&source))?;
    if let Some(mode) = policy
    {
        let mode = mode.to_ascii_lowercase();
        if !matches!(mode.as_str(), "auto" | "notify" | "pinned" | "manual")
        {
            return Err(usage_error(
                "update source --policy must be auto, notify, pinned or manual",
            ));
        }
        let policy = ModUpdatePolicy {
            mode,
            include_dependencies: true,
            allow_prerelease: false,
        };
        set_mod_update_policy(&game_root, &id, Some(&policy))?;
    }
    if json
    {
        let value = serde_json::json!({
            "id": id,
            "update_source": source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize update source: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("update source: {}", path.display());
    println!("kind: {}", kind);
    return Ok(());
}

fn ranges_from_variants(adapter: Option<&str>, value: &str) -> Vec<GameVersionRange>
{
    return split_list(value)
        .into_iter()
        .map(|variant| GameVersionRange {
            adapter: adapter.map(str::to_string),
            variants: vec![variant],
            ..Default::default()
        })
        .collect();
}

fn split_list(value: &str) -> Vec<String>
{
    return value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect();
}
