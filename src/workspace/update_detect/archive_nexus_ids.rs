//! Nexus mod ids embedded in an archive or folder id, and conflicts between them and a linked id.

use super::ModConfigJson;

pub(super) const MIN_TOKEN_CHARS: usize = 3;

pub(super) const MAX_TOKEN_CHARS: usize = 6;

/// A plausible Nexus mod id is a year-like number in this window.
pub(super) const MIN_NEXUS_YEAR: u64 = 1950;

pub(super) const MAX_NEXUS_YEAR: u64 = 2100;

/// Nexus ids embedded in an archive id (e.g. `...-2888-2-1`) identify the
/// mod's own page. A readme link to a different id is usually a dependency or a
/// bundled companion mod, not this mod's page.
pub(super) fn has_nexus_id_conflict(config: &ModConfigJson, nexus_id: u64) -> bool
{
    let ids: Vec<u64> = config
        .id
        .split(|character: char| !character.is_ascii_digit())
        .filter(|token| (MIN_TOKEN_CHARS..=MAX_TOKEN_CHARS).contains(&token.len()))
        .filter_map(|token| token.parse().ok())
        .collect();
    return !ids.is_empty() && !ids.contains(&nexus_id);
}

/// A Nexus mod id embedded in an archive or folder name (`...-233008-...`,
/// `storyline_improvement-2952-v1`). Years and timestamps are rejected.
pub(super) fn embedded_nexus_id(mod_id: &str) -> Option<u64>
{
    for token in mod_id.split(|character: char| !character.is_ascii_digit())
    {
        if !(MIN_TOKEN_CHARS..=MAX_TOKEN_CHARS).contains(&token.len()) || token.starts_with('0')
        {
            continue;
        }
        let Ok(id) = token.parse::<u64>() else {
            continue;
        };
        if (MIN_NEXUS_YEAR..=MAX_NEXUS_YEAR).contains(&id)
        {
            continue;
        }
        return Some(id);
    }
    return None;
}
