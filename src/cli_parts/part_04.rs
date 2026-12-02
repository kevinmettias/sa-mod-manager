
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
            let _run_lock = acquire_run_lock(&game_root)?;
            let prune = prune_stale_managed_profiles(&game_root)?;
            if let Some(content) = prune.rendered
            {
                let ini = game_root.join("modloader").join("modloader.ini");
                let journal = rewrite_game_file_journaled(
                    &game_root,
                    &ini,
                    &content,
                    "modloader-prune",
                )?;
                println!("fixed: pruned stale ModLoader profiles (journal {})", journal.display());
            }
            let profile = read_active_profile(&game_root);
            let fixed = apply_compat_fixes(&game_root, &profile)?;
            if fixed.is_empty() && prune.removed_profiles.is_empty()
            {
                println!("no safe doctor fixes were needed");
            }
            for line in fixed
            {
                println!("fixed: {line}");
            }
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

fn handle_report_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
    let mut output = None;
    let mut subcommand = "state".to_string();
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
            other => subcommand = other.to_string(),
        }
    }
    if subcommand != "state"
    {
        return Err(AppError::Usage(format!(
            "unknown report subcommand `{subcommand}`; expected state"
        )));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let report = collect_state_report(&game_root)?;
    let text = if json
    {
        serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize state report: {err}")))?
    }
    else
    {
        render_state_report_markdown(&report)
    };
    if let Some(path) = output
    {
        write_text_atomic(&path, &format!("{text}\n"))
            .with_context(|| format!("write state report {}", path.display()))?;
        println!("report: {}", path.display());
        return Ok(());
    }
    println!("{text}");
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
    let mut limit = 100usize;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--diff" => diff = true,
            "--limit" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--limit needs a number"))?;
                limit = value.trim().parse::<usize>().map_err(|_| {
                    usage_error("--limit needs a whole number of conflict entries")
                })?;
            }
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
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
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
        print_conflict_differences(&report);
        return Ok(());
    }
    let conflicts = collect_profile_conflicts(&game_root, &profile)?;
    let collisions = collect_manual_step_collisions(&game_root, &profile)?;
    let step_targets = collect_manual_step_targets(&game_root, &profile)?;
    if json
    {
        // One document for the whole conflict picture: copied-file conflicts,
        // external-tool steps two mods would both apply, and the game files
        // those packages declare they write.
        let document = serde_json::json!({
            "profile": profile,
            "conflicts": conflicts,
            "manual_step_collisions": collisions,
            "manual_step_targets": step_targets.targets,
            "unreadable_manual_steps": step_targets.unreadable,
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
        println!("{} file conflict(s):", conflicts.len());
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
            println!(
                "  {} -> winner {winner}{override_note} (providers: {}){}",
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

fn handle_load_order_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut mo2 = false;
    let mut apply_activation = false;
    let mut import_list: Option<PathBuf> = None;
    let mut import_loot: Option<PathBuf> = None;
    let mut export_list: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--mo2" => mo2 = true,
            "--apply-activation" => apply_activation = true,
            "--import-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-list needs a path"))?;
                import_list = Some(PathBuf::from(value));
            }
            "--import-loot" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-loot needs a path"))?;
                import_loot = Some(PathBuf::from(value));
            }
            "--export-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--export-list needs a path"))?;
                export_list = Some(PathBuf::from(value));
            }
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
                    return Err(usage_error("load-order takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let list_operations = usize::from(import_list.is_some())
        + usize::from(import_loot.is_some())
        + usize::from(export_list.is_some());
    if list_operations > 1
    {
        return Err(usage_error(
            "pass at most one of --import-list, --import-loot or --export-list",
        ));
    }
    if export_list.is_some() && apply
    {
        return Err(usage_error(
            "--apply writes an imported order; --export-list only reads the current one",
        ));
    }
    if let Some(path) = export_list
    {
        let report = export_profile_order(&game_root, &profile, &path, mo2)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize export: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: exported {} mod(s) ({} enabled, {} disabled) as {} to {}",
                report.mods, report.enabled, report.disabled, report.format, report.path
            );
        }
        return Ok(());
    }
    if let Some(path) = import_loot
    {
        let report = import_loot_order(&game_root, &profile, &path, apply)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize LOOT import: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: {} LOOT rule entries read, {} constraint(s), {} name(s) unmatched{}",
                report.rules,
                report.constraints.len(),
                report.unmatched.len(),
                if report.applied {
                    "; order applied"
                } else {
                    " (preview; pass --apply to write the order)"
                }
            );
            for name in &report.unmatched
            {
                println!("  unmatched: {name}");
            }
            print_load_order_body(&report.order, &report.constraints, &report.cycle);
        }
        if !report.cycle.is_empty()
        {
            return Err(AppError::Usage(format!(
                "LOOT import leaves an unsatisfiable cycle involving {}",
                report.cycle.join(", ")
            )));
        }
        return Ok(());
    }
    if let Some(path) = import_list
    {
        let imported = import_profile_order(
            &game_root,
            &profile,
            &path,
            ImportOrderOptions {
                mo2,
                apply_activation,
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&serde_json::json!({
                "profile": profile,
                "matched": imported.matched,
                "unmatched": imported.unmatched,
                "activated": imported.activated,
                "deactivated": imported.deactivated,
            }))
            .map_err(|err| AppError::Tool(format!("serialize import: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!(
            "profile `{profile}`: {} listed mod(s) applied, {} name(s) unmatched",
            imported.matched.len(),
            imported.unmatched.len()
        );
        if imported.activated + imported.deactivated > 0
        {
            println!(
                "activation: {} enabled, {} disabled",
                imported.activated, imported.deactivated
            );
        }
        for name in imported.unmatched
        {
            println!("  unmatched: {name}");
        }
        return Ok(());
    }
    let report = if apply
    {
        apply_load_order(&game_root, &profile)?
    }
    else
    {
        plan_load_order(&game_root, &profile)?
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize load order: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("profile: {}", report.profile);
        print_load_order_body(&report.order, &report.constraints, &report.cycle);
    }
    if !report.cycle.is_empty()
    {
        return Err(AppError::Usage(format!(
            "load order has an unsatisfiable cycle involving {}",
            report.cycle.join(", ")
        )));
    }
    return Ok(());
}

fn print_load_order_body(
    order: &[OrderedMod],
    constraints: &[ConstraintReport],
    cycle: &[String],
)
{
    if order.is_empty()
    {
        println!("no enabled mods");
    }
    else
    {
        println!("order ({} mod(s)):", order.len());
        for entry in order
        {
            let moved = if entry.current_order == entry.suggested_order {
                String::new()
            } else {
                format!(" (was {})", entry.current_order)
            };
            println!("  {:>3}  {}{moved}", entry.suggested_order, entry.id);
        }
    }
    if !constraints.is_empty()
    {
        println!("constraints:");
        for constraint in constraints
        {
            println!(
                "  [{}] {} before {} — {} ({}; {})",
                constraint.status,
                constraint.before,
                constraint.after,
                constraint.reason,
                constraint.source,
                constraint.evidence
            );
        }
    }
    if !cycle.is_empty()
    {
        println!("cycle: {}", cycle.join(", "));
    }
}

fn handle_explain_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut diff = false;
    let mut patch_template = false;
    let mut game_root = None;
    let mut profile = None;
    let mut query = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--diff" => diff = true,
            "--patch-template" =>
            {
                patch_template = true;
                diff = true;
            }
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
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => query = Some(other.to_string()),
        }
    }
    let Some(query) = query else {
        return Err(usage_error("explain requires a target or file name"));
    };
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let explanation = explain_target_with_diff(&game_root, &profile, &query, diff)?;
    if patch_template
    {
        // A portable patch document that keeps each losing provider's values;
        // `profile-import-patches` reads this exact shape.
        let mut patches = serde_json::Map::new();
        for target in &explanation.matches
        {
            let document = patch_template_for_target(&target.target, &target.differences);
            if let Some(operations) = document
                .get("patches")
                .and_then(|patches| patches.get(&target.target))
                .filter(|operations| {
                    operations
                        .as_array()
                        .map(|operations| !operations.is_empty())
                        .unwrap_or(false)
                })
            {
                patches.insert(target.target.clone(), operations.clone());
            }
        }
        let document = serde_json::json!({
            "version": 1,
            "patches": patches,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize patch template: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if json
    {
        let text = serde_json::to_string_pretty(&explanation)
            .map_err(|err| AppError::Tool(format!("serialize explanation: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("query: {}", explanation.query);
    println!("profile: {}", explanation.profile);
    if explanation.matches.is_empty() && explanation.external_matches.is_empty()
    {
        println!("no content target matched");
    }
    if !explanation.external_matches.is_empty()
    {
        println!("external-tool targets:");
        for target in &explanation.external_matches
        {
            let chosen = target
                .chosen
                .as_deref()
                .map(|chosen| format!(" [apply: {chosen}]"))
                .unwrap_or_default();
            println!(
                "  {} (providers: {}){chosen}",
                target.target,
                target.providers.join(", ")
            );
        }
    }
    for target in explanation.matches
    {
        let winner = if target.winner.is_empty() {
            "none (winner override)".to_string()
        } else {
            target.winner.clone()
        };
        let override_note = target
            .winner_override
            .as_ref()
            .map(|over| format!(" [override: {over}]"))
            .unwrap_or_default();
        println!(
            "{} [{}] winner={winner}{override_note} mergeable={}",
            target.target, target.category, target.mergeable
        );
        for provider in target.providers
        {
            let folder = provider
                .modloader_folder
                .as_deref()
                .unwrap_or("(not modloader)");
            let priority = provider
                .modloader_priority
                .map(|priority| priority.to_string())
                .unwrap_or_else(|| "-".to_string());
            println!(
                "  {} load={} folder={} priority={}",
                provider.mod_id, provider.load_order, folder, priority
            );
        }
        for difference in target.differences
        {
            let source = difference.source.as_deref().unwrap_or("(source not found)");
            println!(
                "  [{}] {} ({}) {source}",
                difference.role, difference.mod_id, difference.comparison
            );
            print_line_differences(&difference.winner_lines, &difference.loser_lines);
            if difference.comparison == "text"
                && difference.winner_lines.is_empty()
                && difference.loser_lines.is_empty()
            {
                println!("    (no setting lines differ; comments, blank lines or ordering only)");
            }
        }
    }
    return Ok(());
}

fn handle_oiv_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("oiv needs a subcommand: inspect or export"))?;
    return match subcommand.as_str()
    {
        "inspect" => handle_oiv_inspect_command(iter.collect()),
        "export" => handle_oiv_export_command(iter.collect()),
        other => Err(usage_error(&format!(
            "unknown oiv subcommand `{other}`; expected `inspect` or `export`"
        ))),
    };
}

fn handle_oiv_inspect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut path: Option<PathBuf> = None;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if path.is_some()
                {
                    return Err(usage_error("oiv inspect takes exactly one package path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("oiv inspect needs a package path"))?;
    let package = inspect_oiv_package(&path)?;
    if json
    {
        let text = serde_json::to_string_pretty(&package)
            .map_err(|err| AppError::Tool(format!("serialize OpenIV package: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("package: {}", package.package);
    if let Some(name) = &package.name
    {
        println!("name: {name}");
    }
    if let Some(version) = &package.version
    {
        println!("version: {version}");
    }
    if let Some(author) = &package.author
    {
        println!("author: {author}");
    }
    println!("{} install target(s):", package.targets.len());
    for target in &package.targets
    {
        println!("  {} :: {}", target.archive, target.destination);
    }
    return Ok(());
}

fn handle_oiv_export_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let mut mod_id: Option<String> = None;
    let mut archive: Option<String> = None;
    let mut destination = String::new();
    let mut source_subdir: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut includes: Vec<String> = Vec::new();
    let mut all_files = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--archive" => {
                archive = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--archive requires an .rpf path"))?,
                );
            }
            "--dest" => {
                destination = iter
                    .next()
                    .ok_or_else(|| usage_error("--dest requires a path inside the archive"))?;
            }
            "--source" => {
                source_subdir = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--source requires a mod-relative folder"))?,
                );
            }
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a folder"))?,
                ));
            }
            "--include" => {
                includes.push(
                    iter.next()
                        .ok_or_else(|| usage_error("--include requires an extension or file name"))?,
                );
            }
            "--all-files" => all_files = true,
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
                if mod_id.is_some()
                {
                    return Err(usage_error("oiv export takes exactly one mod id"));
                }
                mod_id = Some(other.to_string());
            }
        }
    }
    let mod_id = mod_id.ok_or_else(|| usage_error("oiv export needs a mod id"))?;
    let archive = archive.ok_or_else(|| usage_error("oiv export needs --archive <path.rpf>"))?;
    let path = export_oiv(OivExportRequest {
        game_root: &game_root,
        mod_id: &mod_id,
        archive: &archive,
        destination: &destination,
        source_subdir: source_subdir.as_deref(),
        output: output.as_deref(),
        includes: &includes,
        all_files,
    })?;
    println!("oiv package: {}", path.display());
    println!("apply it manually in OpenIV; the manager did not touch the game.");
    return Ok(());
}

