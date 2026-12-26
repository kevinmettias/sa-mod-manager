//! The profile policy a copy pass applies, and how winner claims decide which mod writes a destination.

use super::{BTreeMap, is_winner_pattern_match, BTreeSet, Path};

#[derive(Clone, Copy)]
pub(crate) struct CopyPolicy<'a>
{
    /// Profile `skip_files` patterns, relative to the source root.
    pub(crate) skip: &'a [String],
    /// Which mod wins a destination, where anything but load order says so.
    pub(crate) winners: Option<&'a WinnerClaims>,
    /// What each claimed winner the run deploys provides (lowercased mod id →
    /// [`WinnerFiles`]). A claim decides only among a destination's providers,
    /// so it never suppresses a file its winner does not have. A winner missing
    /// here is one the run leaves out, and provides nothing.
    pub(crate) winner_provides: Option<&'a WinnerProvides>,
    /// The mod currently being copied.
    pub(crate) mod_id: &'a str,
}

/// Which mod wins a destination, beyond load order: the `winners` rules the
/// user stored in the profile, then what the package's conflict strategy
/// decided for destinations no rule decides. Built only by the profile
/// deployment authority (`crate::planning::resolve_profile_deployment`), so
/// every consumer applies the same winners.
#[derive(Clone, Debug, Default)]
pub(crate) struct WinnerClaims
{
    /// Destination-path glob → mod id that should win that file.
    rules: BTreeMap<String, String>,
    /// Destination key ([`destination_key`]) → the provider the conflict
    /// strategy chose.
    decisions: BTreeMap<String, String>,
}

impl WinnerClaims
{
    /// The user's stored rules alone.
    pub(crate) fn from_rules(rules: BTreeMap<String, String>) -> Self
    {
        return Self {
            rules,
            decisions: BTreeMap::new(),
        };
    }

    /// These rules with a conflict strategy's decisions, keyed by
    /// [`destination_key`]. The caller leaves out every destination a rule
    /// already decides.
    pub(crate) fn with_decisions(self, decisions: BTreeMap<String, String>) -> Self
    {
        return Self {
            rules: self.rules,
            decisions,
        };
    }

    /// Whether load order alone decides every destination.
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.rules.is_empty() && self.decisions.is_empty();
    }

    /// The user's stored rules: destination pattern → mod id.
    pub(crate) fn rules(&self) -> &BTreeMap<String, String>
    {
        return &self.rules;
    }

    /// Every mod id named by a stored rule that matches this destination.
    pub(crate) fn rule_claims(&self, relative: &str) -> Vec<String>
    {
        return self
            .rules
            .iter()
            .filter(|&(pattern, _winner)| is_winner_pattern_match(pattern, relative))
            .map(|(_pattern, winner)| winner.clone())
            .collect();
    }

    /// The provider the conflict strategy chose for this destination.
    pub(crate) fn strategy_winner(&self, relative: &str) -> Option<&str>
    {
        return self
            .decisions
            .get(&destination_key(relative))
            .map(String::as_str);
    }
}

/// Every mod id that claims this destination: those the matching stored rules
/// name, then the conflict strategy's choice where no rule decides. Empty
/// means load order decides; two different providers mean nothing copies the
/// file (each claim suppresses the other's mod).
pub(crate) fn winner_claims(winners: &WinnerClaims, relative: &str) -> Vec<String>
{
    let mut claims = winners.rule_claims(relative);
    claims.extend(winners.strategy_winner(relative).map(str::to_string));
    return claims;
}

/// What a claimed winner the run deploys provides, as far as the run can tell
/// before copying.
#[derive(Clone, Debug)]
pub(crate) enum WinnerFiles
{
    /// Its destinations ([`winner_destination_key`]s); empty when the run
    /// copies nothing of it (disabled in its mod.json, awaiting review).
    Known(BTreeSet<String>),
    /// Its files are only known once its archive is extracted during the
    /// copy, so its claims apply as written.
    Unlisted,
}

/// Lowercased mod id → what that claimed winner provides.
pub(crate) type WinnerProvides = BTreeMap<String, WinnerFiles>;

/// Whether the currently copied mod is allowed to write `dest`: a matching
/// `winners` rule naming another mod that provides `dest` suppresses this
/// copy. A claim by a mod that does not provide `dest` decides nothing, so the
/// file is not left without any provider. Where no rule decides, the conflict
/// strategy's choice does; where it made none, load order does.
pub(crate) fn has_destination_winner_allowance(
    policy: &CopyPolicy<'_>,
    dest: &Path,
    game_root: &Path,
) -> bool
{
    let Some(winners) = policy.winners else {
        return true;
    };
    let relative = dest
        .strip_prefix(game_root)
        .unwrap_or(dest)
        .to_string_lossy()
        .replace('\\', "/");
    let key = destination_key(&relative);
    let mut is_claimed_for_this_mod = false;
    for winner in winners.rule_claims(&relative)
    {
        if winner.eq_ignore_ascii_case(policy.mod_id)
        {
            is_claimed_for_this_mod = true;
            continue;
        }
        if is_winner_providing(policy, &winner, &key)
        {
            return false;
        }
    }
    if is_claimed_for_this_mod
    {
        return true;
    }
    return winners
        .strategy_winner(&relative)
        .is_none_or(|winner| winner.eq_ignore_ascii_case(policy.mod_id));
}

/// Whether the mod a rule names provides the destination. Without the
/// winners' files the claim stands. With them, a winner the run does not
/// deploy (disabled, awaiting review, removed from the profile) provides
/// nothing, so the rule decides nothing; one whose files are only known once
/// extracted keeps its claim as written.
fn is_winner_providing(policy: &CopyPolicy<'_>, winner: &str, key: &str) -> bool
{
    let Some(provides) = policy.winner_provides else {
        return true;
    };
    return match provides.get(&winner.to_lowercase())
    {
        None => false,
        Some(WinnerFiles::Known(destinations)) => destinations.contains(key),
        Some(WinnerFiles::Unlisted) => true,
    };
}

/// How a destination is keyed when matching winners to the files they
/// provide: relative to the game root, `/`-separated, lowercased (the game
/// folders are case-insensitive).
pub(crate) fn winner_destination_key(dest: &Path, game_root: &Path) -> String
{
    return destination_key(&dest.strip_prefix(game_root).unwrap_or(dest).to_string_lossy());
}

/// [`winner_destination_key`] of a path already relative to the game root.
pub(crate) fn destination_key(relative: &str) -> String
{
    return relative.replace('\\', "/").to_lowercase();
}
