//! `steam`: app, library and workshop state, the launch intercept, and what Steam knows of one game.

mod play;

use crate::prelude::{AppError, BTreeSet, collect_steam_library_inventory, collect_steam_status, collect_workshop_inventory, install_steam_intercept, load_instances, no_instances_error, Path, PathBuf, remove_steam_intercept, render_steam_libraries, render_steam_status, render_workshop_inventory, restore_steam_intercept_backup, status_steam_intercept, steam_library_root_for_game, SteamInterceptRequest};
use super::{usage_error, OutputMode, default_game_root_path, print_json_report};

/// Print or serialize Steam app/manifest state for registered installs.
pub(super) fn steam_status_report(json: bool) -> Result<(), AppError>
{
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
    if roots.is_empty()
    {
        return Err(no_instances_error());
    }
    let statuses = collect_steam_status(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&statuses)
            .map_err(|err| AppError::Tool(format!("serialize steam status: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_steam_status(&statuses));
    return Ok(());
}

/// Whether a selector is a bare numeric Steam app id.
pub(super) fn is_app_id_shaped(selector: &str) -> bool
{
    return selector
        .chars()
        .all(|character| character.is_ascii_digit());
}

pub(super) fn handle_steam_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if arguments.first().map(String::as_str) == Some("intercept")
    {
        return handle_steam_intercept_command(arguments.into_iter().skip(1).collect());
    }
    if let Some(subcommand) = arguments.first().filter(|first| return play::SUBCOMMANDS.contains(&first.as_str())).cloned()
    {
        return play::handle(&subcommand, arguments.into_iter().skip(1).collect());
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
        _ => Err(usage_error("steam supports `status`, `libraries`, `workshop`, `intercept`, `game`, `achievements`, `history` and `open`")),
    };
}

pub(super) fn steam_libraries_report(json: bool) -> Result<(), AppError>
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
pub(super) fn steam_workshop_report(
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

pub(super) fn handle_steam_intercept_command(arguments: Vec<String>) -> Result<(), AppError>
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
        keep_own: false,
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

pub(super) fn display_option(value: &str) -> String
{
    if value.trim().is_empty()
    {
        return "(none)".to_string();
    }
    return value.to_string();
}
