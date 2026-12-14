//! Exporting a profile's patch map as a portable file and importing or merging one into a profile.

use super::{Path, AppError, list_profile_patches, write_text_atomic, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, profile_patch_key, path_from_package_root, BTreeMap, parse_profile_patches, read_profile, write_profile_json};

/// Write a profile's patch map as a portable file another profile (or another
/// machine) can import. Returns the number of targets written.
pub(crate) fn export_profile_patches(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
) -> Result<usize, AppError>
{
    let patches = list_profile_patches(game_root, profile_name)?;
    let document = serde_json::json!({
        "version": 1,
        "profile": profile_name,
        "patches": patches,
    });
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize patch file: {err}")))?;
    write_text_atomic(path, &format!("{text}\n"))?;
    return Ok(patches.len());
}

/// Whether an imported patch document replaces the profile's patch map.
#[derive(Clone, Copy)]
pub(crate) enum PatchMerge
{
    Merge,
    Replace,
}

impl PatchMerge
{
    pub(super) fn is_replacing(self) -> bool
    {
        return matches!(self, PatchMerge::Replace);
    }
}

/// Import a portable patch file into a profile. The default merges: every
/// imported target's operations are appended to whatever the profile already
/// has. `replace` swaps the profile's whole patch map for the file's.
pub(crate) fn import_profile_patches(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
    replace: PatchMerge,
) -> Result<usize, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read patch file {}", path.display()))?;
    let document: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid patch file {}: {err}", path.display())))?;
    if document
        .get("patches")
        .and_then(serde_json::Value::as_object)
        .is_none()
    {
        return Err(AppError::Usage(format!(
            "patch file {} has no `patches` object",
            path.display()
        )));
    }
    return merge_patch_document(game_root, profile_name, &document, replace);
}

/// Merge an in-memory patch document (the portable shape) into a profile,
/// validating every operation exactly as the runner will read it. Returns the
/// number of targets merged.
pub(crate) fn merge_patch_document(
    game_root: &Path,
    profile_name: &str,
    document: &serde_json::Value,
    replace: PatchMerge,
) -> Result<usize, AppError>
{
    let replace = replace.is_replacing();
    let Some(raw) = document.get("patches").and_then(serde_json::Value::as_object) else {
        return Err(AppError::Usage(
            "patch document has no `patches` object".to_string(),
        ));
    };
    // Targets are normalized and contained exactly as `patch add` does it: a
    // backslashed target must be the same key clear/preview look up, and one
    // that leaves the game folder would fail every run. Spellings of one file
    // (slash direction, case) share one target, as in the profile.
    let mut normalized = serde_json::Map::new();
    for (target, operations) in raw
    {
        let key = profile_patch_key(&normalized, target);
        if key.is_empty()
        {
            return Err(AppError::Usage("patch target must not be empty".to_string()));
        }
        path_from_package_root(&key)?;
        let Some(operations) = operations.as_array() else {
            return Err(AppError::Usage(format!(
                "patch target `{target}` must be an array of operations"
            )));
        };
        let entry = normalized
            .entry(key)
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        if let Some(existing) = entry.as_array_mut()
        {
            existing.extend(operations.iter().cloned());
        }
    }
    let imported = &normalized;
    // Validate exactly as the runner will read them: the parser expects the
    // profile's `extra` map, whose `patches` key holds target → operations.
    let mut validation: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    validation.insert(
        "patches".to_string(),
        serde_json::Value::Object(imported.clone()),
    );
    parse_profile_patches(&validation)?;

    let mut profile = read_profile(game_root, profile_name)?;
    let patches = profile
        .extra
        .entry("patches".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = patches.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` patches must be an object"
        )));
    };
    if replace
    {
        *object = imported.clone();
    }
    else
    {
        for (target, operations) in imported
        {
            let key = profile_patch_key(object, target);
            let entry = object
                .entry(key)
                .or_insert_with(|| serde_json::Value::Array(Vec::new()));
            let Some(existing) = entry.as_array_mut() else {
                return Err(AppError::Usage(format!(
                    "patch target `{target}` must be an array of operations"
                )));
            };
            existing.extend(operations.as_array().into_iter().flatten().cloned());
        }
    }
    write_profile_json(game_root, &profile)?;
    return Ok(imported.len());
}
