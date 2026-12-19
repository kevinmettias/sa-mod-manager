//! Catalog and content-hazard findings, dispatched by each game adapter's strategy.

use super::{PreflightOutcome, Path, AppError, check_profile_compat, push_missing_runtime_warnings, push_duplicate_plugin_warnings, command_word};

/// Dispatch package-declared content hazard rules when the resolved game
/// declares them, else the SA compatibility catalog for the legacy SA
/// install path until its package declares equivalent hazard rules.
pub(super) fn push_content_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    if let Some(spec) = context.hazards_spec()
    {
        return push_spec_hazards(outcome, game_root, profile_name, spec);
    }
    let Some(install) = context.install.as_ref() else
    {
        return Ok(());
    };
    if context
        .metadata()
        .and_then(|metadata| metadata.modloader_runtime)
        .unwrap_or(false)
    {
        return push_sa_catalog_hazards(outcome, game_root, profile_name);
    }
    return Ok(());
}

/// Run a package's `hazards.toml` rules.
pub(super) fn push_spec_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
    spec: &crate::capabilities::package_store::HazardsSpec,
) -> Result<(), AppError>
{
    match super::super::compat::collect_spec_warnings(game_root, profile_name, spec)
    {
        Ok(warnings) => outcome.warnings.extend(warnings),
        Err(err) => outcome.warnings.push(format!(
            "content hazards could not be checked against profile content: {err}"
        )),
    }
    return Ok(());
}

/// Semantic SA rules are advisory data; error-level findings block a run so a
/// known-bad combination cannot be materialized silently.
pub(super) fn push_sa_catalog_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    for finding in check_profile_compat(game_root, profile_name)?
    {
        let line = compat_finding_line(&finding, profile_name);
        match finding.severity.as_str()
        {
            "error" => outcome.blockers.push(line),
            "warning" => outcome.warnings.push(line),
            _ => {}
        }
    }
    push_missing_runtime_warnings(outcome, game_root, profile_name)?;
    push_duplicate_plugin_warnings(outcome, game_root, profile_name);
    return Ok(());
}

/// A semantic blocker that only says what is wrong leaves the owner to guess
/// the command. Carry the matched mod ids and, where the rule declares one, the
/// profile fix that clears it.
pub(super) fn compat_finding_line(finding: &super::super::compat::CompatFinding, profile_name: &str) -> String
{
    let mut line = format!("{}: {}", finding.rule, finding.message);
    if !finding.evidence.is_empty()
    {
        line.push_str(&format!(" ({})", finding.evidence.join("; ")));
    }
    match finding.kind.as_str()
    {
        "ignore_file" => {
            if let Some(file) = finding.fix.as_ref().and_then(|fix| fix.file.as_deref())
            {
                line.push_str(&format!(
                    " — fix: `profile-ignore {profile_name} {}` (or `doctor --fix`)",
                    command_word(file)
                ));
            }
        }
        // A conflict rule has no single safe automatic fix: the owner picks
        // which side to keep, and the evidence above names both mod ids.
        "conflict" => {
            line.push_str(&format!(
                " — fix: disable one of them with `profile-disable {profile_name} <id>`"
            ));
        }
        _ => {}
    }
    return line;
}

