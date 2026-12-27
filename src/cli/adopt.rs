//! `adopt`: discover an installed game and draft a profile from it.

use crate::prelude::{acquire_run_lock, Activation, AppError, apply_adopt, collect_adopt_report, human_datetime, PathBuf, ProfileMerge, safe_name, unix_now};
use super::{PROFILE_FLAG, usage_error, PROFILE_FLAG_REQUIRES_NAME, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, default_game_root_path};

pub(super) const PERCENT: f32 = 100.0;

pub(super) fn handle_adopt_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut activate = false;
    let mut merge = false;
    let mut profile_name: Option<String> = None;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--activate" => activate = true,
            "--merge" => merge = true,
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile_name = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if apply
    {
        let name = profile_name.unwrap_or_else(|| {
            format!("adopted-{}", human_datetime(unix_now()).replace([':', ' '], "-"))
        });
        let _lock = acquire_run_lock(&game_root)?;
        let result = apply_adopt(
            &game_root,
            &name,
            if activate
            {
                Activation::Activate
            }
            else
            {
                Activation::LeaveInactive
            },
            if merge
            {
                ProfileMerge::Merge
            }
            else
            {
                ProfileMerge::RefuseExisting
            },
        )?;
        println!("adopted profile: {}", result.profile);
        println!(
            "matched: {}, local packages: {}, bootstrap skipped: {}, direct changes skipped: {}",
            result.matched,
            result.local,
            result.skipped_bootstrap,
            result.skipped_direct
        );
        if result.skipped_existing > 0
        {
            println!("already in profile: {}", result.skipped_existing);
        }
        if result.identity_roots > 0
        {
            println!(
                "identity roots for matched live folders: {}",
                result.identity_roots
            );
        }
        if activate
        {
            println!("active profile: {}", result.profile);
        }
        return Ok(());
    }
    let report = collect_adopt_report(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize adopt report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("adopt: {}", report.game_root);
    println!("profile: {}", report.profile);
    println!("candidate folders: {}", report.candidates.len());
    for candidate in &report.candidates
    {
        let matched = candidate
            .matched_mod
            .as_deref()
            .unwrap_or("unmatched");
        println!(
            "  {} -> {matched} ({:.0}%) {} files / {} bytes",
            candidate.folder,
            candidate.confidence * PERCENT,
            candidate.files,
            candidate.bytes
        );
        for evidence in &candidate.evidence
        {
            println!("    {evidence}");
        }
    }
    println!("bootstrap:");
    for item in &report.bootstrap
    {
        println!("  {item}");
    }
    println!("root plugins (unmanaged): {}", report.root_plugins.len());
    for item in &report.root_plugins
    {
        println!("  {item}");
    }
    println!("Script files: {}", report.script_files);
    println!("direct candidates: {}", report.direct_changes.len());
    for change in &report.direct_changes
    {
        println!("  {} ({} bytes, mtime={})", change.path, change.bytes, change.mtime_unix);
    }
    for warning in &report.warnings
    {
        println!("warning: {warning}");
    }
    return Ok(());
}
