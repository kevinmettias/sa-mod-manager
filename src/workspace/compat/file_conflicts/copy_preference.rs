//! Moves a conflict pair's losing mod right after its winner so the loser's copies win.

use super::{Path, AppError, state_directory, read_profile_json, RuleClear, set_profile_mod_order_list};

/// What preferring a conflict pair's losing copy changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConflictPreference
{
    /// The loser now loads right after the winner, so its copies win.
    Moved,
    /// The loser already loaded after the winner: its copies already won.
    AlreadyLoadsAfter,
}

/// Move `loser` immediately after `winner` in the profile's load order, so the
/// loser's copies win the files the pair shares (profile `winners` overrides
/// still take precedence). The explicit human action behind a conflict pair;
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
