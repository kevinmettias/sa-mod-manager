//! The per-mod and per-pair view of a profile's conflicts, with the external-tool half, for load-order decisions.

use super::{Serialize, Path, AppError, collect_profile_conflict_report, suggest_step_choices, collect_cross_kind_collisions, collect_bootstrap_collisions, CrossKindCollision, BootstrapCollision, ShadowedMod, ProfileConflict, BTreeMap, StepSuggestionReport};

pub(crate) fn collect_mod_conflict_summary(
    game_root: &Path,
    profile_name: &str,
) -> Result<ModConflictReport, AppError>
{
    let report = collect_profile_conflict_report(game_root, profile_name)?;
    let steps = suggest_step_choices(game_root, profile_name)?;
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    let bootstrap = collect_bootstrap_collisions(game_root, profile_name)?;
    return Ok(ModConflictReport {
        mods: summarize_conflicts(&report.conflicts),
        pairs: summarize_conflict_pairs(&report.conflicts),
        steps: summarize_step_suggestions(&steps),
        cross_kind,
        bootstrap,
        shadowed: report.shadowed,
    });
}

/// How many conflicting files one mod wins and loses: the per-mod view of the
/// same conflict list, for load-order decisions. A mod that only loses is the
/// candidate to move later; one that wins a large share is effectively last
/// for those files.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModConflictSummary
{
    pub(crate) mod_id: String,
    pub(crate) wins: usize,
    pub(crate) losses: usize,
    /// Shared files where no winner is decided (conflicting override claims).
    pub(crate) undecided: usize,
}

/// One winner/loser pair and how many shared files it decides: the smallest
/// actionable ordering unit ("moving B later than A flips these files").
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ConflictPairSummary
{
    pub(crate) winner: String,
    pub(crate) loser: String,
    pub(crate) files: usize,
}

/// Which provider a load-order default would apply for each undecided shared
/// external-tool target, without repeating one row per game file.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SuggestedProvider
{
    pub(crate) mod_id: String,
    pub(crate) targets: usize,
}

/// The external-tool half of the conflict picture: copied-file conflicts do
/// not see packages that write the same game file inside an archive, so a
/// profile can report no file conflicts while a hundred targets are undecided.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct StepConflictSummary
{
    pub(crate) shared: usize,
    pub(crate) decided: usize,
    pub(crate) undecided: usize,
    pub(crate) suggested_providers: Vec<SuggestedProvider>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModConflictReport
{
    pub(crate) mods: Vec<ModConflictSummary>,
    pub(crate) pairs: Vec<ConflictPairSummary>,
    pub(crate) steps: StepConflictSummary,
    /// Files a copy and an external-tool step both claim.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) cross_kind: Vec<CrossKindCollision>,
    /// Runtime-layer files more than one enabled mod ships.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) bootstrap: Vec<BootstrapCollision>,
    /// Enabled mods whose every copyable target is won by another mod.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) shadowed: Vec<ShadowedMod>,
}

/// Winner/loser pairs whose winner load order actually decides. Targets fixed
/// by a `winners` override or by the game's conflict strategy are left out:
/// moving the loser cannot flip them, so they would make a pair's file count
/// promise more than the action delivers.
pub(in crate::workspace::compat) fn summarize_conflict_pairs(conflicts: &[ProfileConflict]) -> Vec<ConflictPairSummary>
{
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for conflict in conflicts
    {
        // Load order cannot flip a file the run never copies or a documentation
        // file; a fixed override or an undecided target is not flipped either.
        if !is_orderable_conflict(conflict)
        {
            continue;
        }
        if conflict.winner.is_empty() || !is_decided_by_load_order(conflict)
        {
            continue;
        }
        for provider in &conflict.providers
        {
            if *provider == conflict.winner
            {
                continue;
            }
            let files = counts
                .entry((conflict.winner.clone(), provider.clone()))
                .or_insert(0);
            *files = files.saturating_add(1);
        }
    }
    let mut pairs: Vec<ConflictPairSummary> = counts
        .into_iter()
        .map(|((winner, loser), files)| ConflictPairSummary {
            winner,
            loser,
            files,
        })
        .collect();
    pairs.sort_by(|left, right| {
        right
            .files
            .cmp(&left.files)
            .then_with(|| left.winner.cmp(&right.winner))
            .then_with(|| left.loser.cmp(&right.loser))
    });
    return pairs;
}

/// Whether neither a stored override nor a conflict strategy chose the winner.
fn is_decided_by_load_order(conflict: &ProfileConflict) -> bool
{
    return conflict.winner_override.is_none() && conflict.decided_by.is_none();
}

/// Whether load order can meaningfully decide this conflict. Protected targets
/// are never copied and documentation has no functional effect, so neither is
/// an ordering choice.
pub(in crate::workspace::compat) fn is_orderable_conflict(conflict: &ProfileConflict) -> bool
{
    return conflict.protected.is_none() && !conflict.documentation;
}

pub(in crate::workspace::compat) fn summarize_step_suggestions(report: &StepSuggestionReport) -> StepConflictSummary
{
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for suggestion in &report.suggestions
    {
        let targets = counts.entry(suggestion.suggested.clone()).or_insert(0);
        *targets = targets.saturating_add(1);
    }
    let mut suggested_providers: Vec<SuggestedProvider> = counts
        .into_iter()
        .map(|(mod_id, targets)| SuggestedProvider { mod_id, targets })
        .collect();
    suggested_providers.sort_by(|left, right| {
        right
            .targets
            .cmp(&left.targets)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    return StepConflictSummary {
        shared: report.shared,
        decided: report.shared.saturating_sub(report.undecided),
        undecided: report.undecided,
        suggested_providers,
    };
}

pub(in crate::workspace::compat) fn summarize_conflicts(conflicts: &[ProfileConflict]) -> Vec<ModConflictSummary>
{
    let mut counts: BTreeMap<String, ModConflictSummary> = BTreeMap::new();
    for conflict in conflicts
    {
        // A run never copies a protected target and documentation has no
        // functional effect, so no load-order move can win or lose either;
        // counting them would recommend an ordering that does nothing.
        if !is_orderable_conflict(conflict)
        {
            continue;
        }
        for provider in &conflict.providers
        {
            let entry = counts
                .entry(provider.clone())
                .or_insert_with(|| ModConflictSummary {
                    mod_id: provider.clone(),
                    wins: 0,
                    losses: 0,
                    undecided: 0,
                });
            if conflict.winner.is_empty()
            {
                entry.undecided = entry.undecided.saturating_add(1);
            }
            else if conflict.winner == *provider
            {
                entry.wins = entry.wins.saturating_add(1);
            }
            else
            {
                entry.losses = entry.losses.saturating_add(1);
            }
        }
    }
    let mut summary: Vec<ModConflictSummary> = counts.into_values().collect();
    summary.sort_by(|left, right| {
        right
            .losses
            .cmp(&left.losses)
            .then_with(|| right.wins.cmp(&left.wins))
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    return summary;
}
