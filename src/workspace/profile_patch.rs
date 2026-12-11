use crate::prelude::*;

/// Fixture values: the profile patch under judgment is what this names.
#[cfg(test)]
const SAMPLE_PATCH_COUNT: usize = 2;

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
    let config_identity = is_config_conflict_target(&target);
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
    let text = decode_text_with_encoding(&bytes).text;
    let outcome = apply_line_patches(&text, operations);
    preview.applied = outcome.applied;
    preview.unmatched = outcome.unmatched;
    // A sectioned config counts each section's setting separately, matching
    // the conflict diff; a token table or loose text keeps whole-line identity.
    if config_identity
    {
        preview.added = config_lines_unique_to(&outcome.text, &text);
        preview.removed = config_lines_unique_to(&text, &outcome.text);
    }
    else
    {
        preview.added = lines_unique_to(&outcome.text, &text);
        preview.removed = lines_unique_to(&text, &outcome.text);
    }
    return Ok(preview);
}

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
    fn replaces(self) -> bool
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
    let replace = replace.replaces();
    let Some(raw) = document.get("patches").and_then(serde_json::Value::as_object) else {
        return Err(AppError::Usage(
            "patch document has no `patches` object".to_string(),
        ));
    };
    // Targets are normalized and contained exactly as `patch add` does it: a
    // backslashed target must be the same key clear/preview look up, and one
    // that leaves the game folder would fail every run. Targets that
    // normalize to the same path keep their operations in document order.
    let mut normalized = serde_json::Map::new();
    for (target, operations) in raw
    {
        let key = normalize_path(target);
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
            let entry = object
                .entry(target.clone())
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

/// Remove one target's patch list and report how many operations it held.
fn remove_patch_target(
    patches: &mut serde_json::Value,
    profile_name: &str,
    target: &str,
) -> Result<usize, AppError>
{
    let target = normalize_path(target);
    let Some(object) = patches.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` patches must be an object"
        )));
    };
    let Some(value) = object.remove(&target) else {
        return Ok(0);
    };
    return Ok(value.as_array().map(Vec::len).unwrap_or(0));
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

    #[test]
    fn patches_export_and_import_round_trip()
    {
        let root = fixture("patch-portable");
        create_profile(&root, "copy").expect("create profile");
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
        let file = root.join("patches.json");
        assert_eq!(
            export_profile_patches(&root, "stress", &file).expect("export"),
            1
        );
        assert_eq!(
            import_profile_patches(&root, "copy", &file, PatchMerge::Merge).expect("import"),
            1
        );
        let imported = list_profile_patches(&root, "copy").expect("list");
        assert_eq!(
            imported["data/settings.ini"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );

        // The default merges (appends), and --replace swaps the map.
        import_profile_patches(&root, "copy", &file, PatchMerge::Merge).expect("merge");
        let merged = list_profile_patches(&root, "copy").expect("list");
        assert_eq!(
            merged["data/settings.ini"]
                .as_array()
                .map(Vec::len),
            Some(SAMPLE_PATCH_COUNT)
        );
        import_profile_patches(&root, "copy", &file, PatchMerge::Replace).expect("replace");
        let replaced = list_profile_patches(&root, "copy").expect("list");
        assert_eq!(
            replaced["data/settings.ini"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn merge_patch_document_validates_and_merges()
    {
        let root = fixture("merge-document");
        let document = serde_json::json!({
            "version": 1,
            "patches": {
                "data/x.ini": [{"op": "set-key", "key": "a", "value": "1"}]
            }
        });
        assert_eq!(
            merge_patch_document(&root, "stress", &document, PatchMerge::Merge).expect("merge"),
            1
        );
        let listed = list_profile_patches(&root, "stress").expect("list");
        assert_eq!(listed["data/x.ini"].as_array().map(Vec::len), Some(1));

        // An invalid operation is refused and writes nothing.
        let bad = serde_json::json!({
            "patches": {"data/x.ini": [{"op": "explode"}]}
        });
        assert!(merge_patch_document(&root, "stress", &bad, PatchMerge::Merge).is_err());
        let listed = list_profile_patches(&root, "stress").expect("list");
        assert_eq!(listed["data/x.ini"].as_array().map(Vec::len), Some(1));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn imported_patch_targets_are_validated_and_normalized_like_added_ones()
    {
        // `patch add` normalizes a target and refuses one that leaves the
        // game folder; import did neither. `../x.ini` was stored and then
        // failed every run; `data\x.ini` became a second key that clear and
        // preview (which look up `data/x.ini`) could not find.
        let root = fixture("merge-targets");
        let escaping = serde_json::json!({
            "patches": {"../x.ini": [{"op": "set-key", "key": "a", "value": "1"}]}
        });
        assert!(
            merge_patch_document(&root, "stress", &escaping, PatchMerge::Merge).is_err(),
            "a target outside the game folder is refused"
        );

        let backslashed = serde_json::json!({
            "patches": {
                "data\\x.ini": [{"op": "set-key", "key": "a", "value": "1"}],
                "data/x.ini": [{"op": "set-key", "key": "b", "value": "2"}]
            }
        });
        merge_patch_document(&root, "stress", &backslashed, PatchMerge::Merge).expect("merge");
        let listed = list_profile_patches(&root, "stress").expect("list");
        let targets: Vec<&String> = listed.keys().collect();
        assert_eq!(targets, vec!["data/x.ini"], "one normalized target");
        assert_eq!(listed["data/x.ini"].as_array().map(Vec::len), Some(SAMPLE_PATCH_COUNT));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
