fn handle_steam_intercept_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "status".to_string();
    let mut game_roots: Vec<PathBuf> = Vec::new();
    let mut account: Option<String> = None;
    let mut steam_root: Option<PathBuf> = None;
    let mut localconfig: Option<PathBuf> = None;
    let mut shim: Option<PathBuf> = None;
    let mut yes = false;
    let mut dry_run = false;
    let mut replace = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    let mut first = true;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => {}
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--replace" => replace = true,
            "--json" => json = true,
            "--game" =>
            {
                game_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--game needs a path"))?,
                ));
            }
            "--account" =>
            {
                account = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--account needs an id"))?,
                );
            }
            "--steam-root" =>
            {
                steam_root = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--steam-root needs a path"))?,
                ));
            }
            "--localconfig" =>
            {
                localconfig = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--localconfig needs a path"))?,
                ));
            }
            "--shim" =>
            {
                shim = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--shim needs a path"))?,
                ));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if first
                {
                    action = other.to_string();
                    first = false;
                }
                else
                {
                    return Err(usage_error(&format!(
                        "unexpected argument `{other}`; game roots use --game"
                    )));
                }
            }
        }
    }
    let manager = std::env::current_exe()?;
    let shim = shim.unwrap_or_else(|| {
        manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"))
    });
    let request = SteamInterceptRequest {
        game_roots: &game_roots,
        shim: &shim,
        manager: &manager,
        account: account.as_deref(),
        steam_root: steam_root.as_deref(),
        localconfig: localconfig.as_deref(),
        replace,
        dry_run,
    };
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if action != "status" && !yes && !dry_run
    {
        return Err(usage_error(
            "steam intercept changes Steam launch options; re-run with --yes (or --dry-run)",
        ));
    }
    if action == "restore-backup"
    {
        let backup = restore_steam_intercept_backup(&request)?;
        if json
        {
            print_json_report(&serde_json::json!({"restored": backup, "dry_run": dry_run}))?;
        }
        else if dry_run
        {
            println!("would restore Steam config from {} (dry run; nothing written)", backup.display());
        }
        else
        {
            println!("restored Steam config from {}", backup.display());
        }
        return Ok(());
    }
    let report = match action.as_str()
    {
        "install" => install_steam_intercept(&request)?,
        "remove" => remove_steam_intercept(&request)?,
        "status" => status_steam_intercept(&request)?,
        _ =>
        {
            return Err(usage_error(
                "steam intercept supports `install`, `status`, `remove` and `restore-backup`",
            ));
        }
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize Steam intercept report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "steam intercept {}: {} app(s), {} change(s)",
        action,
        report.targets.len(),
        report.changed
    );
    println!("localconfig: {}", report.localconfig);
    println!("account    : {}", report.account);
    if let Some(backup) = &report.backup
    {
        println!("backup     : {backup}");
    }
    if report.steam_running
    {
        println!("warning: Steam is running; close it before changing launch options");
    }
    for target in &report.targets
    {
        println!("{}  {}", target.app_id, target.display_name);
        println!("  root   : {}", target.game_root);
        println!("  current: {}", display_option(&target.current));
        if action == "install"
        {
            println!("  next   : {}", display_option(&target.proposed));
        }
    }
    return Ok(());
}

fn display_option(value: &str) -> String
{
    if value.trim().is_empty()
    {
        return "(none)".to_string();
    }
    return value.to_string();
}
