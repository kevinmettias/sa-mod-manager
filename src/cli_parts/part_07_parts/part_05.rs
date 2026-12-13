
fn handle_update_plan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut mod_id: Option<String> = None;
    let mut excludes: BTreeSet<String> = BTreeSet::new();
    let mut include_dependencies = true;
    let mut profile_only = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--mod" => mod_id = iter.next(),
            "--exclude" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--exclude needs a mod id"))?;
                excludes.insert(value);
            }
            "--no-dependencies" => include_dependencies = false,
            "--profile-only" => profile_only = true,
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
                if profile.is_some()
                {
                    return Err(usage_error("update plan takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let mut plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: mod_id.as_deref(),
        include_dependencies,
        profile_only,
    })?;
    if !excludes.is_empty()
    {
        for item in &mut plan.items
        {
            if excludes.contains(&item.mod_id)
            {
                item.include = false;
            }
        }
        write_update_plan(&game_root, &plan)?;
    }
    if json
    {
        print_json_report(&plan)?;
        return Ok(());
    }
    print_update_plan_text(&plan);
    return Ok(());
}

fn handle_update_all_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut scope = "imported".to_string();
    let mut archive_values: Vec<String> = Vec::new();
    let mut yes = false;
    let mut dry_run = false;
    let mut stop_on_error = crate::settings::is_update_stop_on_error();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--scope" => {
                scope = iter
                    .next()
                    .ok_or_else(|| usage_error("--scope needs imported or profile"))?
            }
            "--stop-on-error" => stop_on_error = true,
            "--continue-on-error" => stop_on_error = false,
            "--archive" => {
                if let Some(value) = iter.next()
                {
                    archive_values.push(value);
                }
            }
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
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
                if profile.is_some()
                {
                    return Err(usage_error("update all takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    if !matches!(scope.as_str(), "imported" | "profile")
    {
        return Err(usage_error("update all --scope must be imported or profile"));
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: scope == "profile",
    })?;
    if !yes || dry_run
    {
        if json
        {
            print_json_report(&plan)?;
        }
        else
        {
            print_update_plan_text(&plan);
            if !yes
            {
                println!("review only; re-run with --yes (and --archive id=path for local files) to apply");
            }
        }
        return Ok(());
    }
    let archives = parse_archives(&archive_values)?;
    crate::reporting::set_quiet(json);
    let printer = update_progress_printer(json);
    let report = apply_update_plan(UpdateApplyRequest {
        game_root: &game_root,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: true,
        stop_on_error,
        progress: Some(&printer),
    })?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "batch: {}  status: {}",
        report.batch.batch_id, report.batch.status
    );
    for item in &report.batch.items
    {
        println!(
            "  {}  {} -> {}  {}{}",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            item.status,
            item.error
                .as_ref()
                .map(|error| format!("  ({error})"))
                .unwrap_or_default()
        );
    }
    if let Some(root) = &report.environment_rebuilt
    {
        println!("rebuilt environment: {root}");
    }
    for note in &report.batch.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

fn parse_archives(values: &[String]) -> Result<BTreeMap<String, PathBuf>, AppError>
{
    let mut archives = BTreeMap::new();
    for value in values
    {
        let (mod_id, path) = value
            .split_once('=')
            .ok_or_else(|| usage_error("--archive needs MOD-ID=PATH"))?;
        // Keyed like the plan's items: by the mod's normalised id.
        archives.insert(safe_name(mod_id.trim()), PathBuf::from(path));
    }
    return Ok(archives);
}

/// A text progress printer: one line per stage change and per 10% of a
/// download. JSON output stays clean.
fn update_progress_printer(json: bool) -> impl Fn(UpdateApplyProgress)
{
    // the counter is only touched inside this closure and never re-entered, so a runtime cell is a local guarantee
    let last_decile = std::cell::Cell::new(u64::MAX);
    // the string is only borrowed inside this closure and never re-entered, so a runtime cell is a local guarantee
    let last_stage = std::cell::RefCell::new(String::new());
    return move |progress: UpdateApplyProgress| {
        if json
        {
            return;
        }
        if let Some(total) = progress.total
        {
            let percent = progress
                .received
                .saturating_mul(PROGRESS_PERCENT)
                .checked_div(total)
                .unwrap_or(PROGRESS_PERCENT);
            if percent / PROGRESS_DECILE != last_decile.get() / PROGRESS_DECILE
            {
                last_decile.set(percent);
                last_stage.borrow_mut().clone_from(&progress.stage);
                println!("progress: {} ({}%)", progress.stage, percent);
            }
        }
        else if *last_stage.borrow() != progress.stage
        {
            last_stage.borrow_mut().clone_from(&progress.stage);
            last_decile.set(u64::MAX);
            println!("progress: {}", progress.stage);
        }
    };
}

fn print_update_plan_text(plan: &UpdatePlan)
{
    println!("plan: {} (profile {})", plan.plan_id, plan.profile);
    if plan.items.is_empty()
    {
        println!("  no confirmed updates are available");
    }
    for item in &plan.items
    {
        println!(
            "  {}  {} -> {}{}  ({})",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            if item.is_dependency
            {
                "  [dependency]"
            }
            else
            {
                ""
            },
            item.source_kind
        );
        if let Some(page) = &item.page_url
        {
            println!("    page: {page}");
        }
        if let Some(size) = item.download.size
        {
            println!("    size: {}", human_bytes(size));
        }
        if let Some(compatibility) = &item.compatibility
        {
            println!("    compatibility: {compatibility}");
        }
    }
    for skipped in &plan.skipped
    {
        println!("  skipped: {skipped}");
    }
    for note in &plan.notes
    {
        println!("  note: {note}");
    }
}