fn handle_preflight_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut force = false;
    let mut json = false;
    let mut verify_tree = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--json" => json = true,
            "--verify" => verify_tree = true,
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
                if profile.is_some()
                {
                    return Err(usage_error("preflight takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let outcome = preflight_profile_verified(&game_root, &profile, force, verify_tree)?;
    if json
    {
        let document = serde_json::json!({
            "profile": profile,
            "blockers": outcome.blockers,
            "warnings": outcome.warnings,
            "overrides": outcome.overrides,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preflight: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("preflight: {profile}");
        if outcome.blockers.is_empty()
        {
            println!("blockers: none");
        }
        else
        {
            println!("blockers:");
            for blocker in &outcome.blockers
            {
                println!("  - {blocker}");
            }
        }
        if !outcome.warnings.is_empty()
        {
            println!("warnings:");
            for warning in &outcome.warnings
            {
                println!("  - {warning}");
            }
        }
        if !outcome.overrides.is_empty()
        {
            println!("overrides (--force):");
            for line in &outcome.overrides
            {
                println!("  - {line}");
            }
        }
    }
    if outcome.is_blocked()
    {
        return Err(AppError::Usage(outcome.blocker_message()));
    }
    return Ok(());
}

fn handle_profile_for_save_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut save: Option<String> = None;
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
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if save.is_some()
                {
                    return Err(usage_error("profile-for-save takes one save name or path"));
                }
                save = Some(other.to_string());
            }
        }
    }
    let save = save.ok_or_else(|| usage_error("profile-for-save needs a save name or path"))?;
    let record = profile_for_save(&game_root, &save);
    if json
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save profile: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    return match record
    {
        Some(record) => {
            println!("save    : {}", record.save);
            println!("profile : {}", record.profile);
            if !record.journal.is_empty()
            {
                println!("journal : {}", record.journal);
            }
            if let Some(snapshot) = &record.snapshot
            {
                println!("snapshot: {snapshot}");
            }
            if record.mtime_unix > 0
            {
                println!("mtime   : {}", human_datetime(record.mtime_unix));
            }
            Ok(())
        }
        None => {
            println!("no recorded run produced save `{save}`");
            println!("Try `reconstruct --save <path> --mod-roots <folders>` for timestamp inference.");
            Ok(())
        }
    };
}

