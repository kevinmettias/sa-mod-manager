//! Enabled mods whose every copyable file loses to another mod.

use super::{Serialize, ContentEntry, BTreeMap, GameAdapterId, winner_claims, pick_effective_winner, protected_target_kind_for_context, is_documentation_target};

/// One enabled mod whose copyable files all lose to another mod: it currently
/// installs no game file through a run. A duplicate or older import left
/// enabled beside its successor is the common cause; the remedy is to disable
/// one or move it, not to change what a run copies.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ShadowedMod
{
    pub(crate) mod_id: String,
    /// Copyable targets it provides (protected and documentation excluded).
    pub(crate) provided: usize,
    /// The mod that wins the most of them.
    pub(crate) winner: String,
    pub(crate) won_by_winner: usize,
}

pub(in crate::workspace::compat) fn shadowed_mods(
    entries: &[ContentEntry],
    winners: &BTreeMap<String, String>,
    context: Option<&crate::game::GameContext>,
    adapter: Option<GameAdapterId>,
) -> Vec<ShadowedMod>
{
    let mut provided: BTreeMap<String, usize> = BTreeMap::new();
    let mut won: BTreeMap<String, usize> = BTreeMap::new();
    let mut undecided: BTreeMap<String, usize> = BTreeMap::new();
    let mut winner_counts: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for entry in entries
    {
        if !is_copyable_target(context, adapter, &entry.target)
        {
            continue;
        }
        for provider in &entry.providers
        {
            count_one(provided.entry(provider.clone()).or_default());
        }
        let claims = winner_claims(winners, &entry.target);
        match pick_effective_winner(&entry.providers, &claims)
        {
            Some(winner) =>
            {
                count_one(won.entry(winner.clone()).or_default());
                for provider in &entry.providers
                {
                    count_one(
                        winner_counts
                            .entry(provider.clone())
                            .or_default()
                            .entry(winner.clone())
                            .or_default(),
                    );
                }
            }
            None =>
            {
                for provider in &entry.providers
                {
                    count_one(undecided.entry(provider.clone()).or_default());
                }
            }
        }
    }
    let mut shadowed = Vec::new();
    for (mod_id, count) in &provided
    {
        let has_win = won.get(mod_id).copied().unwrap_or(0) > 0;
        let has_undecided = undecided.get(mod_id).copied().unwrap_or(0) > 0;
        let contributes_something = *count > 0 && !has_win && !has_undecided;
        if !contributes_something
        {
            continue;
        }
        let Some((winner, won_by_winner)) = winner_counts.get(mod_id).and_then(|counts| {
            counts
                .iter()
                .max_by(|left, right| left.1.cmp(right.1).then_with(|| right.0.cmp(left.0)))
        }) else
        {
            continue;
        };
        shadowed.push(ShadowedMod {
            mod_id: mod_id.clone(),
            provided: *count,
            winner: winner.clone(),
            won_by_winner: *won_by_winner,
        });
    }
    shadowed.sort_by(|left, right| {
        right
            .provided
            .cmp(&left.provided)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    return shadowed;
}

/// Adds one target to a tally.
fn count_one(tally: &mut usize)
{
    *tally = tally.saturating_add(1);
}

/// A mod is shadowed when it provides at least one copyable target and wins
/// none of them, with no undecided claim among them: something else lands
/// every file it offers. Sole-provider targets count as wins, so a mod with any
/// unshared content is not reported.
pub(in crate::workspace::compat) fn is_copyable_target(
    context: Option<&crate::game::GameContext>,
    adapter: Option<GameAdapterId>,
    target: &str,
) -> bool
{
    let protected = protected_target_kind_for_context(context, adapter, target).is_some();
    return !protected && !is_documentation_target(target);
}
