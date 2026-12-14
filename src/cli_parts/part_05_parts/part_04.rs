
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
            return print_satisfy_report(&report, OutputMode::from_json(json));
        }
        let requirements = collect_declared_requirements(&game_root, &profile_name)?;
        return print_declared_requirements(&profile_name, &requirements, OutputMode::from_json(json));
    }
    let statuses = collect_dependency_status(&game_root);
    return print_dependencies(&statuses, OutputMode::from_json(json));
}

const CROSS_KIND_ROWS_SHOWN: usize = 20;

fn print_satisfy_report(report: &DeclaredSatisfyReport, json: OutputMode) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "profile `{}`: {} declared requirement(s); {} provider(s) enabled, {} missing, {} version-mismatched, {} held back by a declared conflict",
        report.profile,
        report.requirements,
        report.enabled.len(),
        report.missing.len(),
        report.refused.len(),
        report.conflicting.len()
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
    for requirement in &report.refused
    {
        print_declared_line(requirement);
    }
    for requirement in &report.conflicting
    {
        print_declared_line(requirement);
    }
    return Ok(());
}

fn print_declared_requirements(
    profile: &str,
    requirements: &[DeclaredRequirement],
    json: OutputMode,
) -> Result<(), AppError>
{
    if json.is_json()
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

/// Per-mod wins and losses across the profile's conflicting files, ordered by
/// who loses most, then the winner/loser pairs those losses come from.
fn print_mod_conflict_summary(profile: &str, report: &ModConflictReport)
{
    println!("profile: {profile}");
    if report.mods.is_empty()
    {
        println!("no file conflicts in this profile");
    }
    else
    {
        println!(
            "{} mod(s) share file targets (wins = this mod's copy lands; losses = another mod's copy lands; `conflicts --diff` separates byte-identical copies):",
            report.mods.len()
        );
    }
    for entry in &report.mods
    {
        let undecided = if entry.undecided > 0
        {
            format!(", {} undecided", entry.undecided)
        }
        else
        {
            String::new()
        };
        println!(
            "  {}: wins {}, loses {}{undecided}",
            entry.mod_id, entry.wins, entry.losses
        );
    }
    if !report.shadowed.is_empty()
    {
        println!(
            "{} mod(s) install no copyable file (every target they provide is won by another mod):",
            report.shadowed.len()
        );
        for shadowed in &report.shadowed
        {
            println!(
                "  {}: {} target(s), {} wins {}",
                shadowed.mod_id, shadowed.provided, shadowed.winner, shadowed.won_by_winner
            );
        }
    }
    if !report.pairs.is_empty()
    {
        println!(
            "{} mod-vs-mod pair(s) set which copy lands (swap the pair to flip the landing; `--diff` shows which copies actually differ):",
            report.pairs.len()
        );
        for pair in &report.pairs
        {
            println!(
                "  {} lands over {} for {} shared file(s)",
                pair.winner, pair.loser, pair.files
            );
        }
    }
    if report.steps.shared > 0
    {
        println!(
            "{} shared external-tool target(s): {} decided, {} undecided (apply one per target; `step-suggest --apply` records the load-order default):",
            report.steps.shared, report.steps.decided, report.steps.undecided
        );
        for provider in &report.steps.suggested_providers
        {
            println!(
                "  {} would be applied for {} undecided target(s)",
                provider.mod_id, provider.targets
            );
        }
    }
    if !report.cross_kind.is_empty()
    {
        println!(
            "{} file(s) are both copied by a mod and written by another mod's external-tool step (the step overwrites the copy; apply one):",
            report.cross_kind.len()
        );
        for collision in report.cross_kind.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
        if report.cross_kind.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                report.cross_kind.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
    if !report.bootstrap.is_empty()
    {
        println!(
            "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy them; install one provider):",
            report.bootstrap.len()
        );
        for collision in report.bootstrap.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
    }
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
    let path = fetch_dependency(&game_root, &id, DependencyFetch {
        confirmed,
        allow_unverified,
        url_override: url.as_deref(),
        sha_override: sha256.as_deref(),
    })?;
    println!("downloaded: {}", path.display());
    return Ok(());
}

pub(crate) fn print_dependencies(
    statuses: &[DependencyStatus],
    json: OutputMode,
) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(statuses)
            .map_err(|err| AppError::Tool(format!("serialize dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if statuses.is_empty()
    {
        println!("no dependencies to check: the built-in catalog covers GTA San Andreas; list this game's in a dependency catalog (`deps --write-catalog <path>`)");
    }
    for status in statuses
    {
        let state = if status.found { "present" } else { "missing" };
        let optional = if status.optional { " optional" } else { "" };
        println!("{:<22} {:<8}{}  {}", status.id, state, optional, status.name);
        if !status.evidence.is_empty()
        {
            println!("  found: {}", status.evidence.join(", "));
        }
        if !status.required_by.is_empty()
        {
            println!("  required by: {}", status.required_by.join(", "));
        }
        if !status.has_source
        {
            println!("  no fetch source configured (add one in the dependency catalog)");
        }
        if !status.notes.is_empty()
        {
            println!("  note: {}", status.notes);
        }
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
