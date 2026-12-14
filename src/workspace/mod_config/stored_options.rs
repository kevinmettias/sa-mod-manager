//! The option selection a stored plan recorded, followed to the names the package being imported uses.

use super::{BTreeSet, Path, state_directory, read_mod_config_json, normalize_path};

/// The option selection a previously stored plan recorded, so a dry run or
/// re-import reproduces the same roots without re-passing `--include`.
/// `mod_id` is the id the import writes (an `--as` id when given): an update
/// archive is named for its release, not for the mod it updates, so looking
/// the selection up by the archive's own name would drop the user's options.
/// `available` are the options the package being imported has: a stored option
/// it names differently (below a renamed wrapper folder) follows to its new
/// name, or the update would select nothing and install nothing.
pub(crate) fn apply_stored_includes(
    includes: &mut BTreeSet<String>,
    game_root: &Path,
    mod_id: &str,
    available: &[String],
)
{
    if includes.is_empty()
    {
        *includes = stored_included_options(game_root, mod_id)
            .into_iter()
            .map(|stored| option_in_package(stored, available))
            .collect();
    }
}

pub(super) fn stored_included_options(game_root: &Path, mod_id: &str) -> BTreeSet<String>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(mod_id)
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&path) else
    {
        return BTreeSet::new();
    };
    return config
        .included_options
        .into_iter()
        .map(|option| normalize_path(&option))
        .filter(|option| !option.is_empty())
        .collect();
}

/// A stored option as the package being imported names it. One it still has
/// keeps its name. One below a wrapper folder the package no longer has
/// (`Opt v1/Option B`) is the single option with the same path below the
/// package's own (`Opt v2/Option B`). Anything else stays as stored, and the
/// plan then says it names nothing.
pub(super) fn option_in_package(stored: String, available: &[String]) -> String
{
    let key = |path: &str| normalize_path(path).to_ascii_lowercase();
    let stored_key = key(&stored);
    if available.iter().any(|option| key(option) == stored_key)
    {
        return stored;
    }
    let Some((wrapper, rest)) = stored_key.split_once('/') else {
        return stored;
    };
    let wrapper_prefix = format!("{wrapper}/");
    if available.iter().any(|option| key(option).starts_with(&wrapper_prefix))
    {
        return stored;
    }
    let mut renamed = available
        .iter()
        .filter(|option| key(option).split_once('/').is_some_and(|(_, option_rest)| option_rest == rest));
    let (Some(option), None) = (renamed.next(), renamed.next()) else {
        return stored;
    };
    crate::progressln!("option `{stored}` is now `{option}` in this version");
    return option.clone();
}
