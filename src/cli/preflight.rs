//! `preflight`: review, compatibility and library blockers before materializing.

use crate::prelude::{AppError, ForceMode, HashDepth, PathBuf, preflight_profile_verified, read_active_profile, safe_name};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH};

pub(super) fn handle_preflight_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut force = false;
    let mut json = false;
    let mut verify_tree = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--json" => json = true,
            "--verify" => verify_tree = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("preflight takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let outcome = preflight_profile_verified(&game_root, &profile, ForceMode::from_force(force), if verify_tree { HashDepth::Full } else { HashDepth::Quick })?;
    if json
    {
        let document = serde_json::json!({
            "profile": profile,
            "blockers": outcome.blockers,
            "warnings": outcome.warnings,
            "overrides": outcome.overrides,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preflight: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("preflight: {profile}");
        if outcome.blockers.is_empty()
        {
            println!("blockers: none");
        }
        else
        {
            println!("blockers:");
            for blocker in &outcome.blockers
            {
                println!("  - {blocker}");
            }
        }
        if !outcome.warnings.is_empty()
        {
            println!("warnings:");
            for warning in &outcome.warnings
            {
                println!("  - {warning}");
            }
        }
        if !outcome.overrides.is_empty()
        {
            println!("overrides (--force):");
            for line in &outcome.overrides
            {
                println!("  - {line}");
            }
        }
    }
    if outcome.is_blocked()
    {
        return Err(AppError::Usage(outcome.blocker_message()));
    }
    return Ok(());
}
