//! `mod compat`: show, set or scan the game-version ranges a mod supports.

use super::{GameVersionRange, AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, state_directory, print_json_report, safe_name, read_mod_config_json, set_mod_game_compatibility, apply_readme_compat_heuristic, refresh_game_version, evaluate_mod_game_compat, ModGameCompatibility, Path, fs};

pub(in crate::cli) fn ranges_from_variants(adapter: Option<&str>, value: &str) -> Vec<GameVersionRange>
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

pub(in crate::cli) fn split_list(value: &str) -> Vec<String>
{
    return value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect();
}

pub(in crate::cli) fn handle_mod_compat_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::CommandLine(format!(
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
    let mode_text = mode.unwrap_or_else(|| "warn".to_string());
    let Some(mode) = crate::model::GameCompatMode::from_id(&mode_text) else
    {
        return Err(usage_error("mod compat --mode must be warn or block"));
    };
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
        origin: crate::model::GameCompatOrigin::Manual,
        confidence: 1.0,
        evidence: None,
        confirmed: true,
    };
    let path = set_mod_game_compatibility(&game_root, &id, Some(&compatibility))?;
    println!("compatibility: {}", path.display());
    return Ok(());
}

/// Apply the readme compatibility heuristic to every mod with a source tree.
pub(in crate::cli) fn scan_mods_compat(game_root: &Path, mods_root: &Path) -> Result<(usize, usize), AppError>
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
        scanned = scanned.saturating_add(1);
        if read_mod_config_json(&path)?
            .game_compatibility
            .is_some()
        {
            with_metadata = with_metadata.saturating_add(1);
        }
    }
    return Ok((scanned, with_metadata));
}
