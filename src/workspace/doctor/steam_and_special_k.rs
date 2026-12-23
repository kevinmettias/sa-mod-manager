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
        findings.extend(super::doctor_findings(
            "steam_integration",
            Path::new("."),
            serde_json::json!({
                "library": status.library,
                "app_id": status.app_id,
                "name": status.name,
                "root_value": status.root,
                "state_flags": status.state_flags,
            }),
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
    findings.extend(super::doctor_findings(
        "special_k_integration",
        Path::new("."),
        serde_json::json!({
            "special_k_root": special_k.root,
            "instances": special_k.instances.iter().map(|instance| {
                return serde_json::json!({
                    "root": instance.root,
                    "profile": instance.profile,
                    "crash_log": instance.crash_log,
                    "blacklist_matches": instance.blacklist_matches,
                });
            }).collect::<Vec<_>>(),
        }),
    ));
}
