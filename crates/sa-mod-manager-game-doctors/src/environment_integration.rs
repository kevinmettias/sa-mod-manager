//! Findings from Steam install state and Special K injection status.

use super::{Finding, FindingDraft, Severity};

/// Steam's state flag meaning the app still needs an update.
pub const STEAM_STATE_UPDATE_REQUIRED: u64 = 4;

/// Steam manifest state for one install, supplied by the host.
pub struct SteamIntegrationInput<'a>
{
    pub library: Option<&'a str>,
    pub app_id: Option<&'a str>,
    pub name: Option<&'a str>,
    pub root: &'a str,
    pub state_flags: Option<u64>,
}

/// One Special K instance row, supplied by the host.
pub struct SpecialKInstanceInput<'a>
{
    pub root: &'a str,
    pub profile: Option<&'a str>,
    pub crash_log: Option<&'a str>,
    pub blacklist_matches: &'a [String],
}

/// Findings from Steam's own install state.
pub fn steam_integration_findings(status: &SteamIntegrationInput<'_>) -> Vec<Finding>
{
    let mut findings = Vec::new();
    let Some(library) = status.library else
    {
        return findings;
    };
    let Some(app_id) = status.app_id else
    {
        FindingDraft::new(
            "steam",
            "steam-manifest-missing",
            Severity::Info,
            "Inside a Steam library without an app manifest",
        )
        .detail(format!(
            "{} is under {library} but no appmanifest_<id>.acf names its common folder; Steam may not manage this install.",
            status.root
        ))
        .evidence(vec![library.to_string(), status.root.to_string()])
        .push(&mut findings);
        return findings;
    };
    let Some(flags) = status.state_flags else
    {
        return findings;
    };
    if flags & STEAM_STATE_UPDATE_REQUIRED != 0
    {
        return findings;
    }
    FindingDraft::new(
        "steam",
        "steam-app-not-installed",
        Severity::Warning,
        "Steam reports this app is not fully installed",
    )
    .detail(format!(
        "Steam app {app_id} has StateFlags {flags}; update or verify it in Steam before playing a modded profile."
    ))
    .evidence(vec![
        library.to_string(),
        status.name.unwrap_or_default().to_string(),
        status.root.to_string(),
    ])
    .fix("Update or verify the game in Steam")
    .push(&mut findings);
    return findings;
}

/// Inputs for the manager-owned local Special K wrapper finding.
pub struct SpecialKLocalInput<'a>
{
    pub environment_root: Option<&'a str>,
    pub proxy: Option<&'a str>,
}

/// Finding reporting that a profile uses the local Special K wrapper instead
/// of global injection.
pub fn special_k_local_finding(input: &SpecialKLocalInput<'_>) -> Finding
{
    let mut findings = Vec::new();
    FindingDraft::new(
        "special-k",
        "special-k-local",
        Severity::Info,
        "Special K runs locally in this environment",
    )
    .fact("Special K", "runs in the isolated copy")
    .detail(
        "The environment loads Special K as a d3d9.dll proxy with a tuned config (D3D9 only; D3D11/DDraw and Steam API hooks off), so global injection is bypassed.",
    )
    .evidence(
        input
            .environment_root
            .into_iter()
            .chain(input.proxy)
            .map(str::to_string)
            .collect(),
    )
    .push(&mut findings);
    return findings.remove(0);
}

/// Findings from Special K's blacklist and injection state.
pub fn special_k_integration_findings(
    special_k_root: &str,
    instances: &[SpecialKInstanceInput<'_>],
) -> Vec<Finding>
{
    let mut findings = Vec::new();
    if let Some(instance) = instances
        .iter()
        .find(|instance| !instance.blacklist_matches.is_empty())
    {
        FindingDraft::new(
            "special-k",
            "special-k-blacklisted",
            Severity::Info,
            "Special K blacklists this game",
        )
        .fact("Special K", "stays out of this game")
        .detail(format!(
            "Special K at {special_k_root} will not inject into {}; the blacklist names {}.",
            instance.root,
            instance.blacklist_matches.join(", ")
        ))
        .evidence(instance.blacklist_matches.to_vec())
        .push(&mut findings);
    }
    // The dangerous case is the one the old check never reported: a game SK
    // does not blacklist is injected whenever its global service is running.
    // A recorded crash log turns that from a possibility into evidence.
    let Some(injected) = instances.iter().find(|instance| {
        instance.blacklist_matches.is_empty() && instance.profile.is_some()
    })
    else
    {
        return findings;
    };
    let profile = injected.profile.unwrap_or_default();
    if let Some(crash_log) = injected.crash_log
    {
        FindingDraft::new(
            "special-k",
            "special-k-injection-crash",
            Severity::Warning,
            "Special K crashed this game",
        )
        .detail(format!(
            "Special K at {special_k_root} is not blacklisting {} and injects its DLL on launch; profile `{profile}` has a crash log at {crash_log}.",
            injected.root
        ))
        .evidence(vec![injected.root.to_string(), crash_log.to_string()])
        .fix(
            "Add this game to Special K's blacklist, or stop its global injection in SKIF, then relaunch. If Special K's features are wanted, tune its profile (for example raise GlobalInjectDelay) and retest.",
        )
        .push(&mut findings);
        return findings;
    }
    FindingDraft::new(
        "special-k",
        "special-k-injects",
        Severity::Info,
        "Special K will inject into this game",
    )
    .detail(format!(
        "Special K at {special_k_root} does not blacklist {} and has a profile `{profile}`; while global injection is running, its DLL loads into every launch.",
        injected.root
    ))
    .evidence(vec![injected.root.to_string()])
    .fix("If the game crashes at startup, add it to Special K's blacklist or stop global injection in SKIF.")
    .push(&mut findings);
    return findings;
}
