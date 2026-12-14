//! The per-file rules a profile stores: `ModLoader` ignore patterns, run skip patterns and destination winners.

use super::{Path, ProfileModActivation, AppError, load_profile_for_edit, write_profile_json};

/// Add or remove a file pattern from the profile's ModLoader `IgnoreFiles` list.
/// The value is stored in the profile's unmodeled `extra` map, where the run
/// renderer already reads it.
pub(crate) fn set_profile_ignore_file(
    game_root: &Path,
    profile_name: &str,
    file: &str,
    ignore: ProfileModActivation,
) -> Result<(), AppError>
{
    let ignore = ignore.is_enabled();
    let file = file.trim();
    if file.is_empty()
    {
        return Err(AppError::Usage("ignore file pattern is empty".to_string()));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("ignore_files".to_string())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let Some(items) = entry.as_array_mut() else {
        return Err(AppError::Usage(
            "profile ignore_files field is not an array".to_string(),
        ));
    };
    // ModLoader reads a pattern without regard to case or separator, so one
    // spelled differently is the same pattern: un-ignoring removes every
    // spelling of it, or the file stays ignored.
    let identity = |pattern: &str| pattern.trim().replace('\\', "/").to_lowercase();
    let wanted = identity(file);
    let same_pattern = |value: &serde_json::Value| value.as_str().is_some_and(|value| identity(value) == wanted);
    if ignore
    {
        if !items.iter().any(same_pattern)
        {
            items.push(serde_json::Value::String(file.to_string()));
        }
    }
    else
    {
        items.retain(|value| !same_pattern(value));
    }
    if items.is_empty()
    {
        profile.extra.remove("ignore_files");
    }
    return write_profile_json(game_root, &profile);
}

/// Add or remove a relative file pattern from the profile's `skip_files` list.
/// These files are not copied during a run (unlike ModLoader `IgnoreFiles`,
/// which hide a copied file from the loader).
pub(crate) fn set_profile_skip_file(
    game_root: &Path,
    profile_name: &str,
    file: &str,
    skip: ProfileModActivation,
) -> Result<(), AppError>
{
    let skip = skip.is_enabled();
    let file = file.trim();
    if file.is_empty()
    {
        return Err(AppError::Usage("skip file pattern is empty".to_string()));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("skip_files".to_string())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let Some(items) = entry.as_array_mut() else {
        return Err(AppError::Usage(
            "profile skip_files field is not an array".to_string(),
        ));
    };
    // A run matches skip patterns without regard to case or separator, so
    // one spelled differently is the same pattern: un-skipping removes every
    // spelling of it, or the file stays skipped.
    let identity = crate::planning::pattern_identity(file);
    let same_pattern = |value: &serde_json::Value| {
        return value
            .as_str()
            .is_some_and(|value| crate::planning::pattern_identity(value) == identity);
    };
    if skip
    {
        if !items.iter().any(same_pattern)
        {
            items.push(serde_json::Value::String(file.to_string()));
        }
    }
    else
    {
        items.retain(|value| !same_pattern(value));
    }
    if items.is_empty()
    {
        profile.extra.remove("skip_files");
    }
    return write_profile_json(game_root, &profile);
}

/// Set or clear a per-destination winner override. The pattern matches the
/// destination path relative to the game root (bare names match file names);
/// the losing mods' copies are skipped during a run.
pub(crate) fn set_profile_winner(
    game_root: &Path,
    profile_name: &str,
    pattern: &str,
    winner: Option<&str>,
) -> Result<(), AppError>
{
    let pattern = pattern.trim();
    if pattern.is_empty()
    {
        return Err(AppError::Usage("winner pattern is empty".to_string()));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let winner = winner.map(str::trim);
    // A winner naming a mod that is not in the profile suppresses every other
    // mod's copy of the destination and never copies one itself, so the file
    // silently stops being materialized. Reject the typo at the source.
    if let Some(winner) = winner
    {
        if winner.is_empty()
        {
            return Err(AppError::Usage("winning mod id is empty".to_string()));
        }
        if !profile
            .mods
            .iter()
            .any(|entry| entry.id.eq_ignore_ascii_case(winner))
        {
            return Err(AppError::Usage(format!(
                "profile `{profile_name}` has no mod `{winner}`; a winner must name a mod in the profile"
            )));
        }
    }
    let entry = profile
        .extra
        .entry("winners".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = entry.as_object_mut() else {
        return Err(AppError::Usage(
            "profile winners field is not an object".to_string(),
        ));
    };
    // A run matches patterns without regard to case or separator, so one
    // spelled differently is the same claim: a new choice replaces it, or the
    // two claims (naming different mods) would suppress each other and leave
    // the file with no provider.
    let identity = crate::planning::pattern_identity(pattern);
    let same_pattern = |existing: &str| {
        return crate::planning::pattern_identity(existing) == identity;
    };
    object.retain(|existing, _| !same_pattern(existing));
    if let Some(winner) = winner
    {
        object.insert(
            pattern.to_string(),
            serde_json::Value::String(winner.to_string()),
        );
    }
    if object.is_empty()
    {
        profile.extra.remove("winners");
    }
    return write_profile_json(game_root, &profile);
}
