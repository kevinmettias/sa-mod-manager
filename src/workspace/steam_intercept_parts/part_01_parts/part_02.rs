fn run_steam_intercept(
    request: &SteamInterceptRequest<'_>,
    action: InterceptAction,
) -> Result<SteamInterceptReport, AppError>
{
    let install = action.is_install();
    let paths = resolve_steam_paths(request)?;
    let running = is_steam_process_running();
    let steam = if running
    {
        SteamRunState::Running
    }
    else
    {
        SteamRunState::Stopped
    };
    if let Some(refusal) = steam_config_write_refusal(action, steam, request)
    {
        return Err(refusal);
    }
    let apps = discover_steam_intercept_apps(request.game_roots);
    if apps.is_empty()
    {
        return Err(AppError::Usage(
            "no supported Steam installs found; pass --game <root> or register an install"
                .to_string(),
        ));
    }
    if install && !request.shim.is_file()
    {
        return Err(AppError::Usage(format!(
            "Steam launch shim not found: {}; build it with `cargo build --release --bin \
             sa-mod-manager-shim`",
            request.shim.display()
        )));
    }
    let text = read_localconfig(&paths.localconfig)?;
    let record_path = paths.record_path.clone();
    let mut record = read_account_record(&paths)?;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut targets: Vec<SteamInterceptTarget> = Vec::new();
    for app in apps
    {
        let current = current_launch_option(&text, &app.app_id).unwrap_or_default();
        // Removal takes back only what the manager set: the wrapper it
        // recorded installing, or, with no record, a wrapper naming its own
        // shim. Other options are the owner's (set before the manager, or in
        // place of its wrapper since) and are left exactly as they are.
        let manager_owned = match record.apps.get(&app.app_id)
                            {
            Some(entry) => current == entry.installed,
            None => current.contains("%command%") && current.contains(&forward_path(request.shim)),
                            };
        let proposed = if install
                       {
            compose_steam_launch_option(
                request.shim,
                request.manager,
                Path::new(&app.game_root),
                &app.display_name,
            )
                       }
        else if manager_owned
                       {
            record
                .apps
                .get(&app.app_id)
                .map(|entry| entry.previous.clone())
                .unwrap_or_default()
                       }
        else
                       {
            current.clone()
                       };
        targets.push(SteamInterceptTarget {
            app_id: app.app_id.clone(),
            game_root: app.game_root.clone(),
            display_name: app.display_name.clone(),
            current: current.clone(),
            proposed: proposed.clone(),
        });
        if current == proposed
        {
            continue;
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if install && current.contains("%command%") && !request.replace
        {
            return Err(AppError::Usage(format!(
                "app {} already has a %command% wrapper ({}); remove it or pass --replace",
                app.app_id, current
            )));
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if install && !current.is_empty() && !request.replace
        {
            return Err(AppError::Usage(format!(
                "app {} already has launch options ({}); pass --replace to overwrite them",
                app.app_id, current
            )));
        }
        if !install && current.is_empty()
        {
            continue;
        }
        let previous_had_value = record
            .apps
            .get(&app.app_id)
            .map(|entry| entry.had_value)
            .unwrap_or(true);
        let remove_requested = !install && proposed.is_empty() && !previous_had_value;
        if remove_requested
        {
            let removal = launch_option_removal_edit(&text, &app.app_id)?;
            edits.extend(removal);
            record.apps.remove(&app.app_id);
            continue;
        }
        let edit = launch_option_edit(&text, &app.app_id, &proposed)?;
        edits.push(edit);
        if install
        {
            let had_value = locate_launch_option(&text, &app.app_id)?
                .value
                .is_some();
            if let Some(entry) = record.apps.get_mut(&app.app_id)
            {
                record_installed_wrapper(
                    entry,
                    InstalledWrapper {
                        manager_owned,
                        current,
                        had_value,
                        proposed,
                    },
                );
            }
            else
            {
                record.apps.insert(
                    app.app_id,
                    SteamInterceptRecordApp {
                        previous: current,
                        installed: proposed,
                        had_value,
                    },
                );
            }
        }
        else
        {
            record.apps.remove(&app.app_id);
        }
    }
    let report = SteamInterceptReport {
        localconfig: paths.localconfig.display().to_string(),
        account: paths.account,
        steam_root: paths.steam_root.display().to_string(),
        shim: request.shim.display().to_string(),
        manager: request.manager.display().to_string(),
        steam_running: running,
        dry_run: request.dry_run,
        backup: None,
        changed: edits.len(),
        targets,
    };
    if request.dry_run || edits.is_empty()
    {
        return Ok(report);
    }
    let updated = apply_edits(&text, edits);
    let verify_text = updated.as_str();
    for target in &report.targets
    {
        if target.current != target.proposed
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && current_launch_option(verify_text, &target.app_id).unwrap_or_default()
                != target.proposed
        {
            return Err(AppError::Tool(format!(
                "launch-option verification failed for app {}",
                target.app_id
            )));
        }
    }
    let backup = backup_localconfig(&paths.localconfig, &paths.backup_dir)?;
    write_text_atomic(&paths.localconfig, &updated)?;
    record.version = 1;
    record.localconfig = paths.localconfig.display().to_string();
    write_steam_intercept_record(&record_path, &record)?;
    let mut report = report;
    report.backup = Some(backup.display().to_string());
    return Ok(report);
}

struct SteamPaths
{
    steam_root: PathBuf,
    account: String,
    localconfig: PathBuf,
    record_path: PathBuf,
    backup_dir: PathBuf,
    /// The record and backups from before they were kept per account, when
    /// that shared record names this account's localconfig. Read, never
    /// written.
    legacy: Option<LegacySteamState>,
}

struct LegacySteamState
{
    record_path: PathBuf,
    backup_dir: PathBuf,
}
