//! The profile policy a copy pass applies, and how winner claims decide which mod writes a destination.

use super::{BTreeMap, is_winner_pattern_match, BTreeSet, Path};

#[derive(Clone, Copy)]
pub(crate) struct CopyPolicy<'a>
{
    /// Profile `skip_files` patterns, relative to the source root.
    pub(crate) skip: &'a [String],
    /// Destination-path glob → mod id that should win that file.
    pub(crate) winners: Option<&'a BTreeMap<String, String>>,
    /// What each claimed winner the run deploys provides (lowercased mod id →
    /// [`WinnerFiles`]). A claim decides only among a destination's providers,
    /// so it never suppresses a file its winner does not have. A winner missing
    /// here is one the run leaves out, and provides nothing.
    pub(crate) winner_provides: Option<&'a WinnerProvides>,
    /// The mod currently being copied.
    pub(crate) mod_id: &'a str,
}

/// Every mod id named by a `winners` pattern that matches this destination.
/// Empty means no override applies; two different ids mean nothing copies the
/// file (each pattern suppresses the other's mod).
pub(crate) fn winner_claims(winners: &BTreeMap<String, String>, relative: &str) -> Vec<String>
{
    return winners
        .iter()
        .filter(|&(pattern, _winner)| is_winner_pattern_match(pattern, relative)).map(|(_pattern, winner)| winner.clone())
        .collect();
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
/// `winners` pattern naming another mod that provides `dest` suppresses this
/// copy. A claim by a mod that does not provide `dest` decides nothing, so the
/// file is not left without any provider.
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
    let key = winner_destination_key(dest, game_root);
    return winner_claims(winners, &relative).iter().all(|winner| {
        if winner.eq_ignore_ascii_case(policy.mod_id)
        {
            return true;
        }
        // Without the winners' files the claim stands. With them, a winner the
        // run does not deploy (disabled, awaiting review, removed from the
        // profile) provides nothing, so load order decides; one whose files
        // are only known once extracted keeps its claim as written.
        let provides = match policy.winner_provides
        {
            None => true,
            Some(provides) => match provides.get(&winner.to_lowercase())
            {
                None => false,
                Some(WinnerFiles::Known(destinations)) => destinations.contains(&key),
                Some(WinnerFiles::Unlisted) => true,
            },
        };
        return !provides;
    });
}

/// How a destination is keyed when matching winners to the files they
/// provide: relative to the game root, `/`-separated, lowercased (the game
/// folders are case-insensitive).
pub(crate) fn winner_destination_key(dest: &Path, game_root: &Path) -> String
{
    return dest
        .strip_prefix(game_root)
        .unwrap_or(dest)
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
}
