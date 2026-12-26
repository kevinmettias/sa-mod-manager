//! Moves a conflict pair's losing mod right after its winner so the loser's copies win.

use super::{Path, AppError, ProfileConflict, collect_profile_conflicts, state_directory, read_profile_json, RuleClear, set_profile_mod_order_list};

/// What preferring a conflict pair's losing copy changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConflictPreference
{
    /// The loser now loads right after the winner.
    Moved,
    /// The loser already loaded after the winner.
    AlreadyLoadsAfter,
}

/// Who delivers the files two mods share, as the next run decides it.
pub(crate) struct PairWinners
{
    preferred: String,
    /// The files both mods provide, whoever wins them.
    shared: usize,
    /// The shared files the preferred mod does not win.
    lost: Vec<ProfileConflict>,
}

/// How many files a pair's summary names before it only counts them.
const LOST_FILES_NAMED: usize = 3;

impl PairWinners
{
    /// One clause saying whose copies win. Load order is only one of the things
    /// that decide: a stored winner rule, the game's own conflict strategy or a
    /// third mod can still give a file to someone else.
    pub(crate) fn summary(&self) -> String
    {
        if self.shared == 0
        {
            return "the two mods share no file a run copies".to_string();
        }
        if self.lost.is_empty()
        {
            return format!("{}'s copies win", self.preferred);
        }
        let named: Vec<String> = self.lost.iter().take(LOST_FILES_NAMED).map(describe_lost_file).collect();
        let unnamed = self.lost.len().saturating_sub(LOST_FILES_NAMED);
        let more = if unnamed == 0 { String::new() } else { format!("; and {unnamed} more") };
        return format!(
            "{} of the {} files they share still do not come from {}: {}{more}",
            self.lost.len(),
            self.shared,
            self.preferred,
            named.join("; "),
        );
    }

    /// Whether a stored winner rule would change who delivers a file.
    pub(crate) fn needs_winner_rule(&self) -> bool
    {
        return !self.lost.is_empty();
    }
}

fn describe_lost_file(conflict: &ProfileConflict) -> String
{
    let reason = match (&conflict.winner_override, &conflict.decided_by)
    {
        (Some(_), _) => "the profile's winner rules decide it".to_string(),
        (None, Some(strategy)) => format!("the game's conflict strategy `{strategy}` decides it"),
        (None, None) => "it loads later".to_string(),
    };
    if conflict.winner.is_empty()
    {
        return format!("{} has no winner ({reason})", conflict.target);
    }
    return format!("{} comes from {} ({reason})", conflict.target, conflict.winner);
}

/// Resolve who delivers the files `preferred` and `other` share, the same way
/// a run does.
pub(crate) fn pair_winners(
    game_root: &Path,
    profile_name: &str,
    preferred: &str,
    other: &str,
) -> Result<PairWinners, AppError>
{
    let conflicts = collect_profile_conflicts(game_root, profile_name)
        .map_err(|error| return error.context("the load order is stored, but who wins the shared files is unknown"))?;
    return Ok(winners_among(conflicts, preferred, other));
}

fn winners_among(conflicts: Vec<ProfileConflict>, preferred: &str, other: &str) -> PairWinners
{
    let provides = |conflict: &ProfileConflict, id: &str| -> bool {
        return conflict.providers.iter().any(|provider| return provider.eq_ignore_ascii_case(id));
    };
    let is_copied = |conflict: &ProfileConflict| -> bool {
        return conflict.protected.is_none() && !conflict.documentation;
    };
    let shared: Vec<ProfileConflict> = conflicts
        .into_iter()
        .filter(|conflict| {
            return is_copied(conflict) && provides(conflict, preferred) && provides(conflict, other);
        })
        .collect();
    let shared_count = shared.len();
    let lost = shared
        .into_iter()
        .filter(|conflict| return !conflict.winner.eq_ignore_ascii_case(preferred))
        .collect();
    return PairWinners { preferred: preferred.to_string(), shared: shared_count, lost };
}

/// Move `loser` immediately after `winner` in the profile's load order, so the
/// loser's copies win the files the pair shares (profile `winners` overrides
/// and the game's own conflict strategy still take precedence; [`pair_winners`]
/// says who wins after the move). The explicit human action behind a conflict pair;
/// every other mod keeps its relative position. Reports whether `loser`
/// already loaded after `winner`: the pair given the other way round, which
/// changes no winner.
pub(crate) fn prefer_conflict_copy(
    game_root: &Path,
    profile_name: &str,
    winner: &str,
    loser: &str,
) -> Result<ConflictPreference, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let mut ordered: Vec<(i32, String)> = profile
        .mods
        .iter()
        .map(|entry| (entry.load_order, entry.id.clone()))
        .collect();
    ordered.sort();
    let mut ids: Vec<String> = ordered.into_iter().map(|(_, id)| id).collect();
    // Ids as the user typed them (`ZZONE`) name the profile's own (`zzone`),
    // as every other command takes them; the move and the stored rule use
    // the profile's spelling, which a solve matches.
    let canonical = |typed: &str| ids.iter().find(|id| id.eq_ignore_ascii_case(typed)).cloned();
    let Some(loser) = canonical(loser) else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{loser}`"
        )));
    };
    let Some(winner) = canonical(winner) else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{winner}`"
        )));
    };
    if winner == loser
    {
        return Err(AppError::Usage(
            "a conflict pair needs two different mods".to_string(),
        ));
    }
    let Some(loser_index) = ids.iter().position(|id| *id == loser) else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{loser}`"
        )));
    };
    let already_after = ids.iter().position(|id| *id == winner).is_some_and(|index| index < loser_index);
    let moved = ids.remove(loser_index);
    let Some(winner_index) = ids.iter().position(|id| *id == winner)
    else
    {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no mod `{winner}`"
        )));
    };
    ids.insert(winner_index.saturating_add(1), moved);
    // Record the choice as a profile rule so a later solve cannot split the
    // pair the user just decided. It goes first: a rule refused for closing
    // an ordering cycle leaves the order as it was.
    super::super::super::profile_rules::update_profile_order_rules(
        game_root,
        profile_name,
        RuleClear::Keep,
        &[(winner, loser)],
    )?;
    set_profile_mod_order_list(game_root, profile_name, &ids)?;
    let preference = if already_after { ConflictPreference::AlreadyLoadsAfter } else { ConflictPreference::Moved };
    return Ok(preference);
}

#[cfg(test)]
mod tests;
