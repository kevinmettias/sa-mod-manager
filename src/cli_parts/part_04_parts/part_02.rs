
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
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if difference.comparison == "text"
                && difference.winner_lines.is_empty()
                && difference.loser_lines.is_empty()
            {
                println!("    (no setting lines differ; comments, blank lines or ordering only)");
            }
        }
    }
    for conflict in &explanation.modloader_conflicts
    {
        let contenders: Vec<String> = conflict
            .contenders
            .iter()
            .map(|contender| format!("{} ({})", contender.folder, contender.priority))
            .collect();
        println!(
            "ModLoader loads {} from {} (by priority: {})",
            conflict.asset,
            conflict.winner(),
            contenders.join(", ")
        );
    }
    for asset in &explanation.modloader_ignored
    {
        println!("ModLoader loads {asset} from no mod folder: the profile ignores it (IgnoreFiles)");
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
    match prefer_conflict_copy(&game_root, &profile, &winner, &loser)?
    {
        ConflictPreference::Moved => println!("profile {profile}: {loser} now loads after {winner}, so its copies win"),
        ConflictPreference::AlreadyLoadsAfter => println!(
            "profile {profile}: {loser} already loaded after {winner}, so its copies already won; to make {winner}'s copies win, run `conflict-prefer {profile} {loser} {winner}`"
        ),
    }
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
