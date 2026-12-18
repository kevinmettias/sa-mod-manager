//! The single-player profile warning about managed and manual launches.

use super::{PreflightOutcome, Path, ProfileJson, OnlinePolicy};

/// A single-player profile's isolation only holds for a managed launch: the
/// manager can add the adapter's verified offline arguments there, but a
/// manual launch is outside its control. Surface both cases before a run.
pub(super) fn push_online_policy_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile: &ProfileJson,
)
{
    let Some(name) = profile
        .extra
        .get("online_policy")
        .and_then(serde_json::Value::as_str)
    else
    {
        return;
    };
    let Some(policy) = OnlinePolicy::from_name(name) else
    {
        return;
    };
    if policy != OnlinePolicy::SinglePlayer
    {
        return;
    }
    let context = crate::game::GameContext::resolve(game_root);
    if !context.has_resolved_game()
    {
        return;
    }
    let adapter = context.adapter();
    if !context.has_online_services(adapter)
    {
        return;
    }
    let arguments = context.verified_offline_launch_arguments(adapter);
    if arguments.is_empty()
    {
        outcome.warnings.push(format!(
            "profile `{}` is marked single-player, but {} has online services and no verified offline launch; managed launches are refused. Do not launch this profile manually while online.",
            profile.name,
            context.game_display_name(adapter)
        ));
        return;
    }
    outcome.warnings.push(format!(
        "profile `{}` is marked single-player; managed launches add `{}`. A manual launch must add the same argument yourself (for example in Steam launch options).",
        profile.name,
        arguments.join(" ")
    ));
}
