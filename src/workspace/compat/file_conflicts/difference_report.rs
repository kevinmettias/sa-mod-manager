//! Line-level evidence and identity proof for every file conflict in a profile in one pass.

use super::{Serialize, ProviderDifference, Path, AppError, indexed_mods, build_content_index, profile_winner_map, MIN_PROVIDERS_FOR_CONFLICT, protected_target_kind_for_context, is_documentation_target, winner_claims, pick_effective_winner, provider_differences};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TextConflictDifference
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    pub(crate) winner: String,
    pub(crate) differences: Vec<ProviderDifference>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ConflictDifferenceReport
{
    pub(crate) profile: String,
    /// Every file conflict in the profile, before the display cap.
    pub(crate) conflicts: usize,
    /// Text/config conflicts that resolved a winner and can be compared.
    pub(crate) with_differences: usize,
    /// Conflicts whose every provider ships the same bytes (text or binary,
    /// binary only when the files are small enough to prove), so load order
    /// decides which copy lands but nothing is actually overridden.
    pub(crate) identical: usize,
    /// Shared targets a run never copies (the game executable, a loader DLL,
    /// save data), so there is no copy to compare.
    pub(crate) protected: usize,
    /// Shared documentation targets (readmes, licences): copied, but with no
    /// functional effect to compare.
    pub(crate) documentation: usize,
    /// Conflicts with no line-level evidence and no identity proof: binary
    /// content or unreadable copies. Together with `with_differences`,
    /// `identical`, `protected`, `documentation` and `undecided` this accounts
    /// for every conflict.
    pub(crate) without_line_review: usize,
    /// Conflicts whose winner patterns disagree: no mod would copy the file,
    /// so there is no winner to compare. Preflight blocks a run in this state.
    pub(crate) undecided: Vec<UndecidedConflict>,
    /// Entries left out by `limit`.
    pub(crate) truncated: usize,
    pub(crate) entries: Vec<TextConflictDifference>,
    /// Host-validated merged-content proposals from package plugins declaring
    /// `semantic_merge`, for conflicts whose plugins can merge the formats.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) semantic_merges: Vec<super::super::semantic_merge::SemanticMergeProposal>,
}

/// A conflict that cannot be compared because the profile's winner overrides
/// name different mods for the same target.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct UndecidedConflict
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The mod ids the matching winner patterns claim, in profile order.
    pub(crate) claims: Vec<String>,
}

/// Line-level evidence behind every text/config conflict in one pass: the same
/// per-provider comparison `explain --diff` prints for one target, run over
/// the whole profile so a 160-file conflict list can be reviewed without 160
/// commands. Binary targets are still compared (so an all-identical binary
/// group counts toward `identical`) but carry no lines, so they are left out
/// of `entries`.
pub(crate) fn collect_conflict_differences(
    game_root: &Path,
    profile_name: &str,
    limit: usize,
) -> Result<ConflictDifferenceReport, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let winners = profile_winner_map(game_root, profile_name)?;
    let context = crate::game::GameContext::resolve(game_root);
    let mut entries = Vec::new();
    let mut undecided = Vec::new();
    let mut conflicts = 0usize;
    let mut identical = 0usize;
    let mut protected = 0usize;
    let mut documentation = 0usize;
    let mut without_line_review = 0usize;
    for entry in &index.entries
    {
        if entry.providers.len() < MIN_PROVIDERS_FOR_CONFLICT
        {
            continue;
        }
        conflicts = conflicts.saturating_add(1);
        if protected_target_kind_for_context(Some(&context), &entry.target).is_some()
        {
            protected = protected.saturating_add(1);
            continue;
        }
        if is_documentation_target(&entry.target)
        {
            documentation = documentation.saturating_add(1);
            continue;
        }
        let claims = winner_claims(&winners, &entry.target);
        let winner_id = pick_effective_winner(&entry.providers, &claims).unwrap_or_default();
        if winner_id.is_empty()
        {
            undecided.push(UndecidedConflict {
                target: entry.target.clone(),
                providers: entry.providers.clone(),
                claims,
            });
            continue;
        }
        let differences = provider_differences(&mods, &entry.target, &entry.providers, &winner_id);
        if is_all_copies_identical(&differences)
        {
            identical = identical.saturating_add(1);
            continue;
        }
        let has_line_evidence = differences
            .iter()
            .any(|difference| difference.comparison == "text");
        if !has_line_evidence
        {
            without_line_review = without_line_review.saturating_add(1);
            continue;
        }
        entries.push(TextConflictDifference {
            target: entry.target.clone(),
            providers: entry.providers.clone(),
            winner: winner_id,
            differences,
        });
    }
    entries.sort_by(|left, right| left.target.cmp(&right.target));
    undecided.sort_by(|left, right| left.target.cmp(&right.target));
    let with_differences = entries.len();
    let truncated = entries.len().saturating_sub(limit);
    entries.truncate(limit);
    let targets: Vec<(String, String, Vec<String>)> = entries
        .iter()
        .map(|entry| {
            return (entry.target.clone(), entry.winner.clone(), entry.providers.clone());
        })
        .collect();
    let semantic_merges = match context.plugins_spec()
    {
        Some(spec) =>
        {
            super::super::semantic_merge::collect_semantic_merge_proposals(
                &spec.plugins,
                game_root,
                &mods,
                &targets,
            )?
        }
        None => Vec::new(),
    };
    return Ok(ConflictDifferenceReport {
        profile: profile_name.to_string(),
        conflicts,
        with_differences,
        identical,
        protected,
        documentation,
        without_line_review,
        undecided,
        truncated,
        entries,
        semantic_merges,
    });
}

/// Whether every losing provider's file is byte-identical to the winner's.
/// Such a target is still a conflict for materialization (one copy lands), but
/// there is no content to review or patch, so it is counted separately instead
/// of being listed as a line-level difference.
pub(in crate::workspace::compat) fn is_all_copies_identical(differences: &[ProviderDifference]) -> bool
{
    let mut losers = differences
        .iter()
        .filter(|difference| difference.role == "loser")
        .peekable();
    if losers.peek().is_none()
    {
        return false;
    }
    return losers.all(|difference| difference.comparison == "identical");
}
