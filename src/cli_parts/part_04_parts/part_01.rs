/// CLI list defaults and the target-list display bound.
const DEFAULT_COMMAND_LIMIT: usize = 100;
const TARGET_LIST_LIMIT: usize = 10;


fn handle_doctor_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut strict = false;
    let mut show_suppressed = false;
    let mut fix = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--strict" => strict = true,
            "--show-suppressed" => show_suppressed = true,
            "--fix" => fix = true,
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
    if fix
    {
        // The safe fixes are SA-specific (ModLoader profiles, IgnoreFiles,
        // per-folder priorities); other adapters use different mechanics.
        let sa_install = discover_install_at(&game_root)
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !sa_install
        {
            println!("no SA-specific safe fixes apply to this install");
        }
        else
        {
            let run_lock = acquire_run_lock(&game_root)?;
            apply_sa_safe_fixes(&game_root, &run_lock)?;
        }
    }
    let report = collect_doctor_report(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize doctor report: {err}")))?;
        println!("{text}");
    }
    else
    {
        report.print_text(show_suppressed);
    }
    std::process::exit(report.exit_code(strict));
}


/// Apply the SA-specific safe fixes while the run lock is held.
fn apply_sa_safe_fixes(game_root: &Path, run_lock: &RunLock) -> Result<(), AppError>
{
    let prune = prune_stale_managed_profiles(game_root)?;
    if let Some(content) = prune.rendered
    {
        let ini = game_root.join("modloader").join("modloader.ini");
        let journal = rewrite_game_file_journaled(
            run_lock,
            GameFileRewrite {
                game_root,
                path: &ini,
                content: &content,
                description: "modloader-prune",
            },
        )?;
        println!("fixed: pruned stale ModLoader profiles (journal {})", journal.display());
    }
    let profile = read_active_profile(game_root);
    let fixed = apply_compat_fixes(game_root, &profile)?;
    if fixed.is_empty() && prune.removed_profiles.is_empty()
    {
        println!("no safe doctor fixes were needed");
    }
    for line in fixed
    {
        println!("fixed: {line}");
    }
    return Ok(());
}
fn handle_compat_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut fix = false;
    let mut game_root = None;
    let mut profile = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--fix" => fix = true,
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
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if fix
    {
        // The catalog describes SA semantics; other adapters have no rules yet.
        let sa_install = discover_install_at(&game_root)
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(true);
        if !sa_install
        {
            println!("no SA-specific compatibility fixes apply to this install");
            return Ok(());
        }
        let fixed = apply_compat_fixes(&game_root, &profile)?;
        if fixed.is_empty()
        {
            println!("no safe compatibility fixes to apply");
        }
        for line in fixed
        {
            println!("fixed: {line}");
        }
        return Ok(());
    }
    let findings = check_profile_compat(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&findings)
            .map_err(|err| AppError::Tool(format!("serialize compatibility findings: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("compat: {profile}");
    if findings.is_empty()
    {
        println!("  no semantic findings");
    }
    for finding in findings
    {
        println!("[{}] {}: {}", finding.severity, finding.rule, finding.message);
        for evidence in finding.evidence
        {
            println!("  {evidence}");
        }
    }
    return Ok(());
}

/// How many shared external-tool targets the text report prints before
/// pointing at `--json` for the rest.
const MANUAL_STEP_TARGETS_SHOWN: usize = 25;

fn handle_conflicts_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut diff = false;
    let mut by_mod = false;
    let mut assets = false;
    let mut limit = DEFAULT_COMMAND_LIMIT;
    let mut lines: Option<usize> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--diff" => diff = true,
            "--by-mod" => by_mod = true,
            "--assets" => assets = true,
            "--limit" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--limit needs a number"))?;
                limit = value.trim().parse::<usize>().map_err(|err| {
                    usage_error(&format!("--limit needs a whole number of conflict entries: {err}"))
                })?;
            }
            "--lines" => lines = Some(parse_line_limit(&mut iter)?),
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("conflicts takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    if lines.is_some() && !diff
    {
        return Err(usage_error("--lines only applies with --diff"));
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if assets
    {
        if diff || by_mod
        {
            return Err(usage_error(
                "--assets cannot be combined with --diff or --by-mod",
            ));
        }
        let conflicts = collect_profile_conflicts(&game_root, &profile)?;
        let adapter = discover_install_at(&game_root).map(|install| install.adapter);
        let groups = group_conflicts_by_asset_family(adapter, &conflicts);
        let total: usize = groups.values().map(Vec::len).sum();
        if json
        {
            let text = serde_json::to_string_pretty(&serde_json::json!({
                "profile": profile,
                "asset_targets": total,
                "families": groups,
            }))
            .map_err(|err| AppError::Tool(format!("serialize asset conflicts: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!("profile: {profile}");
        println!("{total} contested asset target(s)");
        for (family, targets) in &groups
        {
            println!("  {family}: {} target(s)", targets.len());
            for target in targets.iter().take(TARGET_LIST_LIMIT)
            {
                println!("    {target}");
            }
            if targets.len() > TARGET_LIST_LIMIT
            {
                println!("    … and {} more", targets.len() - TARGET_LIST_LIMIT);
            }
        }
        if groups.is_empty()
        {
            println!(
                "no file conflicts in a declared asset family; config and external-tool conflicts are reported by `conflicts` and `conflicts --diff`"
            );
        }
        return Ok(());
    }
    if by_mod
    {
        let summary = collect_mod_conflict_summary(&game_root, &profile)?;
        if json
        {
            let text = serde_json::to_string_pretty(&summary)
                .map_err(|err| AppError::Tool(format!("serialize conflict summary: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        print_mod_conflict_summary(&profile, &summary);
        return Ok(());
    }
    if diff
    {
        let report = collect_conflict_differences(&game_root, &profile, limit)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize conflict diff: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        print_conflict_differences(&report, lines);
        return Ok(());
    }
    let conflicts = collect_profile_conflicts(&game_root, &profile)?;
    let collisions = collect_manual_step_collisions(&game_root, &profile)?;
    let step_targets = collect_manual_step_targets(&game_root, &profile)?;
    let cross_kind = collect_cross_kind_collisions(&game_root, &profile)?;
    let bootstrap = collect_bootstrap_collisions(&game_root, &profile)?;
    if json
    {
        // One document for the whole conflict picture: copied-file conflicts,
        // external-tool steps two mods would both apply, the game files those
        // packages declare they write, files a copy and a step both claim, and
        // runtime-layer files more than one mod ships.
        let document = serde_json::json!({
            "profile": profile,
            "conflicts": conflicts,
            "manual_step_collisions": collisions,
            "manual_step_targets": step_targets.targets,
            "unreadable_manual_steps": step_targets.unreadable,
            "cross_kind_collisions": cross_kind,
            "bootstrap_collisions": bootstrap,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize conflicts: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if conflicts.is_empty()
    {
        println!("no file conflicts in profile {profile}");
    }
    else
    {
        println!("profile: {profile}");
        let protected = conflicts
            .iter()
            .filter(|conflict| conflict.protected.is_some())
            .count();
        let documentation = conflicts
            .iter()
            .filter(|conflict| conflict.documentation)
            .count();
        let functional = conflicts.len().saturating_sub(protected + documentation);
        println!(
            "{functional} file conflict(s) ({protected} protected, {documentation} documentation-only):"
        );
        for conflict in &conflicts
        {
            let winner = if conflict.winner.is_empty() {
                "none (winner override)".to_string()
            } else {
                conflict.winner.clone()
            };
            let override_note = conflict
                .winner_override
                .as_ref()
                .map(|over| format!(" [override: {over}]"))
                .unwrap_or_default();
            let protected_note = conflict
                .protected
                .as_deref()
                .map(|kind| format!(" [protected: {kind}; a run never copies it]"))
                .unwrap_or_default();
            let documentation_note = if conflict.documentation {
                " [documentation-only; no functional effect]"
            } else {
                ""
            };
            println!(
                "  {} -> winner {winner}{override_note} (providers: {}){}{protected_note}{documentation_note}",
                if conflict.target.is_empty() {
                    "(game root)"
                } else {
                    conflict.target.as_str()
                },
                conflict.providers.join(", "),
                if conflict.mergeable { " [mergeable]" } else { "" }
            );
        }
    }
    if !collisions.is_empty()
    {
        println!(
            "{} external-tool step path(s) are shared by more than one mod (apply one):",
            collisions.len()
        );
        for collision in &collisions
        {
            println!(
                "  {} (providers: {})",
                collision.path,
                collision.providers.join(", ")
            );
        }
    }
    print_shared_non_file_conflicts(&cross_kind, &bootstrap);
    if !step_targets.unreadable.is_empty()
    {
        println!(
            "{} external-tool manifest(s) could not be read:",
            step_targets.unreadable.len()
        );
        for manifest in step_targets
            .unreadable
            .iter()
            .take(MANUAL_STEP_TARGETS_SHOWN)
        {
            println!("  {manifest}");
        }
    }
    if !step_targets.targets.is_empty()
    {
        let undecided = step_targets
            .targets
            .iter()
            .filter(|target| target.chosen.is_none())
            .count();
        println!(
            "{} external-tool target(s) are written by more than one mod ({undecided} undecided):",
            step_targets.targets.len()
        );
        for target in step_targets.targets.iter().take(MANUAL_STEP_TARGETS_SHOWN)
        {
            let chosen = target
                .chosen
                .as_deref()
                .map(|chosen| format!(" (apply: {chosen})"))
                .unwrap_or_default();
            println!(
                "  {} (providers: {}){chosen}",
                target.target,
                target.providers.join(", ")
            );
        }
        let hidden = step_targets
            .targets
            .len()
            .saturating_sub(MANUAL_STEP_TARGETS_SHOWN);
        if hidden > 0
        {
            println!("  ... and {hidden} more (see `conflicts --json`)");
        }
    }
    return Ok(());
}

/// Read `--lines N`: a positive count of line differences printed per target.
fn parse_line_limit(iter: &mut impl Iterator<Item = String>) -> Result<usize, AppError>
{
    let value = iter
        .next()
        .ok_or_else(|| usage_error("--lines needs a number"))?;
    let parsed = value
        .trim()
        .parse::<usize>()
        .map_err(|err| usage_error(&format!("--lines needs a whole number of line differences: {err}")))?;
    if parsed == 0
    {
        return Err(usage_error("--lines needs a number of at least 1"));
    }
    return Ok(parsed);
}
