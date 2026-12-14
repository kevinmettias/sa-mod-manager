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

/// One profile member's install roots, checked as a run will copy them.
struct InstallRootCheck<'a>
{
    config: &'a ModConfigJson,
    entry: &'a ProfileModEntry,
    game_root: &'a Path,
    profile_name: &'a str,
    /// The game runs a CLEO that loads plugins from `CLEO/` only.
    legacy_cleo: bool,
}

/// How many of a mod's install roots are enabled, and how many of those are
/// bootstrap roots a run skips.
struct InstallRootCounts
{
    deployable: usize,
    bootstrap: usize,
}

/// Check each enabled install root a run copies. A root that leaves its
/// folder blocks the run, and a missing source is named: materialize
/// journals it and moves on, so the run would silently skip it. A source no
/// run may copy from (the game folder, the manager's own state) refuses the
/// run outright, forced or not.
fn check_install_roots(check: &InstallRootCheck<'_>, outcome: &mut PreflightOutcome) -> Result<InstallRootCounts, AppError>
{
    let config = check.config;
    let source_root = config
        .source_root
        .clone()
        .unwrap_or_else(|| config.package.clone());
    let mut counts = InstallRootCounts {
        deployable: 0,
        bootstrap: 0,
    };
    for root in effective_install_roots(&config.install_roots, &check.entry.root_overrides)
    {
        // A root in the config is already the owner's selection: `optional`
        // records where it came from (an option/language/settings folder),
        // not whether a run copies it. Materialization deploys every
        // enabled root, so preflight must count it too.
        if !root.enabled
        {
            continue;
        }
        counts.deployable = counts.deployable.saturating_add(1);
        if root.kind.eq_ignore_ascii_case("bootstrap")
        {
            counts.bootstrap = counts.bootstrap.saturating_add(1);
            continue;
        }
        // The run refuses a root whose source or target leaves its folder,
        // but only on reaching it, after copying every root before it.
        let (Ok(relative), Ok(_)) = (
            path_from_package_root(&root.source),
            path_from_package_root(&root.target),
        ) else {
            outcome.blockers.push(format!(
                "{}: install root `{}` -> `{}` leaves its folder, and the run would refuse it part-way through copying; correct the root or its target override in this profile",
                config.id, root.source, root.target
            ));
            continue;
        };
        let source = if root.source == "."
        {
            source_root.clone()
        }
        else
        {
            source_root.join(relative)
        };
        if let Some(reason) = super::integrity::forbidden_copy_source(&source, check.game_root)
        {
            return Err(AppError::Usage(format!(
                "{}: install root `{}` copies from {}, {reason}; a run would copy the manager's own files, so even a forced run refuses it. Re-import the mod, or link its own working folder with dev-link",
                config.id,
                root.source,
                source.display()
            )));
        }
        if check.legacy_cleo && is_cleo5_plugin_target(&root.target)
        {
            outcome.warnings.push(format!(
                "{}: install root `{}` installs into CLEO/cleo_plugins, but this game runs CLEO 4, which loads plugins from CLEO/ only; `profile-root-target {} {} {} CLEO` moves it there",
                config.id,
                root.source,
                check.profile_name,
                config.id,
                command_word(&root.source)
            ));
        }
        if !source.exists()
        {
            outcome.warnings.push(format!(
                "{}: install root `{}` source is missing ({}) and the run would skip it",
                config.id,
                root.source,
                source.display()
            ));
        }
    }
    return Ok(counts);
}

/// Whether an install root targets CLEO 5's plugin folder.
fn is_cleo5_plugin_target(target: &str) -> bool
{
    return normalize_path(target).trim_end_matches('/').eq_ignore_ascii_case("cleo/cleo_plugins");
}

/// Name each ordering rule the profile's load order breaks. The solver
/// honours a user rule, a mod's `priority_above` and the catalog's ordering
/// only in the order `load-order --apply` writes; a run deploys the profile's
/// own order, so a rule stored without that step decides nothing.
fn push_broken_order_rules(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let Ok(report) = super::plan_load_order(game_root, profile_name) else {
        return;
    };
    let position: BTreeMap<&str, i32> = report
        .order
        .iter()
        .map(|ordered| (ordered.id.as_str(), ordered.current_order))
        .collect();
    let honoured = report
        .constraints
        .iter()
        .filter(|constraint| constraint.status == super::load_order::LOAD_ORDER_STATUS_APPLIED);
    for constraint in honoured
    {
        let before = position.get(constraint.before.as_str());
        let after = position.get(constraint.after.as_str());
        let is_broken = before.zip(after).is_some_and(|(before, after)| before > after);
        if !is_broken
        {
            continue;
        }
        outcome.warnings.push(format!(
            "the load order puts `{}` after `{}`, against {}; a run deploys the profile's own order, so `load-order {profile_name} --apply` is what makes the rule count",
            constraint.before, constraint.after, constraint.reason
        ));
    }
}
