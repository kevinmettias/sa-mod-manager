//! The online gate item: the game's online posture against the profile's declared online policy.

use crate::prelude::{
    AppError, Path,
};
use crate::workspace::load_profile_for_edit;
use super::{GateStatus, GateItem};

pub(super) struct OnlinePolicyStatus
{
    pub(super) status: GateStatus,
    pub(super) detail: String,
}

pub(super) fn collect_online_item(
    game_root: &Path,
    profile_name: &str,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    if !context.has_resolved_game()
    {
        items.push(GateItem {
            id: "online".to_string(),
            title: "Online and single-player policy declared".to_string(),
            status: GateStatus::Unknown,
            detail: "no supported game was detected under the game root".to_string(),
            evidence: Vec::new(),
        });
        return Ok(());
    }
    let adapter = context.adapter();
    let policy = crate::prelude::profile_online_policy(game_root, profile_name)?;
    let readiness = crate::prelude::profile_online_readiness(game_root, profile_name, policy);
    let online = online_policy_item_for_game(
        &context.game_display_name(adapter),
        context.has_online_services(adapter),
        &context.verified_offline_launch_arguments(adapter),
        policy,
        readiness,
        profile_name,
    );
    let mut status = online.status;
    let mut detail = online.detail;
    let mut evidence = vec![
        format!("policy: {}", policy.policy_name()),
        format!("readiness: {}", readiness.label()),
    ];
    if policy == crate::prelude::OnlinePolicy::Online
    {
        let profile = load_profile_for_edit(game_root, profile_name)?;
        let enabled = profile.mods.iter().filter(|entry| entry.enabled).count();
        let acknowledged =
            crate::prelude::is_profile_online_risk_acknowledged(game_root, profile_name);
        evidence.push(format!(
            "{enabled} enabled mod(s); online mod risk acknowledged: {acknowledged}"
        ));
        if enabled > 0 && !acknowledged
        {
            status = GateStatus::Attention;
            detail = format!(
                "{detail}; {enabled} mod(s) are enabled for online play but the risk is not \
                 acknowledged, so managed launches refuse"
            );
        }
        if let Ok(environment) =
            crate::prelude::environment_status(game_root, profile_name)
            && environment.built
        {
            evidence.push(format!(
                "environment write isolation: {}",
                environment.write_isolated
            ));
        }
    }
    items.push(GateItem {
        id: "online".to_string(),
        title: "Online and single-player policy declared".to_string(),
        status,
        detail,
        evidence,
    });
    return Ok(());
}

/// The game's online posture and the profile's declared policy. The manager
/// never bypasses anti-cheat or multiplayer restrictions: it can only say
/// whether a managed launch is substantiated as offline, and refuse when it is
/// not. An undeclared policy on an online-capable game is not safe to assume.
#[cfg(test)]
pub(super) fn online_policy_item(
    adapter: crate::prelude::GameAdapterId,
    policy: crate::prelude::OnlinePolicy,
    readiness: crate::prelude::OnlineReadiness,
    profile_name: &str,
) -> OnlinePolicyStatus
{
    let arguments: Vec<String> = adapter
        .verified_offline_launch_arguments()
        .iter()
        .map(|argument| (*argument).to_string())
        .collect();
    return online_policy_item_for_game(
        adapter.display_name(),
        adapter.has_online_services(),
        &arguments,
        policy,
        readiness,
        profile_name,
    );
}

pub(super) fn online_policy_item_for_game(
    game_name: &str,
    has_online_services: bool,
    verified_arguments: &[String],
    policy: crate::prelude::OnlinePolicy,
    readiness: crate::prelude::OnlineReadiness,
    profile_name: &str,
) -> OnlinePolicyStatus
{
    if !has_online_services
    {
        return online_status(
            GateStatus::Ok,
            format!(
                "{game_name} has no online services; the profile is single-player by nature"
            ),
        );
    }
    let verified = verified_arguments;
    return match policy
    {
        crate::prelude::OnlinePolicy::Online
            if readiness == crate::prelude::OnlineReadiness::VerifiedClean =>
        {
            online_status(
                GateStatus::Ok,
                "profile is declared online and its environment is verified clean: no enabled \
                 mods, no bootstrap loaders, no active session and an unchanged vanilla baseline",
            )
        }
        crate::prelude::OnlinePolicy::Online
            if readiness == crate::prelude::OnlineReadiness::RiskAcknowledged =>
        {
            online_status(
                GateStatus::Ok,
                "profile is declared online; the environment is not verified clean, but the \
                 owner explicitly acknowledged the online-mod risk",
            )
        }
        crate::prelude::OnlinePolicy::Online =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "profile is declared online, but clean-environment readiness is `{}`; \
                     managed launches are refused until a clean baseline is recorded or the \
                     risk is acknowledged with `profile-online {profile_name} online --acknowledge`",
                    readiness.label()
                ),
            )
        }
        crate::prelude::OnlinePolicy::SinglePlayer if !verified.is_empty() =>
        {
            online_status(
                GateStatus::Ok,
                format!(
                    "profile is single-player; managed launches add {}",
                    verified.join(" ")
                ),
            )
        }
        crate::prelude::OnlinePolicy::SinglePlayer =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "profile is single-player, but {game_name} has no verified offline launch; managed launches are refused"
                ),
            )
        }
        crate::prelude::OnlinePolicy::Unspecified =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "online policy is not declared; {game_name} has online services, so the manager cannot tell whether a managed launch is safe. Declare it with `profile-online {profile_name} single-player|online`"
                ),
            )
        }
    };
}

pub(super) fn online_status(status: GateStatus, detail: impl Into<String>) -> OnlinePolicyStatus
{
    return OnlinePolicyStatus { status, detail: detail.into() };
}
