//! Whether one enabled mod may join a run: shapes that need review, requirement and conflict matching, and the installed game version.

use super::{BTreeSet, PreflightOutcome};

/// Shapes that a human must approve before the package may run. Kept here as
/// strings so a mod.json written by an older/newer version still gates.
pub(super) fn has_review_requirement(shape: &str) -> bool
{
    return matches!(shape, "direct-game-tree" | "img-pack" | "installer-payload");
}

/// Whether another enabled mod (never `own_id` itself) matches a
/// `requires`/`conflicts` token, with the catalog's matcher (`=id` is exact).
/// A mod's own id must not satisfy its own requirement or trip its own
/// conflict: `proper_fixes_for_rosa_evolved` contains both `rosa_evolved` and
/// `proper_fixes`.
pub(super) fn is_another_enabled_mod_match(enabled_ids: &BTreeSet<String>, own_id: &str, token: &str) -> bool
{
    return enabled_ids
        .iter()
        .filter(|id| !id.eq_ignore_ascii_case(own_id))
        .any(|id| super::super::compat::is_id_match(id, token));
}

/// Record an incompatible version as a blocker or a warning.
pub(super) fn push_version_finding(
    outcome: &mut PreflightOutcome,
    mod_id: &str,
    display: &str,
    evaluation: &super::super::game_compat::GameCompatEvaluation,
)
{
    if evaluation.status != super::super::game_compat::GameCompatStatus::ExplicitIncompatible
    {
        return;
    }
    let line = format!("{mod_id} is outside the installed game version {display}: {}", evaluation.reason);
    if evaluation.policy == crate::model::GameCompatMode::Block && evaluation.explicit
    {
        outcome.blockers.push(line);
    }
    else
    {
        outcome.warnings.push(line);
    }
}
