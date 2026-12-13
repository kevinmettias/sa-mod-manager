/// Read-only Steam state for registered installs: app ids, library roots,
/// manifest names and workshop item counts. Steam owns this data; the manager
/// only reports it.
/// Read-only Special K state: the install folder, blacklist/whitelist counts
/// and which registered games are matched or have a local profile.
fn handle_special_k_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut root_override: Option<PathBuf> = None;
    let mut game_root: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--root" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--root needs a path"))?;
                root_override = Some(PathBuf::from(value));
            }
            "--game" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--game needs a path"))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    let subcommand = positional
        .first()
        .cloned()
        .unwrap_or_else(|| "status".to_string());
    if subcommand == "local"
    {
        return handle_special_k_local_command(
            &positional,
            game_root,
            root_override,
            OutputMode::from_json(json),
        );
    }
    if subcommand != "status" && subcommand != "logs"
    {
        return Err(usage_error("sk supports `status`, `logs` or `local`"));
    }
    let roots: Vec<(String, PathBuf)> = match game_root
    {
        Some(root) if root.is_dir() => vec![(String::from("game"), root)],
        Some(root) =>
        {
            return Err(usage_error(&format!(
                "game folder not found: {}",
                root.display()
            )));
        }
        None =>
        {
            load_instances()
                .into_iter()
                .filter(|instance| Path::new(&instance.root).is_dir())
                .map(|instance| (instance.id, PathBuf::from(&instance.root)))
                .collect()
        }
    };
    let steam = collect_steam_status(&roots);
    let instances = steam_instance_names(&steam);
    let special_k_root = match root_override
    {
        Some(root) => root,
        None =>
        {
            default_special_k_roots()
                .into_iter()
                .find(|path| path.is_dir())
                .ok_or_else(|| usage_error("Special K not found; pass --root <folder>"))?
        }
    };
    if subcommand == "logs"
    {
        return special_k_logs_report(OutputMode::from_json(json), &special_k_root, &instances);
    }
    let status = collect_special_k_status(&special_k_root, &instances)?;
    if json
    {
        let text = serde_json::to_string_pretty(&status)
            .map_err(|err| AppError::Tool(format!("serialize Special K status: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_special_k_status(&status));
    return Ok(());
}

/// `sk local install|remove|status [profile]`: the manager-owned local Special K
/// wrapper (a `d3d9.dll` proxy plus a tuned `SpecialK.ini`) in an environment.
/// The positional that names the profile for the local Special K command.
const PROFILE_ARGUMENT_INDEX: usize = 2;

fn handle_special_k_local_command(
    positional: &[String],
    game_root: Option<PathBuf>,
    special_k_root: Option<PathBuf>,
    output: OutputMode,
) -> Result<(), AppError>
{
    let action = positional.get(1).map(String::as_str).unwrap_or("status");
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = positional
        .get(PROFILE_ARGUMENT_INDEX)
        .cloned()
        .unwrap_or_else(|| read_active_profile(&game_root));
    let status = match action
    {
        "install" => crate::workspace::install_special_k_local(
            &game_root,
            &profile,
            special_k_root.as_deref(),
        ),
        "remove" => crate::workspace::remove_special_k_local(&game_root, &profile),
        "status" => crate::workspace::special_k_local_status(
            &game_root,
            &profile,
            special_k_root.as_deref(),
        ),
        other =>
        {
            return Err(usage_error(&format!(
                "sk local supports install, remove or status; not `{other}`"
            )));
        }
    }?;
    if output.is_json()
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("Special K local wrapper for profile `{}`", status.profile);
    println!("enabled: {}", status.enabled);
    println!("installed: {}", status.installed);
    if let Some(root) = &status.environment_root
    {
        println!("environment: {root}");
    }
    if let Some(source) = &status.source
    {
        println!("Special K payload: {source}");
    }
    if let Some(proxy) = &status.proxy
    {
        println!("proxy: {proxy}");
    }
    if let Some(config) = &status.config
    {
        println!("config: {config}");
    }
    return Ok(());
}

fn handle_steam_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if arguments.first().map(String::as_str) == Some("intercept")
    {
        return handle_steam_intercept_command(arguments.into_iter().skip(1).collect());
    }
    let mut json = false;
    let mut library: Option<PathBuf> = None;
    let mut subcommand: Option<String> = None;
    let mut selector: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--library" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--library needs a path"))?;
                library = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if subcommand.is_none()
                {
                    subcommand = Some(other.to_string());
                }
                else if selector.is_none()
                {
                    selector = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("steam takes at most one selector"));
                }
            }
        }
    }
    let subcommand = subcommand.unwrap_or_else(|| "status".to_string());
    return match subcommand.as_str()
    {
        "status" =>
        {
            if selector.is_some()
            {
                return Err(usage_error("steam status takes no selector"));
            }
            steam_status_report(json)
        }
        "libraries" =>
        {
            if selector.is_some()
            {
                return Err(usage_error("steam libraries takes no selector"));
            }
            steam_libraries_report(json)
        }
        "workshop" =>
        {
            let Some(selector) = selector else
            {
                return Err(usage_error(
                    "steam workshop needs an app id or registered instance id",
                ));
            };
            steam_workshop_report(OutputMode::from_json(json), &selector, library.as_deref())
        }
        _ => Err(usage_error("steam supports `status`, `libraries` and `workshop`")),
    };
}