fn handle_reconstruct_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut save: Option<String> = None;
    let mut roots = Vec::new();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--save" => {
                save = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save requires a save name or path"))?,
                );
            }
            "--mod-roots" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--mod-roots requires a path-separated list"))?;
                roots.extend(env::split_paths(&value));
            }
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
    let save = save.ok_or_else(|| usage_error("reconstruct needs --save <name-or-path>"))?;
    if roots.is_empty()
    {
        roots = default_mod_roots();
    }
    if roots.is_empty()
    {
        return Err(usage_error(
            "no mod roots; pass --mod-roots <a;b> or set mod_roots in the config",
        ));
    }
    let reconstruction = reconstruct_save(&game_root, &save, &roots)?;
    if json
    {
        let text = serde_json::to_string_pretty(&reconstruction)
            .map_err(|err| AppError::Tool(format!("serialize reconstruction: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("save : {}", reconstruction.save);
    println!("mtime: {}", human_datetime(reconstruction.save_mtime_unix));
    match &reconstruction.known_profile
    {
        Some(record) => println!("recorded profile: {} ({})", record.profile, record.journal),
        None => println!("recorded profile: none"),
    }
    println!();
    println!("Archives modified at or before the save, closest first.");
    println!("This is timestamp inference, not a record of what the save saw.");
    if reconstruction.candidates.is_empty()
    {
        println!("  (no candidate archives under the given roots)");
    }
    for candidate in &reconstruction.candidates
    {
        println!(
            "  {:<6} {}  ({} before save)",
            candidate.confidence,
            candidate.archive,
            human_bytes(candidate.delta_seconds)
        );
    }
    return Ok(());
}

fn handle_modloader_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "prune".to_string());
    let mut dry_run = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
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
    if subcommand != "prune"
    {
        return Err(usage_error(&format!(
            "unknown modloader subcommand `{subcommand}`; expected prune"
        )));
    }
    let prune = prune_stale_managed_profiles(&game_root)?;
    if prune.removed_profiles.is_empty() && !prune.reset_active_profile
    {
        println!("modloader.ini has no stale managed profiles");
        return Ok(());
    }
    for profile in &prune.removed_profiles
    {
        println!("remove stale section: {profile}");
    }
    if prune.reset_active_profile
    {
        println!("reset [Folder.Config] Profile to Default (managed profile no longer exists)");
    }
    if dry_run
    {
        println!("dry run: modloader.ini not changed");
        return Ok(());
    }
    let content = prune
        .rendered
        .ok_or_else(|| AppError::Tool("prune produced no content".to_string()))?;
    let ini = game_root.join("modloader").join("modloader.ini");
    let journal = rewrite_game_file_journaled(&game_root, &ini, &content, "modloader-prune")?;
    println!("rewrote: {}", ini.display());
    println!("journal: {}", journal.display());
    println!("restore with: cleanup-run {}", journal.display());
    return Ok(());
}

fn handle_baseline_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "diff".to_string());
    let mut json = false;
    let mut game_root = default_game_root_path();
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
    match subcommand.as_str()
    {
        "create" => {
            let (path, count) = create_baseline(&game_root)?;
            println!("baseline: {} ({count} file(s))", path.display());
            Ok(())
        }
        "diff" => {
            let Some(diff) = diff_baseline(&game_root)? else {
                println!("no baseline yet; run `baseline create`");
                return Ok(());
            };
            if json
            {
                let text = serde_json::to_string_pretty(&diff)
                    .map_err(|err| AppError::Tool(format!("serialize baseline diff: {err}")))?;
                println!("{text}");
                return Ok(());
            }
            println!(
                "baseline {} file(s), {} unchanged, {} changed, {} missing",
                diff.baseline_files,
                diff.unchanged,
                diff.changed.len(),
                diff.missing.len()
            );
            for path in &diff.changed
            {
                println!("  changed {path}");
            }
            for path in &diff.missing
            {
                println!("  missing {path}");
            }
            return Ok(());
        }
        other => Err(usage_error(&format!(
            "unknown baseline subcommand `{other}`; expected create or diff"
        ))),
    }
}

