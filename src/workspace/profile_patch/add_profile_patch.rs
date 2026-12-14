//! Adding one validated line operation to a target in a profile's patch map.

use super::{Path, AppError, path_from_package_root, BTreeMap, parse_profile_patches, read_profile, profile_patch_key, write_profile_json};

pub(crate) struct AddProfilePatch<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile_name: &'a str,
    pub(crate) target: &'a str,
    pub(crate) operation: &'a str,
    pub(crate) match_text: Option<&'a str>,
    pub(crate) line: Option<&'a str>,
    /// Key operations: the key to set or remove.
    pub(crate) key: Option<&'a str>,
    /// `set-key`: the replacement value.
    pub(crate) value: Option<&'a str>,
    /// Key operations: restrict to one `[Section]`.
    pub(crate) section: Option<&'a str>,
}

/// Append one line operation to a target in the profile's patch map. The
/// operation and target are validated with the same parser the runner uses, so
/// a profile cannot be saved with a patch the run would reject.
pub(crate) fn add_profile_patch(request: AddProfilePatch<'_>) -> Result<(), AppError>
{
    let target = crate::reporting::normalize_game_file_path(request.target);
    if target.is_empty()
    {
        return Err(AppError::Usage("patch target must not be empty".to_string()));
    }
    let relative = path_from_package_root(&target)?;
    // A run skips a patch on the manager's own records, so it never applies.
    if crate::reporting::is_in_state_directory(&request.game_root.join(&relative), request.game_root)
    {
        return Err(AppError::Usage(format!(
            "patch target `{target}` is the manager's own state, which a run never patches"
        )));
    }
    let mut operation = serde_json::Map::new();
    operation.insert(
        "op".to_string(),
        serde_json::Value::String(request.operation.to_string()),
    );
    if let Some(match_text) = request.match_text
    {
        operation.insert(
            "match".to_string(),
            serde_json::Value::String(match_text.to_string()),
        );
    }
    if let Some(line) = request.line
    {
        operation.insert(
            "line".to_string(),
            serde_json::Value::String(line.to_string()),
        );
    }
    for (field, value) in [
        ("key", request.key),
        ("value", request.value),
        ("section", request.section),
    ]
    {
        if let Some(value) = value
        {
            operation.insert(field.to_string(), serde_json::Value::String(value.to_string()));
        }
    }
    let operation = serde_json::Value::Object(operation);
    let mut validation_extra: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    validation_extra.insert(
        "patches".to_string(),
        serde_json::json!({ target.clone(): [operation.clone()] }),
    );
    parse_profile_patches(&validation_extra)?;

    let mut profile = read_profile(request.game_root, request.profile_name)?;
    let patches = profile
        .extra
        .entry("patches".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = patches.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "profile `{}` patches must be an object",
            request.profile_name
        )));
    };
    let key = profile_patch_key(object, &target);
    let entry = object
        .entry(key)
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let Some(array) = entry.as_array_mut() else {
        return Err(AppError::Usage(format!(
            "patch target `{target}` must be an array of operations"
        )));
    };
    array.push(operation);
    write_profile_json(request.game_root, &profile)?;
    println!("patched `{target}` in profile `{}`", request.profile_name);
    return Ok(());
}
