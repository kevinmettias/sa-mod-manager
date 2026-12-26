//! `saves policy` and `saves discover`: the resolved save policy and the save roots it finds.

use super::{ResolvedSavePolicy, AppError};
use crate::prelude::{SaveRootLookup, scan_saves_for_rules};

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

pub(in crate::cli) fn print_saves_discovery(policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    let root = policy.required_save_root()?;
    println!("save root: {}", root.display());
    let rules = policy.save_rules();
    let saves = scan_saves_for_rules(root, rules.as_ref())?;
    if saves.is_empty()
    {
        println!("(no matching saves)");
        return Ok(());
    }
    for save in saves
    {
        println!(
            "  {} slot={} {} bytes mtime={}",
            save.name,
            save.slot
                .map(|slot| slot.to_string())
                .unwrap_or_else(|| "?".to_string()),
            save.size,
            save.mtime_unix
        );
    }
    return Ok(());
}