fn handle_trash_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "list".to_string());
    let mut restore_batch: Option<String> = None;
    let mut force = false;
    let mut yes = false;
    let mut days: Option<u64> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--yes" => yes = true,
            "--json" => json = true,
            "--days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--days requires a number"))?;
                days = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| usage_error("--days requires a number"))?,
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
                if restore_batch.is_some()
                {
                    return Err(usage_error("trash restore takes one batch name"));
                }
                restore_batch = Some(other.to_string());
            }
        }
    }
    match subcommand.as_str()
    {
        "list" => {
            let batches = list_trash(&game_root)?;
            if json
            {
                let text = serde_json::to_string_pretty(&batches)
                    .map_err(|err| AppError::Tool(format!("serialize trash: {err}")))?;
                println!("{text}");
                return Ok(());
            }
            if batches.is_empty()
            {
                println!("trash is empty");
            }
            for batch in batches
            {
                println!(
                    "{}  {}  {} file(s)  {}",
                    batch.name,
                    human_datetime(batch.created_unix),
                    batch.entries.len(),
                    human_bytes(batch.bytes)
                );
                for entry in &batch.entries
                {
                    println!("  {}", entry.original);
                }
            }
            Ok(())
        }
        "restore" => {
            let batch = restore_batch
                .ok_or_else(|| usage_error("trash restore needs a batch name"))?;
            let restored = restore_trash(&game_root, &batch, force)?;
            println!("restored {restored} item(s) from {batch}");
            Ok(())
        }
        "empty" => {
            if !yes
            {
                return Err(usage_error("trash empty is permanent; re-run with --yes"));
            }
            let (batches, bytes) = empty_trash(&game_root, days)?;
            println!("emptied {batches} batch(es), freed {}", human_bytes(bytes));
            Ok(())
        }
        other => Err(usage_error(&format!(
            "unknown trash subcommand `{other}`; expected list, restore, or empty"
        ))),
    }
}

fn handle_gc_command(arguments: Vec<String>) -> Result<(), AppError>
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
        (number, 1024u64 * 1024 * 1024 * 1024)
    }
    else if let Some(number) = lower.strip_suffix("gb")
    {
        (number, 1024u64 * 1024 * 1024)
    }
    else if let Some(number) = lower.strip_suffix("mb")
    {
        (number, 1024u64 * 1024)
    }
    else if let Some(number) = lower.strip_suffix("kb")
    {
        (number, 1024u64)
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
            "{:<40} {:<16} {:<10} {} root(s)  {}",
            item.id,
            item.shape.as_deref().unwrap_or("-"),
            item.review.as_deref().unwrap_or("-"),
            item.roots.len(),
            if item.profiles.is_empty() {
                "(no profile)".to_string()
            } else {
                item.profiles.join(", ")
            }
        );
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
    println!("id      : {}", item.id);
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
        println!("option groups (include one with `--include`):");
        for line in option_tree_lines(&item.available_options)
        {
            println!("  {line}");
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
    let removal = remove_mod(&game_root, &id, keep_library)?;
    println!("removed mod: {}", removal.id);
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
            return print_satisfy_report(&report, json);
        }
        let requirements = collect_declared_requirements(&game_root, &profile_name)?;
        return print_declared_requirements(&profile_name, &requirements, json);
    }
    let statuses = collect_dependency_status(&game_root);
    return print_dependencies(&statuses, json);
}

