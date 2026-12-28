//! Findings for the installed game version and enabled mods that declare it
//! incompatible.

use super::{Finding, FindingDraft, Severity};

/// One enabled mod whose compatibility range explicitly rejects the installed
/// game version.
pub struct IncompatibleModInput<'a>
{
    pub id: &'a str,
    pub reason: &'a str,
    pub evidence: Option<&'a str>,
    pub block: bool,
}

/// Installed-version inputs for doctor compatibility findings.
pub struct GameVersionDoctorInput<'a>
{
    pub display: &'a str,
    pub variant: &'a str,
    pub build_id: Option<u64>,
    pub evidence: &'a [String],
    pub changed: bool,
    pub previous_display: Option<&'a str>,
    pub incompatible_mods: &'a [IncompatibleModInput<'a>],
}

/// Build findings for the installed version, a version change and explicit
/// mod incompatibilities.
pub fn collect_game_version_findings(input: &GameVersionDoctorInput<'_>) -> Vec<Finding>
{
    let mut findings = Vec::new();
    let mut detail = format!("{} ({})", input.display, input.variant);
    if let Some(build) = input.build_id
    {
        detail.push_str(&format!("; steam build {build}"));
    }
    FindingDraft::new(
        "runtime",
        "game-version",
        Severity::Info,
        "Installed game version",
    )
    .fact("Game version", input.build_id.map_or_else(|| return input.display.to_string(), |build| return format!("{}, Steam build {build}", input.display)))
    .detail(detail)
    .evidence(input.evidence.to_vec())
    .push(&mut findings);
    if input.changed
    {
        FindingDraft::new(
            "compatibility",
            "game-version-changed",
            Severity::Warning,
            "The game version changed since it was last recorded",
        )
        .detail(format!(
            "{} -> {}; re-check mod compatibility",
            input.previous_display.unwrap_or("(unknown)"),
            input.display
        ))
        .evidence(input.evidence.to_vec())
        .fix("run `game version` and review `mod compat <id> --check`")
        .push(&mut findings);
    }
    for incompatible in input.incompatible_mods
    {
        FindingDraft::new(
            "compatibility",
            "mod-game-compat",
            if incompatible.block
            {
                Severity::Error
            }
            else
            {
                Severity::Warning
            },
            &format!(
                "{} is incompatible with the installed game",
                incompatible.id
            ),
        )
        .detail(incompatible.reason)
        .evidence(
            incompatible
                .evidence
                .map(|evidence| vec![evidence.to_string()])
                .unwrap_or_default(),
        )
        .fix(format!(
            "run `mod compat {} --check`, then override or disable the mod",
            incompatible.id
        ))
        .push(&mut findings);
    }
    return findings;
}
