//! Catalog and content-hazard findings, dispatched by each game adapter's strategy.

use super::{PreflightOutcome, Path, AppError, check_profile_compat, push_missing_runtime_warnings, push_duplicate_plugin_warnings, command_word};
use crate::workspace::plugin_libraries::plugins_without_libraries;
use crate::workspace::run_plan::collect_played_files;

/// Dispatch package-declared content hazard rules and semantic compatibility
/// catalog rules for the resolved game, plus package-driven runtime and
/// duplicate-loader warnings.
pub(super) fn push_content_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    if let Some(spec) = context.hazards_spec()
    {
        push_spec_hazards(outcome, game_root, profile_name, spec)?;
    }
    if !context.has_resolved_game()
    {
        return Ok(());
    }
    push_catalog_hazards(outcome, game_root, profile_name)?;
    push_missing_runtime_warnings(outcome, game_root, profile_name)?;
    push_duplicate_plugin_warnings(outcome, game_root, profile_name);
    push_silent_plugin_warnings(outcome, game_root, profile_name);
    return Ok(());
}

/// Name each plugin that Windows will skip because a library it needs is
/// nowhere: the game starts, and what the plugin does is simply not there.
fn push_silent_plugin_warnings(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    // A profile that cannot be planned is reported by its own blocker.
    let Ok(played) = collect_played_files(game_root, profile_name) else
    {
        return;
    };
    for plugin in plugins_without_libraries(game_root, &played)
    {
        outcome.warnings.push(format!(
            "{} from {} will not start: it needs {}, which is neither in the game folder nor in this run",
            plugin.name,
            plugin.mod_id,
            plugin.missing_in_words()
        ));
    }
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

/// Semantic compatibility rules are advisory data; error-level findings block
/// a run so a known-bad combination cannot be materialized silently.
pub(super) fn push_catalog_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    for finding in check_profile_compat(game_root, profile_name)?
    {
        let line = compat_finding_line(&finding, profile_name);
        match finding.severity
        {
            crate::model::Severity::Error => outcome.blockers.push(line),
            crate::model::Severity::Warning => outcome.warnings.push(line),
            crate::model::Severity::Info => {}
        }
    }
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
    match finding.kind
    {
        crate::model::CompatRuleKind::IgnoreFile => {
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
        crate::model::CompatRuleKind::Conflict => {
            line.push_str(&format!(
                " — fix: disable one of them with `profile-disable {profile_name} <id>`"
            ));
        }
        _ => {}
    }
    return line;
}

