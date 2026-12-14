
fn handle_vfs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("vfs needs a subcommand; try `vfs status`"))?;
    let mut json = false;
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut verify = true;
    let mut allow_existing_writes = false;
    let mut shared = false;
    let mut force = false;
    let mut vfs_save_set: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--no-verify" => verify = false,
            "--allow-existing-writes" => allow_existing_writes = true,
            "--shared" => shared = true,
            "--force" => force = true,
            "--save-set" =>
            {
                vfs_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-set requires a name"))?,
                );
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
                if profile.is_some()
                {
                    return Err(usage_error("vfs takes at most one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    return match subcommand.as_str()
    {
        "status" => vfs_status(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "launch" => vfs_launch(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "probe" => vfs_probe(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "plan" => vfs_plan(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown vfs subcommand `{other}`; expected status, plan, probe or launch"
            )))
        }
    };
}

fn handle_update_check_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut only: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--mod" => only = Some(iter.next().ok_or_else(|| usage_error("--mod needs a mod id"))?),
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = check_updates_matching(&game_root, only.as_deref())?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize update report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("checked: {} mod(s)", report.items.len());
    for item in &report.items
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    for skipped in &report.skipped
    {
        println!("skipped: {skipped}");
    }
    for error in &report.errors
    {
        println!("error: {error}");
    }
    return Ok(());
}

/// `mod version <id> [--set VERSION] [--scheme ...]`: show or set the release
/// version the update checker compares against.
fn handle_mod_version_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut set: Option<String> = None;
    let mut scheme: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--set" => set = iter.next(),
            "--scheme" => scheme = iter.next(),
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
                if id.is_some()
                {
                    return Err(usage_error("mod version takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod version needs a mod id"))?;
    if set.is_some() || scheme.is_some()
    {
        let path = set_mod_release_version(&game_root, &id, set.as_deref(), scheme.as_deref())?;
        println!("mod json: {}", path.display());
        return Ok(());
    }
    let path = state_directory(&game_root)
        .join("mods")
        .join(safe_name(&id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    if json
    {
        let value = serde_json::json!({
            "id": config.id,
            "release_version": config.release_version,
            "version_scheme": config.version_scheme,
            "update_source": config.update_source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize mod version: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("mod: {}", config.id);
    println!(
        "release version: {}",
        config
            .release_version
            .unwrap_or_else(|| "(unknown)".to_string())
    );
    println!(
        "version scheme : {}",
        config
            .version_scheme
            .unwrap_or_else(|| "(inferred)".to_string())
    );
    if let Some(source) = config.update_source
    {
        println!(
            "update source  : {}{}",
            source.kind,
            if source.confirmed { " (confirmed)" } else { " (unconfirmed)" }
        );
        if let Some(page) = source.page_url
        {
            println!("page           : {page}");
        }
    }
    return Ok(());
}
