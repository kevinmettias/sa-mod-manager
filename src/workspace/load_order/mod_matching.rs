//! Matching a rule token to mods by id, display name, install roots and package metadata.

use super::{ModConfigJson, Path, ProfileModEntry, state_directory, read_mod_config_json, ProfileJson};

/// One enabled mod and the text a rule token may match: its id, its display
/// name and every install root's source/target. Catalog tokens were authored
/// against ModLoader folder names (`RoSA Project Evolved`), which are often not
/// the mod id, so matching only ids would report present mods as missing.
pub(crate) struct MatchableMod
{
    pub(crate) id: String,
    pub(crate) haystack: String,
    /// Whether the mod takes part in the solve. A disabled mod is listed too,
    /// so a token naming its id resolves to it alone (and, inactive, to
    /// nothing) instead of falling back to every mod whose name contains it.
    pub(crate) active: bool,
}

/// The text a rule token may match for one mod: its id, display name, install
/// roots and the ids/names its own package metadata declares. Ecosystem ids
/// (Fabric/Forge `modId`) often differ from the manager's library id, so
/// metadata is part of the haystack too.
pub(crate) fn matchable_for(id: &str, config: Option<&ModConfigJson>) -> MatchableMod
{
    let mut parts = vec![id.to_string()];
    if let Some(config) = config
    {
        if let Some(name) = &config.name
        {
            parts.push(name.clone());
        }
        for root in &config.install_roots
        {
            parts.push(root.source.clone());
            parts.push(root.target.clone());
        }
        for metadata in &config.package_metadata
        {
            if let Some(metadata_id) = &metadata.id
            {
                parts.push(metadata_id.clone());
            }
            if let Some(metadata_name) = &metadata.name
            {
                parts.push(metadata_name.clone());
            }
        }
    }
    return MatchableMod {
        id: id.to_string(),
        haystack: normalize_match_text(&parts.join(" ")),
        active: true,
    };
}

pub(crate) fn matchable_mods(game_root: &Path, enabled: &[&ProfileModEntry]) -> Vec<MatchableMod>
{
    return enabled
        .iter()
        .map(|entry| {
            let config_path = state_directory(game_root)
                .join("mods")
                .join(&entry.id)
                .join("mod.json");
            let config = read_mod_config_json(&config_path).ok();
            return matchable_for(&entry.id, config.as_ref());
        })
        .collect();
}

/// The enabled mods a solve's rule tokens match, plus the profile's disabled
/// mods as inactive entries. A rule naming a disabled mod by id then waits for
/// it; matching only enabled mods let the token fall back to substrings and
/// move a namesake (`fix_hd` for a rule about `fix`) no rule names.
pub(crate) fn solve_matchable_mods(
    game_root: &Path,
    profile: &ProfileJson,
    enabled: &[&ProfileModEntry],
) -> Vec<MatchableMod>
{
    let mut matchable = matchable_mods(game_root, enabled);
    for entry in profile.mods.iter().filter(|entry| !entry.enabled)
    {
        let mut inactive = matchable_for(&entry.id, None);
        inactive.active = false;
        matchable.push(inactive);
    }
    return matchable;
}

/// Lowercase and treat `_`, `-` and `.` as spaces so `proper_fixes` matches
/// `Proper Fixes` and `priority-proper-fixes` style tokens stay equivalent.
pub(crate) fn normalize_match_text(value: &str) -> String
{
    let mapped: String = value
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if character == '_' || character == '-' || character == '.'
            {
                ' '
            }
            else
            {
                character
            }
        })
        .collect();
    return mapped.split_whitespace().collect::<Vec<_>>().join(" ");
}

/// Mods matching a token. An exact normalized id match wins so a short
/// fragment cannot drag in unrelated mods when the exact id is present.
pub(crate) fn match_mods(matchable: &[MatchableMod], token: &str) -> Vec<String>
{
    let token = normalize_match_text(token);
    if token.is_empty()
    {
        return Vec::new();
    }
    let exact: Vec<&MatchableMod> = matchable
        .iter()
        .filter(|entry| normalize_match_text(&entry.id) == token)
        .collect();
    if !exact.is_empty()
    {
        // A token that is a mod's id means that mod alone, active or not.
        return exact
            .into_iter()
            .filter(|entry| entry.active)
            .map(|entry| entry.id.clone())
            .collect();
    }
    return matchable
        .iter()
        .filter(|entry| entry.active && entry.haystack.contains(&token))
        .map(|entry| entry.id.clone())
        .collect();
}
