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

/// What a profile's patches for one target would do to the current file,
/// computed in memory: no run, no write, no backup.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PatchPreview
{
    pub(crate) profile: String,
    pub(crate) target: String,
    pub(crate) file: String,
    /// False when the file is not on disk yet; a run would journal
    /// `patch_missing` and skip it.
    pub(crate) exists: bool,
    pub(crate) operations: usize,
    pub(crate) applied: usize,
    pub(crate) unmatched: Vec<String>,
    /// Lines the patched file would contain that the current file does not.
    pub(crate) added: Vec<LineAt>,
    /// Lines the current file has that the patched file would not.
    pub(crate) removed: Vec<LineAt>,
}

/// Apply the profile's patches for one target to the file's current content
/// and report the result. Same parser, patch engine and text decoding as a
/// run, so the preview cannot disagree with what a run would write.
pub(crate) fn preview_profile_patch(
    game_root: &Path,
    profile_name: &str,
    target: &str,
) -> Result<PatchPreview, AppError>
{
    let target = normalize_path(target);
    if target.is_empty()
    {
        return Err(AppError::Usage("patch target must not be empty".to_string()));
    }
    let relative = path_from_package_root(&target)?;
    let profile = read_profile(game_root, profile_name)?;
    let patches = parse_profile_patches(&profile.extra)?;
    let Some(operations) = patches.get(&target) else {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` has no patches for `{target}`"
        )));
    };
    let dest = game_root.join(&relative);
    let mut preview = PatchPreview {
        profile: profile_name.to_string(),
        target,
        file: dest.display().to_string(),
        exists: dest.is_file(),
        operations: operations.len(),
        applied: 0,
        unmatched: Vec::new(),
        added: Vec::new(),
        removed: Vec::new(),
    };
    if !preview.exists
    {
        return Ok(preview);
    }
    let bytes =
        fs::read(&dest).with_context(|| format!("read patch target {}", dest.display()))?;
    let (text, _) = decode_text_with_encoding(&bytes);
    let outcome = apply_line_patches(&text, operations);
    preview.applied = outcome.applied;
    preview.unmatched = outcome.unmatched;
    preview.added = lines_unique_to(&outcome.text, &text);
    preview.removed = lines_unique_to(&text, &outcome.text);
    return Ok(preview);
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

    #[test]
    fn patch_preview_applies_in_memory_without_writing()
    {
        let root = fixture("preview");
        fs::create_dir_all(root.join("data")).expect("create data dir");
        let target = root.join("data").join("settings.ini");
        let original = "[health]
max=100
armor=100
";
        fs::write(&target, original).expect("write target");
        add_profile_patch(AddProfilePatch {
            game_root: &root,
            profile_name: "stress",
            target: "data/settings.ini",
            operation: "set-key",
            match_text: None,
            line: None,
            key: Some("max"),
            value: Some("777"),
            section: Some("health"),
        })
        .expect("add patch");
        let preview =
            preview_profile_patch(&root, "stress", "data/settings.ini").expect("preview");
        assert!(preview.exists);
        assert_eq!(preview.operations, 1);
        assert_eq!(preview.applied, 1);
        assert!(
            preview.added.iter().any(|line| line.text.contains("max=777")),
            "preview shows the new value: {:?}",
            preview.added
        );
        assert!(
            preview.removed.iter().any(|line| line.text.contains("max=100")),
            "preview shows the overridden value: {:?}",
            preview.removed
        );
        // The preview never writes.
        assert_eq!(fs::read_to_string(&target).expect("read target"), original);
        // A target with no patches is a usage error.
        assert!(preview_profile_patch(&root, "stress", "data/other.ini").is_err());
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
