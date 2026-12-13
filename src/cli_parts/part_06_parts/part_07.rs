
fn handle_dev_unlink_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut id: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--profile" =>
            {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error("--profile needs a name"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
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
                    return Err(usage_error("dev-unlink takes one package id"));
                }
                id = Some(safe_name(other));
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("dev-unlink needs a package id"))?;
    // Unlinking takes the run lock itself.
    let report = unlink_dev_package(&game_root, &id, profile.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "unlinked {}{}",
        report.id,
        if report.profiles.is_empty()
        {
            String::new()
        }
        else
        {
            format!(" from profile(s): {}", report.profiles.join(", "))
        }
    );
    if report.package_removed
    {
        println!("the local package record and mod config were moved to trash");
    }
    return Ok(());
}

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
    // Linking takes the run lock itself.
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

/// List the in-place packages (dev links and adopted live folders) with their
/// current file counts and profile state, so the edit → deploy loop can see
/// what is stale or missing.
fn handle_dev_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut refresh = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--refresh" => refresh = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("dev-status takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let mut packages = collect_local_packages(&game_root, &profile)?;
    let mut refreshed = 0usize;
    if refresh
    {
        for package in &packages
        {
            refresh_local_package(&game_root, &package.id)?;
            refreshed += 1;
        }
        packages = collect_local_packages(&game_root, &profile)?;
    }
    if json
    {
        let text = serde_json::to_string_pretty(&packages)
            .map_err(|err| AppError::Tool(format!("serialize local packages: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {profile}");
    if refreshed > 0
    {
        println!("refreshed {refreshed} package baseline(s)");
    }
    if packages.is_empty()
    {
        println!("no local (in-place) packages");
        return Ok(());
    }
    println!("{} local package(s):", packages.len());
    for package in &packages
    {
        let target = package.target.as_deref().unwrap_or("(live folder)");
        let missing = if package.source_exists
        {
            String::new()
        }
        else
        {
            " [source missing]".to_string()
        };
        let state = if package.in_profile
        {
            if package.enabled
            {
                "enabled"
            }
            else
            {
                "disabled"
            }
        }
        else
        {
            "not in profile"
        };
        println!(
            "  {} [{}]{} {} -> {} ({} file(s){})",
            package.id,
            package.kind,
            missing,
            package.source,
            target,
            package.current_files,
            describe_changed_files(package.recorded_files, package.current_files)
        );
        println!("    profile: {state}");
        if let Some(drift) = &package.drift
        {
            let total = drift.changed.len() + drift.added.len() + drift.removed.len();
            if total == 0
            {
                println!("    files: unchanged since link");
            }
            else
            {
                println!(
                    "    files since link: {} changed, {} added, {} removed",
                    drift.changed.len(),
                    drift.added.len(),
                    drift.removed.len()
                );
                print_drift_paths("changed", &drift.changed);
                print_drift_paths("added", &drift.added);
                print_drift_paths("removed", &drift.removed);
            }
        }
    }
    return Ok(());
}

/// The `changed: N -> M` suffix for a linked package, or nothing when the
/// file counts agree.
fn describe_changed_files(recorded_files: usize, current_files: usize) -> String
{
    if current_files == recorded_files
    {
        return String::new();
    }
    return format!(", changed: {recorded_files} -> {current_files} file(s)");
}

/// Print at most a readable number of drifted paths per category.
fn print_drift_paths(label: &str, paths: &[String])
{
    for path in paths.iter().take(PATH_LIST_LIMIT)
    {
        println!("      {label}: {path}");
    }
    if paths.len() > PATH_LIST_LIMIT
    {
        println!("      {label}: … and {} more", paths.len() - PATH_LIST_LIMIT);
    }
}

/// Read the game domain and numeric mod id that follow `--nexus`.
fn parse_nexus_flag(
    iter: &mut std::vec::IntoIter<String>,
) -> Result<(String, u64), AppError>
{
    let Some(domain) = iter.next() else {
        return Err(usage_error("--nexus requires a game domain"));
    };
    let Some(id) = iter.next() else {
        return Err(usage_error("--nexus requires a mod id"));
    };
    let id = id
        .parse::<u64>()
        .map_err(|err| usage_error(&format!("--nexus mod id must be an integer: {err}")))?;
    return Ok((domain, id));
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
    import_package_with_options(
        output,
        &import_options,
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )?;
    let config = state_directory(game_root)
        .join("mods")
        .join(package_id(output))
        .join("mod.json");
    add_mod_to_profile_json(game_root, profile, &config)?;
    println!("imported composed package: {}", package_id(output));
    return Ok(());
}

/// Note that retention pruned snapshot directories still listed in the
/// append-only provenance log.
fn print_pruned_snapshot_note(pruned: usize)
{
    if pruned > 0
    {
        println!(
            "({pruned} snapshot(s) were pruned by retention; their provenance is kept but they cannot be restored)"
        );
    }
}

/// ModLoader asset conflicts printed by the `conflicts` command. Two sandbox
/// folders providing one asset never share a path, so the file conflicts
/// cannot show them; ModLoader keeps the highest-priority copy, or merges a
/// data file entry by entry.
pub(crate) fn print_modloader_asset_conflicts(conflicts: &[crate::planning::ModLoaderConflict])
{
    if conflicts.is_empty()
    {
        return;
    }
    println!(
        "{} ModLoader asset conflict(s) (the highest priority wins when the game starts):",
        conflicts.len()
    );
    for conflict in conflicts
    {
        let folders: Vec<String> = conflict
            .contenders
            .iter()
            .map(|contender| format!("{} ({})", contender.folder, contender.priority))
            .collect();
        let winner = conflict.contenders.first().map(|contender| contender.folder.as_str()).unwrap_or("");
        let note = if conflict.mergeable
        {
            " [mergeable: ModLoader merges entries]"
        }
        else if conflict.ambiguous
        {
            " [tied priority: the winner is unspecified]"
        }
        else
        {
            ""
        };
        println!("  {} -> winner {winner} (by priority: {}){note}", conflict.asset, folders.join(", "));
    }
}

/// Shared non-file conflicts printed by the `conflicts` command: a file both
/// copied and written by an external step, and runtime/bootstrap files more
/// than one mod provides. Neither is decided by load order.
pub(crate) fn print_shared_non_file_conflicts(
    cross_kind: &[CrossKindCollision],
    bootstrap: &[BootstrapCollision],
)
{
    if !cross_kind.is_empty()
    {
        println!(
            "{} file(s) are both copied by a mod and written by another mod's external-tool step (the step overwrites the copy; apply one):",
            cross_kind.len()
        );
        for collision in cross_kind.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
        if cross_kind.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                cross_kind.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
    if !bootstrap.is_empty()
    {
        println!(
            "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy these; install one provider's layer by hand):",
            bootstrap.len()
        );
        for collision in bootstrap.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
        if bootstrap.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                bootstrap.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
}

/// ` [apply: X]` for a recorded provider decision, empty otherwise.
fn apply_suffix(chosen: Option<&str>) -> String
{
    return chosen
        .map(|chosen| format!(" [apply: {chosen}]"))
        .unwrap_or_default();
}
