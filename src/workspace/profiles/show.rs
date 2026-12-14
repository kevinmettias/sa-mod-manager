//! Printing a profile's settings and its mod list for the show command.

use super::{Path, AppError, load_profile_for_edit, read_modloader_overrides, state_directory, ProfileModEntry};

pub(crate) fn show_profile_json(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    println!("profile: {}", profile.name);
    println!("mods   : {}", profile.mods.len());
    if let Some(variant) = &profile.variant
    {
        println!("variant: {variant}");
    }
    if let Some(launcher) = &profile.launch_executable
    {
        println!("launcher: {launcher}");
    }
    let online = crate::prelude::profile_online_policy(game_root, profile_name)?;
    println!("online : {}", online.policy_name());
    if let Some(ignored) = profile
        .extra
        .get("ignore_files")
        .and_then(serde_json::Value::as_array)
    {
        let patterns: Vec<&str> = ignored
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        if !patterns.is_empty()
        {
            println!("ignore files: {}", patterns.join(", "));
        }
    }
    if let Some(skipped) = profile
        .extra
        .get("skip_files")
        .and_then(serde_json::Value::as_array)
    {
        let patterns: Vec<&str> = skipped
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        if !patterns.is_empty()
        {
            println!("skip files: {}", patterns.join(", "));
        }
    }
    if let Some(winners) = profile
        .extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
    {
        for (pattern, winner) in winners
        {
            if let Some(winner) = winner.as_str()
            {
                println!("winner: {pattern} = {winner}");
            }
        }
    }
    let overrides = read_modloader_overrides(&state_directory(game_root), profile_name);
    for (folder, priority) in overrides
    {
        println!("priority: {folder} = {priority}");
    }
    println!();

    let mut mods = profile.mods;
    mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });

    if mods.is_empty()
    {
        println!("no mods in profile");
        return Ok(());
    }

    print_profile_mod_entries(mods);
    return Ok(());
}

pub(super) fn print_profile_mod_entries(mods: Vec<ProfileModEntry>)
{
    for entry in mods
    {
        println!(
            "{:>5}  {:8}  {:24}  {}",
            entry.load_order,
            if entry.enabled { "enabled" } else { "disabled" },
            entry.id,
            entry.config.display()
        );
    }
}
