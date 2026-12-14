//! `sk`: Special K status, logs and the manager-owned local install.

use crate::prelude::{AppError, collect_special_k_logs, collect_special_k_status, collect_steam_status, default_special_k_roots, load_instances, Path, PathBuf, read_active_profile, render_special_k_logs, render_special_k_status, steam_instance_names, SteamInstanceNames};
use super::{OutputMode, usage_error, default_game_root_path, print_json_report};

/// Print or serialize the per-game Special K log inventory.
pub(super) fn special_k_logs_report(
    json: OutputMode,
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<(), AppError>
{
    let games = collect_special_k_logs(special_k_root, instances)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&games)
            .map_err(|err| AppError::Tool(format!("serialize Special K logs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_special_k_logs(&games));
    return Ok(());
}

/// Read-only Steam state for registered installs: app ids, library roots,
/// manifest names and workshop item counts. Steam owns this data; the manager
/// only reports it.
/// Read-only Special K state: the install folder, blacklist/whitelist counts
/// and which registered games are matched or have a local profile.
pub(super) fn handle_special_k_command(arguments: Vec<String>) -> Result<(), AppError>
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
pub(super) const PROFILE_ARGUMENT_INDEX: usize = 2;

pub(super) fn handle_special_k_local_command(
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