/// Print the profile-wide line evidence behind text conflicts: one header per
/// target, then each provider's role, comparison and keyed line differences.
fn print_conflict_differences(report: &ConflictDifferenceReport)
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
        "{} file conflict(s); {} with line-level differences{cap_note}",
        report.conflicts, report.with_differences
    );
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
            print_line_differences(&difference.winner_lines, &difference.loser_lines);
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
fn print_line_differences(winner_lines: &[LineAt], loser_lines: &[LineAt])
{
    for pair in pair_lines_by_key(winner_lines, loser_lines)
    {
        print_line_pair(&pair);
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

fn print_declared_requirements(
    profile: &str,
    requirements: &[DeclaredRequirement],
    json: bool,
) -> Result<(), AppError>
{
    if json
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

fn print_satisfy_report(report: &DeclaredSatisfyReport, json: bool) -> Result<(), AppError>
{
    if json
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "profile `{}`: {} declared requirement(s); {} provider(s) enabled, {} missing",
        report.profile,
        report.requirements,
        report.enabled.len(),
        report.missing.len()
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
    let path = fetch_dependency(
        &game_root,
        &id,
        confirmed,
        allow_unverified,
        url.as_deref(),
        sha256.as_deref(),
    )?;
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
        if let Some(parent) = default_game_root_path().parent()
        {
            roots.push(parent.to_path_buf());
        }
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
        let result = apply_adopt(&game_root, &name, activate, merge)?;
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
            candidate.confidence * 100.0,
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

fn handle_saves_command(arguments: Vec<String>) -> Result<(), AppError>
{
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
        "restore" => {
            let selector = positional.get(1).ok_or_else(|| {
                usage_error("saves restore needs a snapshot id or directory")
            })?;
            if !yes
            {
                return Err(usage_error(
                    "saves restore overwrites live saves; re-run with --yes (and --force if newer)",
                ));
            }
            let result = restore_save_snapshot(&game_root, &policy, selector, force)?;
            println!("restored snapshot: {}", result.snapshot);
            println!("files restored   : {}", result.restored);
            if let Some(safety) = &result.safety_snapshot
            {
                println!("pre-restore copy : {safety}");
            }
            return Ok(());
        }
        "prune" => {
            prune_save_snapshots(&policy)?;
            println!("pruned: {}", policy.backup_dir.display());
            return Ok(());
        }
        "policy" => {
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
        other => {
            return Err(AppError::Usage(format!(
                "unknown saves subcommand `{other}`; expected discover, snapshot, history, record, restore, prune, or policy"
            )));
        }
    }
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
    if records.is_empty()
    {
        println!("(no save provenance recorded)");
        return Ok(());
    }
    for record in records
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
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

fn handle_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("preset needs a subcommand: inspect or mix"))?;
    let mut json = false;
    let mut dry_run = false;
    let mut output: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut overlay_from: Option<String> = None;
    let mut plan: Option<PathBuf> = None;
    let mut save_plan: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut only: Vec<String> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--output" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a path"))?;
                output = Some(PathBuf::from(value));
            }
            "--target" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--target needs a game-relative path"))?;
                target = Some(value);
            }
            "--from" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--from needs a mod id"))?;
                overlay_from = Some(value);
            }
            "--plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--plan needs a path"))?;
                plan = Some(PathBuf::from(value));
            }
            "--save-plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--save-plan needs a path"))?;
                save_plan = Some(PathBuf::from(value));
            }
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
            "--only" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--only needs a selector"))?;
                only.push(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "inspect" => handle_preset_inspect(&positional, json),
        "diff" => handle_preset_diff(&positional, json),
        "mix" => handle_preset_mix(
            &positional,
            PresetMixRequest {
                output,
                only,
                dry_run,
                save_plan,
            },
        ),
        "mix-plan" => handle_preset_mix_plan(
            &positional,
            PresetMixPlanRequest {
                plan,
                output,
                dry_run,
                json,
            },
        ),
        "export-patches" => handle_preset_export(
            &positional,
            PresetExportRequest {
                output,
                target,
                only,
                dry_run,
            },
        ),
        "diff-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_diff_profile(PresetProfileRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                only: &only,
                dry_run,
                json,
            })
        }
        "mix-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_mix_profile(PresetProfileRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                only: &only,
                dry_run,
                json,
            })
        }
        other => Err(AppError::Usage(format!(
            "unknown preset subcommand `{other}`; expected inspect, diff, mix, export-patches or mix-profile"
        ))),
    };
}

