//! `saves policy` and `saves discover`: the resolved save policy and the save roots it finds.

use super::{ResolvedSavePolicy, AppError};
use crate::prelude::{SaveRootLookup, human_bytes, scan_saves_for_rules};
use crate::reporting::local_datetime;
use crate::workspace::{SavePlace, SaveReading, active_environment_root, order_newest_first, profile_set_history};
use std::path::{Path, PathBuf};

/// Print the resolved save policy for the active profile.
pub(in crate::cli) fn print_saves_policy(profile: &str, policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    println!("profile: {profile}");
    println!("mode: {}", policy.mode.label());
    let save_root = match &policy.save_root
    {
        SaveRootLookup::Found(root) => root.display().to_string(),
        SaveRootLookup::Missing => "(not found)".to_string(),
        SaveRootLookup::Failed(reason) => format!("(could not be looked up: {reason})"),
    };
    println!("save root: {save_root}");
    println!("backup dir: {}", policy.backup_dir.display());
    println!("retention: {}", policy.retention);
    return Ok(());
}

/// Print the saves in the game's folder, and those the profile keeps for itself.
pub(in crate::cli) fn print_saves_discovery(game_root: &Path, profile: &str, policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    let root = policy.required_save_root()?;
    println!("save root: {}", root.display());
    let rules = policy.save_rules();
    let mut saves = scan_saves_for_rules(root, rules.as_ref())?;
    if saves.is_empty()
    {
        println!("(no matching saves)");
    }
    order_newest_first(game_root, &mut saves);
    let codec_root = active_environment_root(game_root);
    for save in saves
    {
        let slot = save.slot.map(|slot| return format!("slot {slot}"));
        let place = PathBuf::from(&save.path).into();
        print_save(&save.name, &place, &codec_root, [Some(local_datetime(save.mtime_unix)), Some(human_bytes(save.size)), slot]);
    }
    let Some(history) = profile_set_history(game_root, profile)? else
    {
        return Ok(());
    };
    println!("save set {}, which the next launch of {profile} puts in that folder:", history.set);
    let Some(active) = history.active() else
    {
        println!("(nothing was saved in it yet)");
        return Ok(());
    };
    for save in &active.saves
    {
        let when = if save.written_unix == 0 { active.captured_unix } else { save.written_unix };
        let place = SavePlace::InSet(save.save.clone());
        print_save(save.save.file_name(), &place, &codec_root, [Some(local_datetime(when)), Some(human_bytes(save.bytes)), None]);
    }
    return Ok(());
}

fn print_save(name: &str, place: &SavePlace, codec_root: &Path, facts: [Option<String>; 3])
{
    let parts: Vec<String> = facts.into_iter().chain([title_of(place, codec_root)]).flatten().collect();
    println!("  {name}  {}", parts.join("  "));
}

/// What the game calls a save, how far it is and how long it was played. A save that cannot be read is
/// listed without.
fn title_of(save: &SavePlace, codec_root: &Path) -> Option<String>
{
    let reading = SaveReading::of(save, codec_root).ok()?;
    let percent = reading.game_percent_text().map(|percent| return format!("{percent}%"));
    let played = reading.played_text().map(|played| return format!("{played} played"));
    let parts: Vec<String> = [reading.save_name().map(str::to_string), percent, played].into_iter().flatten().collect();
    return (!parts.is_empty()).then(|| return parts.join(", "));
}
