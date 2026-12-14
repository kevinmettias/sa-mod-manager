//! The single-player profile warning about managed and manual launches.

use super::{PreflightOutcome, Path, ProfileJson, OnlinePolicy, discover_install_at};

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
    let Some(install) = discover_install_at(game_root) else
    {
        return;
    };
    let adapter = install.adapter;
    if !adapter.has_online_services()
    {
        return;
    }
    let arguments = adapter.verified_offline_launch_arguments();
    if arguments.is_empty()
    {
        outcome.warnings.push(format!(
            "profile `{}` is marked single-player, but {} has online services and no verified offline launch; managed launches are refused. Do not launch this profile manually while online.",
            profile.name,
            adapter.display_name()
        ));
        return;
    }
    outcome.warnings.push(format!(
        "profile `{}` is marked single-player; managed launches add `{}`. A manual launch must add the same argument yourself (for example in Steam launch options).",
        profile.name,
        arguments.join(" ")
    ));
}