fn handle_preset_diff(positional: &[String], json: bool) -> Result<(), AppError>
{
    if positional.len() < 2
    {
        return Err(usage_error("preset diff needs <base> and <overlay> files"));
    }
    let base_text = read_capped(Path::new(&positional[0]), MAX_CONTROL_FILE_BYTES)?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let differences = diff_presets(&base_text, &overlay);
    if json
    {
        let text = serde_json::to_string_pretty(&differences)
            .map_err(|err| AppError::Tool(format!("serialize preset diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if differences.is_empty()
    {
        println!("no differences");
        return Ok(());
    }
    print_preset_differences(&differences);
    return Ok(());
}

fn print_preset_differences(differences: &[crate::planning::PresetDifference])
{
    for difference in differences
    {
        let label = difference
            .section
            .as_deref()
            .map(|section| format!("[{section}] {}", difference.key))
            .unwrap_or_else(|| difference.key.clone());
        match (&difference.base, &difference.overlay)
        {
            (Some(base), Some(overlay)) => println!(
                "{label}: base={} (line {}) overlay={} (line {})",
                base.value, base.line, overlay.value, overlay.line
            ),
            (Some(base), None) => {
                println!(
                    "{label}: base={} (line {}) (only in base)",
                    base.value, base.line
                );
            }
            (None, Some(overlay)) => println!(
                "{label}: overlay={} (line {}) (only in overlay)",
                overlay.value, overlay.line
            ),
            (None, None) => {}
        }
    }
}

struct PresetExportRequest
{
    output: Option<PathBuf>,
    target: Option<String>,
    only: Vec<String>,
    dry_run: bool,
}

fn handle_preset_export(
    positional: &[String],
    request: PresetExportRequest,
) -> Result<(), AppError>
{
    if positional.len() < 2
    {
        return Err(usage_error(
            "preset export-patches needs <base> and <overlay> files",
        ));
    }
    let Some(target) = request.target else {
        return Err(usage_error(
            "preset export-patches needs --target <game-relative path>",
        ));
    };
    let Some(output) = request.output else {
        return Err(usage_error("preset export-patches needs --output <file>"));
    };
    let base_text = read_capped(Path::new(&positional[0]), MAX_CONTROL_FILE_BYTES)?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let document = preset_patch_document(&base_text, &overlay, &request.only, &target)?;
    let operations = document
        .get("patches")
        .and_then(|patches| patches.get(&target))
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    println!("operations: {operations}");
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset patches: {err}")))?;
    write_text_atomic(&output, &format!("{text}\n"))?;
    println!("wrote: {}", output.display());
    return Ok(());
}

fn handle_preset_inspect(positional: &[String], json: bool) -> Result<(), AppError>
{
    let path = positional
        .first()
        .ok_or_else(|| usage_error("preset inspect needs a file"))?;
    let entries = inspect_preset(Path::new(path))?;
    if json
    {
        let text = serde_json::to_string_pretty(&entries)
            .map_err(|err| AppError::Tool(format!("serialize preset: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    for entry in &entries
    {
        let section = entry
            .section
            .as_deref()
            .map(|section| format!("[{section}] "))
            .unwrap_or_default();
        println!("{section}{} = {} (line {})", entry.key, entry.value, entry.line);
    }
    return Ok(());
}

struct PresetMixRequest
{
    output: Option<PathBuf>,
    only: Vec<String>,
    dry_run: bool,
    save_plan: Option<PathBuf>,
}

fn handle_preset_mix(
    positional: &[String],
    request: PresetMixRequest,
) -> Result<(), AppError>
{
    if positional.len() < 2
    {
        return Err(usage_error("preset mix needs <base> and <overlay> files"));
    }
    let Some(output) = request.output else {
        return Err(usage_error("preset mix needs --output <file> (or --dry-run)"));
    };
    let base_text = read_capped(Path::new(&positional[0]), MAX_CONTROL_FILE_BYTES)?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let mixed = mix_presets(&base_text, &overlay, &request.only);
    println!("applied: {}", mixed.applied);
    for key in &mixed.unmatched_keys
    {
        println!("unmatched key: {key}");
    }
    for selector in &mixed.unmatched_selectors
    {
        println!("selector matched nothing: {selector}");
    }
    if let Some(plan_path) = &request.save_plan
    {
        let picks = vec![PresetMixPlanPick {
            from: positional[1].clone(),
            only: request.only.clone(),
        }];
        let document = preset_mix_plan_document(&picks);
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        write_text_atomic(plan_path, &format!("{text}\n"))?;
        println!("plan: {}", plan_path.display());
    }
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    write_text_atomic(&output, &mixed.text)?;
    println!("wrote: {}", output.display());
    return Ok(());
}

struct PresetMixPlanRequest
{
    plan: Option<PathBuf>,
    output: Option<PathBuf>,
    dry_run: bool,
    json: bool,
}

fn handle_preset_mix_plan(
    positional: &[String],
    request: PresetMixPlanRequest,
) -> Result<(), AppError>
{
    let Some(base_path) = positional.first() else {
        return Err(usage_error("preset mix-plan needs a <base> file"));
    };
    let Some(plan_path) = request.plan else {
        return Err(usage_error("preset mix-plan needs --plan <file>"));
    };
    let Some(output) = request.output else {
        return Err(usage_error(
            "preset mix-plan needs --output <file> (or --dry-run)",
        ));
    };
    let base_text = read_capped(Path::new(base_path), MAX_CONTROL_FILE_BYTES)?;
    let picks = read_preset_mix_plan(&plan_path)?;
    let (mixed_text, reports) = mix_preset_plan(&base_text, &picks)?;
    let applied: usize = reports.iter().map(|report| report.applied).sum();
    if request.json
    {
        let document = serde_json::json!({
            "base": base_path,
            "output": output.display().to_string(),
            "applied": applied,
            "picks": reports,
        });
        let report_text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        println!("{report_text}");
    }
    else
    {
        println!("applied: {applied}");
        for (index, report) in reports.iter().enumerate()
        {
            println!(
                "pick {}: {} applied {}",
                index + 1,
                report.source,
                report.applied
            );
            for key in &report.unmatched_keys
            {
                println!("  unmatched key: {key}");
            }
            for selector in &report.unmatched_selectors
            {
                println!("  selector matched nothing: {selector}");
            }
        }
    }
    if request.dry_run
    {
        if !request.json
        {
            println!("dry run: would write {}", output.display());
        }
        return Ok(());
    }
    write_text_atomic(&output, &mixed_text)?;
    if !request.json
    {
        println!("wrote: {}", output.display());
    }
    return Ok(());
}

fn handle_compose_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut picks: Vec<ComposePick> = Vec::new();
    let mut skips: Vec<String> = Vec::new();
    let mut save_plan: Option<PathBuf> = None;
    let mut import_after = false;
    let mut dry_run = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--take" => {
                let pattern = iter
                    .next()
                    .ok_or_else(|| usage_error("--take needs a target pattern"))?;
                picks.push(ComposePick {
                    pattern,
                    family: None,
                    from: None,
                    skip: Vec::new(),
                });
            }
            "--plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--plan needs a compose plan file"))?;
                picks.extend(read_compose_plan(Path::new(&value))?);
            }
            "--save-plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--save-plan needs a path"))?;
                save_plan = Some(PathBuf::from(value));
            }
            "--skip" => {
                let pattern = iter
                    .next()
                    .ok_or_else(|| usage_error("--skip needs a target pattern"))?;
                skips.push(pattern);
            }
            "--take-family" => {
                let family = iter
                    .next()
                    .ok_or_else(|| usage_error("--take-family needs a family name"))?;
                picks.push(ComposePick {
                    pattern: String::new(),
                    family: Some(family),
                    from: None,
                    skip: Vec::new(),
                });
            }
            "--from" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--from needs a mod id"))?;
                let Some(last) = picks.last_mut() else {
                    return Err(usage_error("--from must follow a --take"));
                };
                last.from = Some(value);
            }
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            "--import" => import_after = true,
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
                if output.is_some()
                {
                    return Err(usage_error("compose takes exactly one output folder"));
                }
                output = Some(PathBuf::from(other));
            }
        }
    }
    let Some(output) = output else {
        return Err(usage_error("compose needs an output package folder"));
    };
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let options = ComposeOptions {
        profile: profile.clone(),
        output,
        picks,
        skips,
        dry_run,
    };
    let report = compose_package(&game_root, &options)?;
    if import_after
    {
        if report.dry_run
        {
            return Err(usage_error("--import cannot be combined with --dry-run"));
        }
        import_composed_package(&game_root, &profile, &options.output)?;
    }
    if let Some(plan_path) = &save_plan
    {
        let document = compose_plan_document(&options.picks);
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize compose plan: {err}")))?;
        write_text_atomic(plan_path, &format!("{text}
"))?;
        println!("plan: {}", plan_path.display());
    }
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize compose report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "composed: {} file(s) from profile {}",
        report.files.len(),
        report.profile
    );
    for file in &report.files
    {
        println!("  {} <- {}", file.target, file.mod_id);
    }
    for unmatched in &report.unmatched
    {
        println!("unmatched: {unmatched}");
    }
    if !report.dry_run
    {
        println!("manifest: {}", report.manifest);
    }
    return Ok(());
}

