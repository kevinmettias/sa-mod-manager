use crate::prelude::*;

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
    let target = normalize_path(request.target);
    if target.is_empty()
    {
        return Err(AppError::Usage("patch target must not be empty".to_string()));
    }
    path_from_package_root(&target)?;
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
    let entry = object
        .entry(target.clone())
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
        Some(target) => {
            let target = normalize_path(target);
            let Some(object) = patches.as_object_mut() else {
                return Err(AppError::Usage(format!(
                    "profile `{profile_name}` patches must be an object"
                )));
            };
            let Some(value) = object.remove(&target) else {
                return Ok(0);
            };
            value.as_array().map(Vec::len).unwrap_or(0)
        }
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

fn read_profile(game_root: &Path, profile_name: &str) -> Result<ProfileJson, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    return read_profile_json(&path);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn fixture(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-patch-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root).join("profiles")).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        create_profile(&root, "stress").expect("create profile");
        return root;
    }

    #[test]
    fn patches_can_be_added_listed_and_cleared()
    {
        let root = fixture("add-list-clear");
        add_profile_patch(AddProfilePatch {
            game_root: &root,
            profile_name: "stress",
            target: "common/data/handling.dat",
            operation: "replace-line",
            match_text: Some("APC"),
            line: Some("APC 9"),
            key: None,
            value: None,
            section: None,
        })
        .expect("add patch");
        let listed = list_profile_patches(&root, "stress").expect("list");
        assert_eq!(listed.len(), 1);
        let operations = listed["common/data/handling.dat"]
            .as_array()
            .expect("operations");
        assert_eq!(operations.len(), 1);

        assert_eq!(
            clear_profile_patches(&root, "stress", Some("common/data/handling.dat"))
                .expect("clear target"),
            1
        );
        assert!(list_profile_patches(&root, "stress").expect("list").is_empty());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn invalid_operations_and_escaping_targets_are_refused()
    {
        let root = fixture("invalid");
        assert!(
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "stress",
                target: "../outside.ini",
                operation: "append-line",
                match_text: None,
                line: Some("x"),
                key: None,
                value: None,
                section: None,
            })
            .is_err()
        );
        assert!(
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "stress",
                target: "config.ini",
                operation: "explode",
                match_text: Some("x"),
                line: Some("y"),
                key: None,
                value: None,
                section: None,
            })
            .is_err()
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
