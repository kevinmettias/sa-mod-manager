//! Reading a profile's patch map: the listing, the key a file is filed under, and the operations one file gets.

use super::{Path, BTreeMap, AppError, is_same_game_path, LinePatch, parse_profile_patches, ProfileJson, state_directory, read_profile_json};

/// The profile's `patches` map as written in the profile JSON (target path ->
/// ordered operation objects), for display and editing.
pub(crate) fn list_profile_patches(
    game_root: &Path,
    profile_name: &str,
) -> Result<BTreeMap<String, serde_json::Value>, AppError>
{
    let profile = read_profile(game_root, profile_name)?;
    let Some(patches) = profile.extra.get("patches") else {
        return Ok(BTreeMap::new());
    };
    let Some(object) = patches.as_object() else {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` patches must be an object"
        )));
    };
    return Ok(object
        .iter()
        .map(|(target, operations)| (target.clone(), operations.clone()))
        .collect());
}

/// The key a profile's patch map already files `target` under, or the
/// normalized target when it has none. Edits to one file must share one
/// ordered operation list: under two spellings of the file a run patches it
/// once per key, in key order rather than the order the edits were added.
pub(crate) fn profile_patch_key(
    patches: &serde_json::Map<String, serde_json::Value>,
    target: &str,
) -> String
{
    let target = crate::reporting::normalize_game_file_path(target);
    return patches
        .keys()
        .find(|key| is_same_game_path(key, &target))
        .cloned()
        .unwrap_or(target);
}

/// Every operation a profile applies to one file, under each spelling it holds
/// the file, in the order a run applies them.
pub(crate) fn profile_patch_operations(
    profile_extra: &BTreeMap<String, serde_json::Value>,
    target: &str,
) -> Result<Vec<LinePatch>, AppError>
{
    return Ok(parse_profile_patches(profile_extra)?
        .into_iter()
        .filter(|(key, _)| is_same_game_path(key, target))
        .flat_map(|(_, operations)| operations)
        .collect());
}

pub(super) fn read_profile(game_root: &Path, profile_name: &str) -> Result<ProfileJson, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    return read_profile_json(&path);
}