fn handle_foreign_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("foreign needs a subcommand: scan, state or diff"))?;
    let mut json = false;
    let mut path: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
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
                if path.is_some()
                {
                    return Err(usage_error("foreign takes one path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let Some(path) = path else {
        return Err(usage_error(
            "foreign scan needs a folder of archives; state/diff need an installed.ini",
        ));
    };
    return match subcommand.as_str()
    {
        "scan" => foreign_scan_report(&path, json),
        "state" => foreign_state_report(&path, json),
        "diff" =>
        {
            let diff = diff_foreign_state(
                &path,
                game_root.as_deref(),
                profile.as_deref(),
            )?;
            foreign_diff_report(&diff, json)
        }
        other => Err(AppError::Usage(format!(
            "unknown foreign subcommand `{other}`; expected scan, state or diff"
        ))),
    };
}

fn foreign_scan_report(directory: &Path, json: bool) -> Result<(), AppError>
{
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

fn foreign_state_report(path: &Path, json: bool) -> Result<(), AppError>
{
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

fn foreign_diff_report(diff: &ForeignStateDiff, json: bool) -> Result<(), AppError>
{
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

struct PresetProfileRequest<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    target: Option<String>,
    overlay_from: Option<String>,
    only: &'a [String],
    dry_run: bool,
    json: bool,
}

fn handle_preset_mix_profile(request: PresetProfileRequest<'_>) -> Result<(), AppError>
{
    let Some(target) = request.target else {
        return Err(usage_error("preset mix-profile needs --target <game-relative path>"));
    };
    let Some(overlay_from) = request.overlay_from else {
        return Err(usage_error(
            "preset mix-profile needs --from <mod-id> (the losing provider to remix from)",
        ));
    };
    let report = mix_profile_preset(MixProfilePresetRequest {
        game_root: request.game_root,
        profile: request.profile,
        target: &target,
        overlay_mod: &overlay_from,
        selectors: request.only,
        dry_run: request.dry_run,
    })?;
    if request.json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize preset mix report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "target: {} (winner {})",
        report.target, report.base_mod
    );
    println!("overlay: {}", report.overlay_mod);
    println!("operations: {}", report.operations);
    for key in &report.unmatched_keys
    {
        println!("unmatched key: {key}");
    }
    for selector in &report.unmatched_selectors
    {
        println!("selector matched nothing: {selector}");
    }
    if report.applied
    {
        println!("patches written to profile {}", report.profile);
    }
    else
    {
        println!("dry run: no patches written");
    }
    return Ok(());
}

fn handle_preset_diff_profile(request: PresetProfileRequest<'_>) -> Result<(), AppError>
{
    let Some(target) = request.target else {
        return Err(usage_error("preset diff-profile needs --target <game-relative path>"));
    };
    let report = diff_profile_preset(PresetProfileDiffRequest {
        game_root: request.game_root,
        profile: request.profile,
        target: &target,
        overlay_mod: request.overlay_from.as_deref(),
    })?;
    if request.json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize preset diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "target: {} (winner {})",
        report.target, report.base_mod
    );
    println!("overlay: {}", report.overlay_mod);
    if report.differences.is_empty()
    {
        println!("no differences");
        return Ok(());
    }
    print_preset_differences(&report.differences);
    return Ok(());
}

fn handle_assets_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut family: Option<String> = None;
    let mut pattern: Option<String> = None;
    let mut from_mod: Option<String> = None;
    let mut external = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--external" => external = true,
            "--family" => {
                family = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--family needs a name"))?,
                );
            }
            "--match" => {
                pattern = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--match needs a pattern"))?,
                );
            }
            "--from" => {
                from_mod = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from needs a mod id"))?,
                );
            }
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
                    return Err(usage_error("assets takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if external
    {
        // Files external-tool steps declare they write (OpenIV manifests), even
        // when only one mod writes one: the inventory asset picking misses when
        // content lives inside archives.
        let report = collect_manual_step_inventory(&game_root, &profile)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize external targets: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!(
            "{} external-tool target(s) in profile {profile}",
            report.targets.len()
        );
        for target in report.targets.iter().take(ASSETS_SAMPLE)
        {
            println!("  {} [{}]", target.target, target.providers.join(", "));
        }
        if report.targets.len() > ASSETS_SAMPLE
        {
            println!(
                "  … and {} more",
                report.targets.len() - ASSETS_SAMPLE
            );
        }
        for manifest in &report.unreadable
        {
            println!("  unreadable manifest: {manifest}");
        }
        return Ok(());
    }
    let assets = list_profile_assets(
        &game_root,
        &profile,
        AssetFilter {
            family: family.as_deref(),
            pattern: pattern.as_deref(),
            from_mod: from_mod.as_deref(),
        },
    )?;
    if json
    {
        let text = serde_json::to_string_pretty(&assets)
            .map_err(|err| AppError::Tool(format!("serialize assets: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} asset(s) in profile {profile}", assets.len());
    for asset in assets.iter().take(ASSETS_SAMPLE)
    {
        println!("  {} [{}]", asset.target, asset.providers.join(", "));
    }
    if assets.len() > ASSETS_SAMPLE
    {
        println!("  … and {} more", assets.len() - ASSETS_SAMPLE);
    }
    return Ok(());
}

fn handle_configs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut pattern: Option<String> = None;
    let mut from_mod: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--match" => {
                pattern = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--match needs a pattern"))?,
                );
            }
            "--from" => {
                from_mod = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from needs a mod id"))?,
                );
            }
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
                    return Err(usage_error("configs takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let configs = list_profile_configs(
        &game_root,
        &profile,
        ConfigFilter {
            pattern: pattern.as_deref(),
            from_mod: from_mod.as_deref(),
        },
    )?;
    if json
    {
        let text = serde_json::to_string_pretty(&configs)
            .map_err(|err| AppError::Tool(format!("serialize configs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} config(s) in profile {profile}", configs.len());
    for config in configs.iter().take(ASSETS_SAMPLE)
    {
        println!(
            "  {} [{}] {} setting(s)",
            config.target,
            config.providers.join(", "),
            config.settings
        );
    }
    if configs.len() > ASSETS_SAMPLE
    {
        println!("  … and {} more", configs.len() - ASSETS_SAMPLE);
    }
    return Ok(());
}

/// How many assets the text listing shows before summarizing.
const ASSETS_SAMPLE: usize = 50;

fn handle_dev_link_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut target: Option<String> = None;
    let mut id: Option<String> = None;
    let mut source_subpath: Option<String> = None;
    let mut source: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--profile" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--profile needs a name"))?;
                profile = Some(safe_name(&value));
            }
            "--target" => {
                target = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--target needs a game-relative path"))?,
                );
            }
            "--id" => {
                id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--id needs a name"))?,
                );
            }
            "--source" => {
                source_subpath = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--source needs a relative path"))?,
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
                if source.is_some()
                {
                    return Err(usage_error("dev-link takes one source folder"));
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    let Some(source) = source else {
        return Err(usage_error("dev-link needs a working folder"));
    };
    let Some(target) = target else {
        return Err(usage_error("dev-link needs --target <game-relative path>"));
    };
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report = link_dev_folder(DevLinkRequest {
        game_root: &game_root,
        profile: &profile,
        source: &source,
        target: &target,
        id: id.as_deref(),
        source_subpath: source_subpath.as_deref(),
    })?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize dev link: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "linked: {} ({} file(s)) from {} into profile {}",
        report.id,
        report.files,
        report.source,
        report.profile
    );
    println!("target: {}", report.target);
    println!("config : {}", report.config);
    println!("manifest: {}", report.manifest);
    return Ok(());
}

/// Import a composed package into the library and add it to the profile it was
/// built from, so a remixed pack is usable in one step.
fn import_composed_package(
    game_root: &Path,
    profile: &str,
    output: &Path,
) -> Result<(), AppError>
{
    let import_options = CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: profile.to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let _run_lock = acquire_run_lock(game_root)?;
    import_package_with_options(output, &import_options, false, false)?;
    let config = state_directory(game_root)
        .join("mods")
        .join(package_id(output))
        .join("mod.json");
    add_mod_to_profile_json(game_root, profile, &config)?;
    println!("imported composed package: {}", package_id(output));
    return Ok(());
}
