//! `saves policy` and `saves discover`: the resolved save policy and the save roots it finds.

use super::{ResolvedSavePolicy, AppError, discover_save_root_for_adapter, scan_saves_for_adapter};

/// Print the resolved save policy for the active profile.
pub(in crate::cli) fn print_saves_policy(profile: &str, policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    println!("profile: {profile}");
    println!("mode: {}", policy.mode.label());
    println!(
        "save root: {}",
        policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(not found)".to_string())
    );
    println!("backup dir: {}", policy.backup_dir.display());
    println!("retention: {}", policy.retention);
    return Ok(());
}

pub(in crate::cli) fn print_saves_discovery(policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    let root = discover_save_root_for_adapter(policy.adapter, policy.save_root.as_deref())?;
    println!("save root: {}", root.display());
    let saves = scan_saves_for_adapter(&root, policy.adapter)?;
    if saves.is_empty()
    {
        println!("(no GTASAsf*.b saves)");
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
