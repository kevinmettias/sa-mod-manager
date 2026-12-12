use crate::prelude::*;

/// How many sample entries a preflight finding lists.
const EVIDENCE_LIMIT: usize = 3;
const PROBLEM_SAMPLE_LIMIT: usize = 2;
/// A distinctive readme token is at least this long.
const MIN_TOKEN_CHARS: usize = 4;
use crate::game::ContentHazardKind;
use crate::workspace::declared_preflight::push_declared_findings;

/// The result of checking a profile before any mutation. Blockers stop the
/// action unless `--force`; with force they become recorded overrides.
#[derive(Clone, Debug, Default)]
pub(crate) struct PreflightOutcome
{
    pub(crate) blockers: Vec<String>,
    pub(crate) warnings: Vec<String>,
    pub(crate) overrides: Vec<String>,
}

impl PreflightOutcome
{
    pub(crate) fn is_blocked(&self) -> bool
    {
        return !self.blockers.is_empty();
    }

    pub(crate) fn blocker_message(&self) -> String
    {
        return format!(
            "profile preflight failed; rerun with --force to override:\n  {}",
            self.blockers.join("\n  ")
        );
    }
}

/// Shapes that a human must approve before the package may run. Kept here as
/// strings so a mod.json written by an older/newer version still gates.
fn has_review_requirement(shape: &str) -> bool
{
    return matches!(shape, "direct-game-tree" | "img-pack" | "installer-payload");
}

/// Whether another enabled mod (never `own_id` itself) matches a
/// `requires`/`conflicts` token, with the catalog's matcher (`=id` is exact).
/// A mod's own id must not satisfy its own requirement or trip its own
/// conflict: `proper_fixes_for_rosa_evolved` contains both `rosa_evolved` and
/// `proper_fixes`.
fn is_another_enabled_mod_match(enabled_ids: &BTreeSet<String>, own_id: &str, token: &str) -> bool
{
    return enabled_ids
        .iter()
        .filter(|id| !id.eq_ignore_ascii_case(own_id))
        .any(|id| super::compat::is_id_match(id, token));
}

pub(crate) fn preflight_profile(
    game_root: &Path,
    profile_name: &str,
    force: ForceMode,
) -> Result<PreflightOutcome, AppError>
{
    return preflight_profile_verified(game_root, profile_name, force, HashDepth::Quick);
}

/// Record an incompatible version as a blocker or a warning.
fn push_version_finding(
    outcome: &mut PreflightOutcome,
    mod_id: &str,
    display: &str,
    evaluation: &super::game_compat::GameCompatEvaluation,
)
{
    if evaluation.status != super::game_compat::GameCompatStatus::ExplicitIncompatible
    {
        return;
    }
    let line = format!("{mod_id} is outside the installed game version {display}: {}", evaluation.reason);
    if evaluation.policy.eq_ignore_ascii_case("block") && evaluation.explicit
    {
        outcome.blockers.push(line);
    }
    else
    {
        outcome.warnings.push(line);
    }
}
