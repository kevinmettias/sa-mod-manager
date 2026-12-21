//! Findings from Steam's install state and Special K's injection blacklist:
//! package/tool status is read here and classified by the game-doctor crate.

use super::{Path, Finding, collect_steam_status, steam_instance_names, collect_special_k_status};

/// Findings that come from the tools around the game rather than its files:
/// Steam's own install state and Special K's blacklist. Both sources are
/// read-only and authoritative; the manager only reports them.
pub(super) fn collect_environment_integration_findings(
    game_root: &Path,
    special_k_root: Option<&Path>,
    findings: &mut Vec<Finding>,
)
{
    let steam = collect_steam_status(&[(String::from("doctor"), game_root.to_path_buf())]);
    if let Some(status) = steam.first()
    {
        let input = sa_mod_manager_game_doctors::SteamIntegrationInput {
            library: status.library.as_deref(),
            app_id: status.app_id.as_deref(),
            name: status.name.as_deref(),
            root: &status.root,
            state_flags: status.state_flags,
        };
        findings.extend(super::map_game_doctor_findings(
            sa_mod_manager_game_doctors::steam_integration_findings(&input),
        ));
    }
    let Some(root) = special_k_root else
    {
        return;
    };
    let instances = steam_instance_names(&steam);
    let Ok(special_k) = collect_special_k_status(root, &instances) else
    {
        return;
    };
    let inputs: Vec<sa_mod_manager_game_doctors::SpecialKInstanceInput<'_>> = special_k
        .instances
        .iter()
        .map(|instance| sa_mod_manager_game_doctors::SpecialKInstanceInput {
            root: &instance.root,
            profile: instance.profile.as_deref(),
            crash_log: instance.crash_log.as_deref(),
            blacklist_matches: &instance.blacklist_matches,
        })
        .collect();
    findings.extend(super::map_game_doctor_findings(
        sa_mod_manager_game_doctors::special_k_integration_findings(
            &special_k.root,
            &inputs,
        ),
    ));
}
