//! Clearing one target's patch operations, or the whole patch map, from a profile.

use super::{Path, AppError, read_profile, write_profile_json, is_same_game_path};

/// Remove every operation for one target, or the whole patch map when no
/// target is named. Returns the number of operations removed.
pub(crate) fn clear_profile_patches(
    game_root: &Path,
    profile_name: &str,
    target: Option<&str>,
) -> Result<usize, AppError>
{
    let mut profile = read_profile(game_root, profile_name)?;
    let Some(patches) = profile.extra.get_mut("patches") else {
        return Ok(0);
    };
    let removed = match target
    {
        Some(target) => remove_patch_target(patches, profile_name, target)?,
        None => {
            let count = patches
                .as_object()
                .map(|object| {
                    object
                        .values()
                        .map(|value| value.as_array().map(Vec::len).unwrap_or(0))
                        .sum()
                })
                .unwrap_or(0);
            profile.extra.remove("patches");
            count
        }
    };
    write_profile_json(game_root, &profile)?;
    return Ok(removed);
}

/// Remove one file's patch lists, under every spelling a profile holds it,
/// and report how many operations they held.
pub(super) fn remove_patch_target(
    patches: &mut serde_json::Value,
    profile_name: &str,
    target: &str,
) -> Result<usize, AppError>
{
    let Some(object) = patches.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` patches must be an object"
        )));
    };
    let spellings: Vec<String> = object
        .keys()
        .filter(|key| is_same_game_path(key, target))
        .cloned()
        .collect();
    let mut removed = 0usize;
    for key in spellings
    {
        if let Some(value) = object.remove(&key)
        {
            removed = removed.saturating_add(value.as_array().map_or(0, Vec::len));
        }
    }
    return Ok(removed);
}
