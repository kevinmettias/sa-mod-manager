//! The profile's `winners` overrides: reading them, applying them as a run does, and finding patterns that decide nothing or disagree.

use super::{Path, AppError, build_content_index, is_winner_pattern_match, ContentEntry, WinnerClaims};

/// Who wins a profile's targets beyond load order: its stored `winners` rules,
/// then what the game's conflict strategy decided. Exactly the claims a run
/// applies.
pub(crate) fn profile_winner_map(
    game_root: &Path,
    profile_name: &str,
) -> Result<WinnerClaims, AppError>
{
    return Ok(crate::planning::resolve_profile_deployment(game_root, profile_name)?.winners);
}

/// The claims that decide a target, as the run applies them: only a claim
/// whose named mod provides the target counts. A claim by a mod that lacks it
/// decides nothing (the run never suppresses a copy for it).
pub(in crate::workspace::compat) fn effective_claims<'a>(providers: &[String], claims: &'a [String]) -> Vec<&'a String>
{
    return claims
        .iter()
        .filter(|claim| providers.iter().any(|provider| provider.eq_ignore_ascii_case(claim)))
        .collect();
}

/// The stored rule that decides a target, or the first of several that
/// disagree and so suppress each other. A rule naming a mod that does not
/// provide the target decides nothing and is not one.
pub(in crate::workspace::compat) fn effective_rule_claim(winners: &WinnerClaims, entry: &ContentEntry) -> Option<String>
{
    let claims = winners.rule_claims(&entry.target);
    return effective_claims(&entry.providers, &claims).first().map(|claim| return (*claim).clone());
}

/// The mod that actually materializes a target once `winners` claims are
/// applied, exactly as a run applies them (see `effective_winner`, which the
/// content index uses too).
pub(crate) fn pick_effective_winner(providers: &[String], claims: &[String]) -> Option<String>
{
    return crate::planning::effective_winner(providers, claims).cloned();
}

/// `winners` patterns that decide nothing: one that matches no file the
/// profile installs, or whose named mod provides none of the files it matches,
/// so a run leaves them to load order. Harmless to a run, but usually a typo, a
/// file named without the folder it lands in (`modloader/<folder>/...`), or a
/// rule left behind after a mod changed.
pub(crate) fn idle_winner_rules(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let ordered = crate::planning::read_ordered_profile(game_root, profile_name)?;
    let winners = ordered.winner_rules();
    if winners.is_empty()
    {
        return Ok(Vec::new());
    }
    let index = build_content_index(game_root, &ordered.indexed_mods()?);
    let mut idle = Vec::new();
    for (pattern, winner) in winners.rules()
    {
        let matched: Vec<_> = index
            .entries
            .iter()
            .filter(|entry| is_winner_pattern_match(pattern, &entry.target))
            .collect();
        if matched.is_empty()
        {
            let warning = unmatched_winner_rule(pattern, &index.entries);
            idle.push(warning);
            continue;
        }
        let provides_any = matched.iter().any(|entry| {
            entry
                .providers
                .iter()
                .any(|id| id.eq_ignore_ascii_case(winner))
        });
        if !matched.is_empty() && !provides_any
        {
            idle.push(format!(
                "winner `{pattern}` names `{winner}`, which provides none of the {} file(s) it matches; the rule decides nothing and they go by load order",
                matched.len()
            ));
        }
    }
    return Ok(idle);
}

/// The warning for a winner pattern that matches no file the profile
/// installs, naming where a file it spells without its folder lands.
pub(in crate::workspace::compat) fn unmatched_winner_rule(pattern: &str, entries: &[ContentEntry]) -> String
{
    let suffix = format!("/{}", pattern.trim().trim_start_matches('/').replace('\\', "/").to_ascii_lowercase());
    let landing = entries
        .iter()
        .find(|entry| entry.target.to_ascii_lowercase().ends_with(&suffix))
        .map(|entry| entry.target.as_str());
    return match landing
    {
        Some(target) => format!(
            "winner `{pattern}` matches no file this profile installs, so it decides nothing: the file lands at `{target}`; name it that way, or by its bare file name to match it in every folder"
        ),
        None => format!("winner `{pattern}` matches no file this profile installs, so it decides nothing"),
    };
}

pub(in crate::workspace::compat) const MAX_DISAGREEMENTS: usize = 3;

/// Problems with a profile's `winners` overrides that would silently stop a file
/// from being copied. A run lets a claim decide only among a file's providers,
/// so a pattern naming a mod that lacks a file leaves that file to load order
/// (it is copied); what does stop a copy is two patterns naming different
/// providers of the same target, which suppress each other.
pub(crate) fn winner_override_problems(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let ordered = crate::planning::read_ordered_profile(game_root, profile_name)?;
    let winners = ordered.winner_rules();
    if winners.is_empty()
    {
        return Ok(Vec::new());
    }
    let index = build_content_index(game_root, &ordered.indexed_mods()?);
    let mut problems = Vec::new();
    let mut disagreements = 0usize;
    for entry in &index.entries
    {
        let all_claims = winners.rule_claims(&entry.target);
        let claims: Vec<String> = effective_claims(&entry.providers, &all_claims)
            .into_iter()
            .cloned()
            .collect();
        let Some(first) = claims.first() else {
            continue;
        };
        if claims
            .iter()
            .all(|claim| claim.eq_ignore_ascii_case(first))
        {
            continue;
        }
        disagreements = disagreements.saturating_add(1);
        if disagreements <= MAX_DISAGREEMENTS
        {
            problems.push(format!(
                "winner patterns disagree on `{}`: {}; no mod would copy it",
                entry.target,
                claims.join(", ")
            ));
        }
    }
    let unlisted = disagreements.saturating_sub(MAX_DISAGREEMENTS);
    if unlisted > 0
    {
        problems.push(format!(
            "{unlisted} more target(s) have disagreeing winner patterns"
        ));
    }
    return Ok(problems);
}
