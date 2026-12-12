
/// `mod compat <id>`: show or set the game-version ranges a mod supports. This
/// is the explicit/manual layer; readme heuristics feed the same structure later.
/// Mod ids that already name a confirmed update source.
fn confirmed_source_ids(mods_root: &Path) -> Vec<String>
{
    let Ok(entries) = fs::read_dir(mods_root) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        let Ok(config) = read_mod_config_json(&path) else {
            continue;
        };
        if config.update_source.is_some()
        {
            ids.push(config.id);
        }
    }
    ids.sort();
    return ids;
}

fn handle_mod_compat_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut supported: Option<String> = None;
    let mut unsupported: Option<String> = None;
    let mut mode: Option<String> = None;
    let mut build_range: Option<String> = None;
    let mut adapter: Option<String> = None;
    let mut check = false;
    let mut detect = false;
    let mut all = false;
    let mut clear = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--supported" => supported = iter.next(),
            "--unsupported" => unsupported = iter.next(),
            "--mode" => mode = iter.next(),
            "--build-range" => build_range = iter.next(),
            "--adapter" => adapter = iter.next(),
            "--check" => check = true,
            "--detect" => detect = true,
            "--all" => all = true,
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
                    return Err(usage_error("mod compat takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if all
    {
        if !detect
        {
            return Err(usage_error("mod compat --all needs --detect"));
        }
        let mods_root = state_directory(&game_root).join("mods");
        let (scanned, with_metadata) = scan_mods_compat(&game_root, &mods_root)?;
        if json
        {
            let value = serde_json::json!({
                "scanned": scanned,
                "with_metadata": with_metadata,
            });
            print_json_report(&value)?;
            return Ok(());
        }
        println!(
            "scanned {scanned} source tree(s); {with_metadata} now have compatibility metadata"
        );
        return Ok(());
    }
    let id = id.ok_or_else(|| usage_error("mod compat needs a mod id"))?;
    let path = state_directory(&game_root)
        .join("mods")
        .join(safe_name(&id))
        .join("mod.json");
    let mut config = read_mod_config_json(&path)?;
    if clear
    {
        let removed = set_mod_game_compatibility(&game_root, &id, None)?;
        if json
        {
            let value = serde_json::json!({
                "id": id,
                "cleared": true,
            });
            print_json_report(&value)?;
            return Ok(());
        }
        println!("cleared compatibility metadata: {}", removed.display());
        return Ok(());
    }
    if detect
    {
        let source_root = config
            .source_root
            .clone()
            .filter(|path| path.is_dir())
            .ok_or_else(|| usage_error("this mod has no extracted source to scan"))?;
        apply_readme_compat_heuristic(&game_root, &config.id, &source_root)?;
        config = read_mod_config_json(&path)?;
    }
    let setting = supported.is_some()
        || unsupported.is_some()
        || mode.is_some()
        || build_range.is_some();
    if !setting
    {
        let evaluation = if check
        {
            let refresh = refresh_game_version(&game_root)?;
            Some(evaluate_mod_game_compat(&config, &refresh.info))
        }
        else
        {
            None
        };
        if json
        {
            let value = serde_json::json!({
                "id": config.id,
                "game_compatibility": config.game_compatibility,
                "evaluation": evaluation,
            });
            let text = serde_json::to_string_pretty(&value)
                .map_err(|err| AppError::Tool(format!("serialize compatibility: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!("mod: {}", config.id);
        match config.game_compatibility
        {
            Some(compatibility) => {
                println!("compatibility: {}", compatibility.mode);
                for range in &compatibility.supported
                {
                    println!(
                        "  supported  : {}",
                        range.label.clone().unwrap_or_else(|| {
                            range.variants.join(",")
                        })
                    );
                }
                for range in &compatibility.unsupported
                {
                    println!(
                        "  unsupported: {}",
                        range.label.clone().unwrap_or_else(|| {
                            range.variants.join(",")
                        })
                    );
                }
            }
            None => println!("compatibility: (not declared)"),
        }
        if let Some(evaluation) = &evaluation
        {
            println!(
                "evaluated: {:?} (policy {}, explicit {})",
                evaluation.status, evaluation.policy, evaluation.explicit
            );
            println!("  {}", evaluation.reason);
            if let Some(evidence) = &evaluation.evidence
            {
                println!("  evidence: {evidence}");
            }
        }
        return Ok(());
    }
    let mode = mode.unwrap_or_else(|| "warn".to_string());
    if !matches!(mode.as_str(), "warn" | "block")
    {
        return Err(usage_error("mod compat --mode must be warn or block"));
    }
    let mut supported_ranges =
        supported.as_deref().map(|value| ranges_from_variants(adapter.as_deref(), value));
    let mut unsupported_ranges = unsupported
        .as_deref()
        .map(|value| ranges_from_variants(adapter.as_deref(), value));
    if let Some(build_range) = build_range
    {
        let (min, max) = build_range
            .split_once("..")
            .ok_or_else(|| usage_error("--build-range needs MIN..MAX"))?;
        let range = GameVersionRange {
            adapter,
            min_build: min.trim().parse().ok(),
            max_build: max.trim().parse().ok(),
            ..Default::default()
        };
        supported_ranges.get_or_insert_with(Vec::new).push(range);
    }
    let compatibility = ModGameCompatibility {
        supported: supported_ranges.unwrap_or_default(),
        unsupported: unsupported_ranges.take().unwrap_or_default(),
        mode,
        origin: "manual".to_string(),
        confidence: 1.0,
        evidence: None,
        confirmed: true,
    };
    let path = set_mod_game_compatibility(&game_root, &id, Some(&compatibility))?;
    println!("compatibility: {}", path.display());
    return Ok(());
}

/// Apply the readme compatibility heuristic to every mod with a source tree.
fn scan_mods_compat(game_root: &Path, mods_root: &Path) -> Result<(usize, usize), AppError>
{
    let Ok(entries) = fs::read_dir(mods_root) else {
        return Ok((0, 0));
    };
    let mut scanned = 0usize;
    let mut with_metadata = 0usize;
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        if !path.is_file()
        {
            continue;
        }
        let config = read_mod_config_json(&path)?;
        let Some(root) = config.source_root.clone().filter(|path| path.is_dir()) else {
            continue;
        };
        apply_readme_compat_heuristic(game_root, &config.id, &root)?;
        scanned += 1;
        if read_mod_config_json(&path)?
            .game_compatibility
            .is_some()
        {
            with_metadata += 1;
        }
    }
    return Ok((scanned, with_metadata));
}

/// `environment build|status|verify <profile>`: the copy-on-write game root.
/// Building never writes to the base install; verification reports drift.
fn handle_mod_versions_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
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
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod versions takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod versions needs a mod id"))?;
    let entries = list_mod_versions(&game_root, &id)?;
    if json
    {
        print_json_report(&entries)?;
        return Ok(());
    }
    if entries.is_empty()
    {
        println!("no captured versions for {id}");
        return Ok(());
    }
    println!("captured versions for {id}:");
    for entry in &entries
    {
        println!(
            "  {}  {}  {}  {} file(s)  {}",
            entry.key,
            human_datetime(entry.captured_unix),
            entry.reason,
            entry.files,
            entry
                .release_version
                .clone()
                .unwrap_or_else(|| "(version unknown)".to_string())
        );
    }
    return Ok(());
}

fn handle_mod_rollback_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut to: Option<String> = None;
    let mut yes = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--to" => to = iter.next(),
            "--yes" => yes = true,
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
                    return Err(usage_error("mod rollback takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod rollback needs a mod id"))?;
    if !yes
    {
        return Err(usage_error(
            "mod rollback changes the imported version; re-run with --yes (or use `mod versions` to inspect)",
        ));
    }
    let key = match to
    {
        Some(key) => key,
        None => {
            let entries = list_mod_versions(&game_root, &id)?;
            entries
                .last()
                .map(|entry| entry.key.clone())
                .ok_or_else(|| usage_error("this mod has no captured versions to roll back to"))?
        }
    };
    let _lock = acquire_run_lock(&game_root)?;
    let report = restore_mod_version(&game_root, &id, &key)?;
    redeploy_cow_after_rollback(&game_root, &id);
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("rolled back {} to {}", report.mod_id, report.restored_key);
    if let Some(captured) = &report.captured_current
    {
        println!("captured the previous current version as {captured}");
    }
    println!("redeploy or rebuild the profile environment to use the restored version");
    return Ok(());
}

/// After a library rollback, rebuild the active profile's COW environment so the
/// next launch uses the restored version. Native profiles have no environment.
fn redeploy_cow_after_rollback(game_root: &Path, mod_id: &str)
{
    let active_path = state_directory(game_root).join("active-profile");
    let Ok(active) = std::fs::read_to_string(&active_path) else {
        return;
    };
    let active = active.trim().to_string();
    if active.is_empty()
    {
        return;
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&active)));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return;
    };
    if !profile.mods.iter().any(|entry| entry.id == mod_id)
    {
        return;
    }
    let Ok(status) = environment_status(game_root, &active) else {
        return;
    };
    if !status.built
    {
        return;
    }
    match rebuild_environment(game_root, &active)
    {
        Ok(report) => println!(
            "rebuilt environment: {} ({} overlay files)",
            report.environment_root, report.stats.overlay_files
        ),
        Err(err) => println!("warning: environment not rebuilt: {err}"),
    }
}

fn active_profile_name(game_root: &Path) -> String
{
    let text = std::fs::read_to_string(state_directory(game_root).join("active-profile"))
        .unwrap_or_default();
    let trimmed = text.trim();
    return if trimmed.is_empty()
    {
        "default".to_string()
    }
    else
    {
        safe_name(trimmed)
    };
}

fn print_json_report<T: Serialize>(value: &T) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| AppError::Tool(format!("serialize report: {err}")))?;
    println!("{text}");
    return Ok(());
}
