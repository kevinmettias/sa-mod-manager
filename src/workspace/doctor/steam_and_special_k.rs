//! Findings from Steam's install state and Special K's injection blacklist.

use super::{Path, Finding, collect_steam_status, steam_instance_names, collect_special_k_status, Severity};

/// Steam's state flag meaning the app still needs an update.
pub(super) const STEAM_STATE_UPDATE_REQUIRED: u64 = 4;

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
        push_steam_finding(status, findings);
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
    push_special_k_finding(&special_k, findings);
}

pub(super) fn push_steam_finding(
    status: &super::super::steam::SteamGameStatus,
    findings: &mut Vec<Finding>,
)
{
    let Some(library) = &status.library else
    {
        return;
    };
    let Some(app_id) = &status.app_id else
    {
        findings.push(Finding {
            id: "steam-manifest-missing".to_string(),
            severity: Severity::Info,
            category: "steam".to_string(),
            title: "Inside a Steam library without an app manifest".to_string(),
            detail: format!(
                "{} is under {library} but no appmanifest_<id>.acf names its common folder; Steam may not manage this install.",
                status.root
            ),
            evidence: vec![library.clone(), status.root.clone()],
            suppressed: false,
            suggested_fix: None,
        });
        return;
    };
    let Some(flags) = status.state_flags else
    {
        return;
    };
    if flags & STEAM_STATE_UPDATE_REQUIRED != 0
    {
        return;
    }
    findings.push(Finding {
        id: "steam-app-not-installed".to_string(),
        severity: Severity::Warning,
        category: "steam".to_string(),
        title: "Steam reports this app is not fully installed".to_string(),
        detail: format!(
            "Steam app {app_id} has StateFlags {flags}; update or verify it in Steam before playing a modded profile."
        ),
        evidence: vec![
            library.clone(),
            status.name.clone().unwrap_or_default(),
            status.root.clone(),
        ],
        suppressed: false,
        suggested_fix: Some("Update or verify the game in Steam".to_string()),
    });
}

pub(super) fn push_special_k_finding(status: &super::super::special_k::SpecialKStatus, findings: &mut Vec<Finding>)
{
    if let Some(instance) = status
        .instances
        .iter()
        .find(|instance| !instance.blacklist_matches.is_empty())
    {
        findings.push(Finding {
            id: "special-k-blacklisted".to_string(),
            severity: Severity::Info,
            category: "special-k".to_string(),
            title: "Special K blacklists this game".to_string(),
            detail: format!(
                "Special K at {} will not inject into {}; the blacklist names {}.",
                status.root,
                instance.root,
                instance.blacklist_matches.join(", ")
            ),
            evidence: instance.blacklist_matches.clone(),
            suppressed: false,
            suggested_fix: None,
        });
    }
    // The dangerous case is the one the old check never reported: a game SK
    // does not blacklist is injected whenever its global service is running.
    // A recorded crash log turns that from a possibility into evidence.
    let Some(injected) = status.instances.iter().find(|instance| {
        instance.blacklist_matches.is_empty() && instance.profile.is_some()
    })
    else
    {
        return;
    };
    let profile = injected.profile.as_deref().unwrap_or_default();
    if let Some(crash_log) = &injected.crash_log
    {
        findings.push(Finding {
            id: "special-k-injection-crash".to_string(),
            severity: Severity::Warning,
            category: "special-k".to_string(),
            title: "Special K crashed this game".to_string(),
            detail: format!(
                "Special K at {} is not blacklisting {} and injects its DLL on launch; profile `{profile}` has a crash log at {crash_log}.",
                status.root, injected.root
            ),
            evidence: vec![injected.root.clone(), crash_log.clone()],
            suppressed: false,
            suggested_fix: Some(
                "Add this game to Special K's blacklist, or stop its global injection in SKIF, then relaunch. If Special K's features are wanted, tune its profile (for example raise GlobalInjectDelay) and retest."
                    .to_string(),
            ),
        });
        return;
    }
    findings.push(Finding {
        id: "special-k-injects".to_string(),
        severity: Severity::Info,
        category: "special-k".to_string(),
        title: "Special K will inject into this game".to_string(),
        detail: format!(
            "Special K at {} does not blacklist {} and has a profile `{profile}`; while global injection is running, its DLL loads into every launch.",
            status.root, injected.root
        ),
        evidence: vec![injected.root.clone()],
        suppressed: false,
        suggested_fix: Some(
            "If the game crashes at startup, add it to Special K's blacklist or stop global injection in SKIF."
                .to_string(),
        ),
    });
}
