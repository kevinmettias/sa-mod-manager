//! `games`, `game` and `game version`: discovered installs, the installed mod infrastructure and the game version.

use crate::prelude::{AppError, discover_external_installs, discover_installs, discovery_roots, env, evaluate_all_game_compat, GameCompatStatus, inspect_game, load_instances, PathBuf, refresh_game_version, register_external_installs, register_installs, unregister_instance};
use super::{optional_game_root_from_raw_arguments, usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, print_json_report};

pub(super) fn handle_game_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // Only the `version` subcommand is consumed here: any other first
    // argument is the game folder (`game <game-root>`) and must reach the
    // game-root parser, not be dropped while it is checked.
    if arguments.first().map(String::as_str) == Some("version")
    {
        return handle_game_version_command(arguments.into_iter().skip(1).collect());
    }
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return inspect_game(&game_root);
}

pub(super) fn handle_games_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut register = false;
    let mut forget: Option<String> = None;
    let mut roots = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--register" => register = true,
            "--forget" => {
                forget = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--forget requires an instance id"))?,
                );
            }
            "--roots" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--roots requires a path-separated list"));
                };
                roots.extend(env::split_paths(&value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if let Some(id) = forget
    {
        if unregister_instance(&id)?
        {
            println!("forgot registered instance {id}");
        }
        else
        {
            println!("no registered instance {id}");
        }
        return Ok(());
    }
    if roots.is_empty()
    {
        roots = discovery_roots(&default_game_root_path(), &load_instances());
    }
    let installs = discover_installs(&roots);
    let packages = crate::capabilities::platform_package_roots()
        .and_then(|package_roots| crate::capabilities::load_packages(&package_roots))
        .ok();
    let external_installs = packages
        .as_ref()
        .map(|packages| discover_external_installs(&roots, packages))
        .unwrap_or_default();
    let mut candidates = Vec::new();
    for root in &roots
    {
        candidates.push(root.clone());
        if let Ok(entries) = std::fs::read_dir(root)
        {
            for entry in entries.filter_map(|entry| entry.ok())
            {
                if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
                {
                    candidates.push(entry.path());
                }
            }
        }
    }
    let ambiguous: Vec<(PathBuf, Vec<crate::model::GameId>)> = packages
        .as_ref()
        .map(|packages| {
            candidates
                .iter()
                .filter_map(|root| {
                    match crate::game::resolve_game_at(root, packages)
                    {
                        crate::game::GameResolution::Ambiguous(games) =>
                        {
                            Some((root.clone(), games))
                        }
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if json
    {
        let mut entries: Vec<serde_json::Value> = installs
            .iter()
            .map(|install| serde_json::to_value(install))
            .collect::<Result<_, _>>()
            .map_err(|err| AppError::Tool(format!("serialize game installs: {err}")))?;
        for external in &external_installs
        {
            entries.push(serde_json::json!({
                "kind": "external-package",
                "game": external.game,
                "adapter": null,
                "display_name": external.display_name,
                "root": external.root.display().to_string(),
                "executable": external.executable,
                "variants": external.variants,
            }));
        }
        for (root, games) in &ambiguous
        {
            entries.push(serde_json::json!({
                "kind": "ambiguous",
                "root": root.display().to_string(),
                "games": games,
            }));
        }
        let text = serde_json::to_string_pretty(&entries)
            .map_err(|err| AppError::Tool(format!("serialize game installs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if installs.is_empty() && external_installs.is_empty() && ambiguous.is_empty()
    {
        println!("No supported game installs found. Pass --roots <steam common folder>.");
        return Ok(());
    }
    for (root, games) in &ambiguous
    {
        let names: Vec<&str> = games.iter().map(|game| game.as_str()).collect();
        println!(
            "warning: {} matches more than one game ({}); resolve or remove one",
            root.display(),
            names.join(", ")
        );
    }
    if register
    {
        let compiled_written = register_installs(&installs)?;
        let external_written = if external_installs.is_empty()
        {
            None
        }
        else
        {
            register_external_installs(&external_installs)?
        };
        let count = installs.len().saturating_add(external_installs.len());
        match external_written.or(compiled_written)
        {
            Some(path) => println!("registered {count} installs in {}", path.display()),
            None => println!("could not determine a registry location; set a config path"),
        }
    }
    for external in &external_installs
    {
        println!(
            "{} [external package game] {}",
            external.display_name,
            external.root.display()
        );
        if external.display_name != external.game.as_str()
        {
            println!("  game: {}", external.game);
        }
        println!("  executable: {}", external.executable);
        for variant in &external.variants
        {
            println!(
                "  {} ({}): {}",
                variant.display_name,
                variant.id,
                variant.executables.join(", ")
            );
            if !variant.episodes.is_empty()
            {
                println!("    episodes: {}", variant.episodes.join(", "));
            }
            println!(
                "    strategies: placement={} deployment={} load-order={} conflict={} launch={} saves={} bootstrap={}",
                variant.strategies.placement,
                variant.strategies.deployment,
                variant.strategies.load_order,
                variant.strategies.conflict,
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            );
        }
    }
    for install in installs
    {
        println!(
            "{} [{}] {}",
            install.display_name,
            install.adapter.as_str(),
            install.root
        );
        println!("  instance id: {}", install.id);
        for variant in &install.variants
        {
            println!(
                "  {} ({}): {}",
                variant.display_name,
                variant.id,
                variant.executables.join(", ")
            );
            if !variant.episodes.is_empty()
            {
                println!("    episodes: {}", variant.episodes.join(", "));
            }
            println!(
                "    strategies: placement={} deployment={} load-order={} conflict={} launch={} saves={} bootstrap={}",
                variant.strategies.placement,
                variant.strategies.deployment,
                variant.strategies.load_order,
                variant.strategies.conflict,
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            );
        }
    }
    return Ok(());
}

/// `update check` / `update status`: the offline update core plus (later)
/// network providers. Both print the same report.
pub(super) fn handle_game_version_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--refresh" => {}
            "--json" => json = true,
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
    let refresh = refresh_game_version(&game_root)?;
    let evaluated = if refresh.changed
    {
        evaluate_all_game_compat(&game_root, &refresh.info)
    }
    else
    {
        Vec::new()
    };
    let incompatible = evaluated
        .iter()
        .filter(|(_, evaluation)| {
            evaluation.status == GameCompatStatus::ExplicitIncompatible
        })
        .count();
    if json
    {
        let mut value = serde_json::to_value(&refresh)
            .map_err(|err| AppError::Tool(format!("serialize game version: {err}")))?;
        if refresh.changed && let Some(object) = value.as_object_mut()
        {
            object.insert(
                "compatibility_rechecked".to_owned(),
                serde_json::json!(evaluated.len()),
            );
            object.insert(
                "explicitly_incompatible".to_owned(),
                serde_json::json!(incompatible),
            );
        }
        print_json_report(&value)?;
        return Ok(());
    }
    println!("game version: {}", refresh.info.display);
    println!("adapter: {}", refresh.info.adapter);
    println!("variant: {}", refresh.info.variant);
    if let Some(numeric) = &refresh.info.numeric_version
    {
        println!("numeric version: {numeric}");
    }
    if let Some(build) = refresh.info.build_id
    {
        println!("steam build: {build}");
    }
    println!("generation: {}", refresh.info.generation);
    if refresh.changed
    {
        println!(
            "game updated from {}",
            refresh
                .previous_display
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string())
        );
        println!(
            "compatibility re-evaluated for {} mod(s){}",
            evaluated.len(),
            if incompatible > 0
            {
                format!("; {incompatible} explicitly incompatible")
            }
            else
            {
                String::new()
            }
        );
    }
    return Ok(());
}
