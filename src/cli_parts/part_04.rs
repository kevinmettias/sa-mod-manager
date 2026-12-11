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

/// Read `--lines N`: a positive count of line differences printed per target.
fn parse_line_limit(iter: &mut impl Iterator<Item = String>) -> Result<usize, AppError>
{
    let value = iter
        .next()
        .ok_or_else(|| usage_error("--lines needs a number"))?;
    let parsed = value
        .trim()
        .parse::<usize>()
        .map_err(|_| usage_error("--lines needs a whole number of line differences"))?;
    if parsed == 0
    {
        return Err(usage_error("--lines needs a number of at least 1"));
    }
    return Ok(parsed);
}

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
                limit = value.trim().parse::<usize>().map_err(|_| {
                    usage_error("--limit needs a whole number of conflict entries")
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
    let mut lines: Option<usize> = None;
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
            "--lines" => lines = Some(parse_line_limit(&mut iter)?),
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
    if lines.is_some() && !diff
    {
        return Err(usage_error("--lines only applies with --diff"));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let explanation = explain_target_with_diff(
        &game_root,
        &profile,
        &query,
        if diff
        {
            DifferenceDetail::Include
        }
        else
        {
            DifferenceDetail::Omit
        },
    )?;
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
    if explanation.matches.is_empty()
        && explanation.external_matches.is_empty()
        && explanation.cross_kind.is_empty()
        && explanation.bootstrap_matches.is_empty()
    {
        println!("no content target matched");
    }
    if !explanation.cross_kind.is_empty()
    {
        println!("copied and also written by an external-tool step:");
        for collision in &explanation.cross_kind
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
    }
    if !explanation.bootstrap_matches.is_empty()
    {
        println!("duplicated runtime/bootstrap files:");
        for collision in &explanation.bootstrap_matches
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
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
        let protected_note = target
            .protected
            .as_deref()
            .map(|kind| format!(" protected={kind} (a run never copies it)"))
            .unwrap_or_default();
        let documentation_note = if target.documentation {
            " documentation-only"
        } else {
            ""
        };
        println!(
            "{} [{}] winner={winner}{override_note} mergeable={}{protected_note}{documentation_note}",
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
            print_line_differences(&difference.winner_lines, &difference.loser_lines, lines);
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

/// Apply one conflict-pair decision: the losing mod is moved immediately after
/// the winning one, so its copies win their shared files on the next run.
fn handle_conflict_prefer_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let winner = cursor.required("winning mod id")?;
    let loser = cursor.required("losing mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    prefer_conflict_copy(&game_root, &profile, &winner, &loser)?;
    println!("profile {profile}: {loser} now loads after {winner}");
    return Ok(());
}

fn handle_mod_repair_package_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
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
                    return Err(usage_error("mod repair-package takes one mod id"));
                }
                id = Some(safe_name(other));
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod repair-package needs a mod id"))?;
    let repaired = repair_mod_config_package(&game_root, &id)?;
    println!("mod {id}: package path repaired to {}", repaired.display());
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
    let outcome = preflight_profile_verified(&game_root, &profile, ForceMode::from_force(force), if verify_tree { HashDepth::Full } else { HashDepth::Quick })?;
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
        Some(record) => print_save_profile_record(&record),
        None => {
            println!("no recorded run produced save `{save}`");
            println!("Try `reconstruct --save <path> --mod-roots <folders>` for timestamp inference.");
            Ok(())
        }
    };
}

/// Print a recorded save profile as a human-readable block.
fn print_save_profile_record(record: &SaveProfileRecord) -> Result<(), AppError>
{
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
    return Ok(());
}

/// Print the current baseline difference, as JSON or a human list.
fn print_baseline_diff(game_root: &Path, json: bool) -> Result<(), AppError>
{

    let Some(diff) = diff_baseline(game_root)? else {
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

/// List the manager trash batches, as JSON or a human list.
fn print_trash_list(game_root: &Path, json: bool) -> Result<(), AppError>
{
    let batches = list_trash(game_root)?;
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
    return Ok(());
}

/// Restore one batch, refusing before moving anything if a destination exists
/// and the user did not ask to replace it.
fn restore_trash_command(
    game_root: &Path,
    batch: Option<String>,
    force: bool,
) -> Result<(), AppError>
{
    let batch = batch.ok_or_else(|| usage_error("trash restore needs a batch name"))?;
    let _lock = acquire_run_lock(game_root)?;
    let restored = restore_trash(game_root, &batch, ForceMode::from_force(force))?;
    println!("restored {restored} item(s) from {batch}");
    return Ok(());
}

fn empty_trash_command(
    game_root: &Path,
    days: Option<u64>,
    confirmed: bool,
) -> Result<(), AppError>
{
    if !confirmed
    {
        return Err(usage_error("trash empty is permanent; re-run with --yes"));
    }
    let _lock = acquire_run_lock(game_root)?;
    let (batches, bytes) = empty_trash(game_root, days)?;
    println!("emptied {batches} batch(es), freed {}", human_bytes(bytes));
    return Ok(());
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
        "diff" => print_baseline_diff(&game_root, json),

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
        "list" => print_trash_list(&game_root, json),
        "restore" => restore_trash_command(&game_root, restore_batch, force),
        "empty" => empty_trash_command(&game_root, days, yes),
        other => Err(usage_error(&format!(
            "unknown trash subcommand `{other}`; expected list, restore, or empty"
        ))),
    }
}