fn steam_libraries_report(json: bool) -> Result<(), AppError>
{
    let roots: Vec<PathBuf> = load_instances()
        .into_iter()
        .map(|instance| PathBuf::from(instance.root))
        .collect();
    let inventory = collect_steam_library_inventory(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&inventory)
            .map_err(|err| AppError::Tool(format!("serialize steam libraries: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_steam_libraries(&inventory));
    return Ok(());
}

/// Print or serialize Steam's installed workshop items for one app, resolved
/// either from a registered instance id or from a numeric app id plus
/// `--library`.
fn steam_workshop_report(
    json: OutputMode,
    selector: &str,
    library_override: Option<&Path>,
) -> Result<(), AppError>
{
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
    let statuses = collect_steam_status(&roots);
    let mut library = library_override.map(Path::to_path_buf);
    let mut app_id: Option<String> = None;
    if let Some(status) = statuses
        .iter()
        .find(|status| status.instance_id.eq_ignore_ascii_case(selector))
    {
        app_id = status.app_id.clone();
        if library.is_none()
        {
            library = status.library.clone().map(PathBuf::from);
        }
    }
    if app_id.is_none()
    {
        let app_id_from_selector = is_app_id_shaped(selector).then(|| selector.to_string());
        app_id = app_id_from_selector;
    }
    let Some(app_id) = app_id
    else
    {
        return Err(usage_error(
            "selector is neither a registered instance id nor a numeric app id",
        ));
    };
    // The install's own Steam library wins over an arbitrary registered one:
    // a game installed in G:/SteamLibrary may have its workshop manifest there
    // even when no registered instance points at that drive.
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path) = library
    {
        candidates.push(path);
    }
    if let Some(path) = steam_library_root_for_game(&default_game_root_path())
    {
        candidates.push(path);
    }
    for status in statuses
        .iter()
        .filter(|status| status.app_id.as_deref() == Some(app_id.as_str()))
    {
        if let Some(path) = &status.library
        {
            candidates.push(PathBuf::from(path));
        }
    }
    for status in &statuses
    {
        if let Some(path) = &status.library
        {
            candidates.push(PathBuf::from(path));
        }
    }
    let mut seen = BTreeSet::new();
    candidates.retain(|path| seen.insert(path.clone()));
    let manifest_for = |library: &Path| {
        library
            .join("steamapps")
            .join("workshop")
            .join(format!("appworkshop_{app_id}.acf"))
            .is_file()
    };
    let library = candidates
        .iter()
        .find(|library| manifest_for(library))
        .cloned()
        .or_else(|| candidates.into_iter().next())
        .ok_or_else(|| usage_error("no Steam library known; pass --library <path>"))?;
    let inventory = collect_workshop_inventory(&library, &app_id)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&inventory)
            .map_err(|err| AppError::Tool(format!("serialize workshop inventory: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_workshop_inventory(&inventory));
    return Ok(());
}
