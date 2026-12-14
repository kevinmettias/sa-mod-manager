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
    let target = crate::reporting::normalize_game_file_path(target);
    if target.is_empty()
    {
        return Err(AppError::Usage("patch target must not be empty".to_string()));
    }
    let config_identity = is_config_conflict_target(&target);
    let relative = path_from_package_root(&target)?;
    let profile = read_profile(game_root, profile_name)?;
    let operations = profile_patch_operations(&profile.extra, &target)?;
    if operations.is_empty()
    {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` has no patches for `{target}`"
        )));
    }
    let dest = game_root.join(&relative);
    // A run applies patches after it copies the mods: when a mod deploys this
    // file, its copy is what the run patches, not the file there now.
    let base = run_patch_base(game_root, profile_name, &dest);
    let mut preview = PatchPreview {
        profile: profile_name.to_string(),
        target,
        file: dest.display().to_string(),
        exists: base.is_file(),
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
        fs::read(&base).with_context(|| format!("read patch target {}", base.display()))?;
    let text = decode_text_with_encoding(&bytes).text;
    let outcome = apply_line_patches(&text, &operations);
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

/// The file a run patches at `dest`: the copy the winning mod deploys there,
/// or the file the game folder holds when no mod deploys one.
fn run_patch_base(game_root: &Path, profile_name: &str, dest: &Path) -> PathBuf
{
    let key = |path: &Path| path.to_string_lossy().replace('\\', "/").to_lowercase();
    let wanted = key(dest);
    return super::collect_run_plan(game_root, profile_name)
        .ok()
        .and_then(|plan| {
            plan.placements
                .into_iter()
                .rev()
                .find(|placement| key(&placement.destination) == wanted)
        })
        .map(|placement| placement.source)
        .unwrap_or_else(|| dest.to_path_buf());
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
    fn is_replacing(self) -> bool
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
fn remove_patch_target(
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
    let mut removed = 0;
    for key in spellings
    {
        if let Some(value) = object.remove(&key)
        {
            removed += value.as_array().map(Vec::len).unwrap_or(0);
        }
    }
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

    #[test]
    fn patches_can_be_added_listed_and_cleared()
    {
        let root = test_fixture("add-list-clear");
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
        .fixture("add patch");
        let listed = list_profile_patches(&root, "stress").fixture("list");
        assert_eq!(listed.len(), 1);
        let operations = listed["common/data/handling.dat"]
            .as_array()
            .fixture("operations");
        assert_eq!(operations.len(), 1);

        assert_eq!(
            clear_profile_patches(&root, "stress", Some("common/data/handling.dat"))
                .fixture("clear target"),
            1
        );
        assert!(list_profile_patches(&root, "stress").fixture("list").is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn invalid_operations_and_escaping_targets_are_refused()
    {
        let root = test_fixture("invalid");
        let outside = add_profile_patch(AddProfilePatch {
            game_root: &root,
            profile_name: "stress",
            target: "../outside.ini",
            operation: "append-line",
            match_text: None,
            line: Some("x"),
            key: None,
            value: None,
            section: None,
        });
        assert!(matches!(
            outside,
            Err(AppError::Usage(ref message)) if message.contains("unsafe source root")
        ));
        let unknown = add_profile_patch(AddProfilePatch {
            game_root: &root,
            profile_name: "stress",
            target: "config.ini",
            operation: "explode",
            match_text: Some("x"),
            line: Some("y"),
            key: None,
            value: None,
            section: None,
        });
        assert!(matches!(
            unknown,
            Err(AppError::Usage(ref message)) if message.contains("patch target")
        ));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_patch_aimed_at_the_managers_own_state_is_refused_when_set()
    {
        // A run skips a patch on the manager's own records, so one saved for
        // `.sa-mod-manager/...` (a profile, a mod's source) never applied.
        let root = test_fixture("state_target");
        let refused = add_profile_patch(AddProfilePatch {
            game_root: &root,
            profile_name: "stress",
            target: ".sa-mod-manager/profiles/stress.json",
            operation: "append-line",
            match_text: None,
            line: Some("x"),
            key: None,
            value: None,
            section: None,
        });
        assert!(refused.is_err(), "the manager's own state is no patch target");
        let listed = list_profile_patches(&root, "stress").fixture("list");
        assert!(listed.is_empty(), "nothing was stored: {listed:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn patch_preview_applies_in_memory_without_writing()
    {
        let root = test_fixture("preview");
        fs::create_dir_all(root.join("data")).fixture("create data dir");
        let target = root.join("data").join("settings.ini");
        let original = "[health]
max=100
armor=100
";
        fs::write(&target, original).fixture("write target");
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
        .fixture("add patch");
        let preview =
            preview_profile_patch(&root, "stress", "data/settings.ini").fixture("preview");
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
        assert_eq!(fs::read_to_string(&target).fixture("read target"), original);
        // A target with no patches is a usage error.
        assert!(preview_profile_patch(&root, "stress", "data/other.ini").is_err());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn patches_export_and_import_round_trip()
    {
        let root = test_fixture("patch-portable");
        create_profile(&root, "copy").fixture("create profile");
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
        .fixture("add patch");
        let file = root.join("patches.json");
        assert_eq!(
            export_profile_patches(&root, "stress", &file).fixture("export"),
            1
        );
        assert_eq!(
            import_profile_patches(&root, "copy", &file, PatchMerge::Merge).fixture("import"),
            1
        );
        let imported = list_profile_patches(&root, "copy").fixture("list");
        assert_eq!(
            imported["data/settings.ini"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );

        // The default merges (appends), and --replace swaps the map.
        import_profile_patches(&root, "copy", &file, PatchMerge::Merge).fixture("merge");
        let merged = list_profile_patches(&root, "copy").fixture("list");
        assert_eq!(
            merged["data/settings.ini"]
                .as_array()
                .map(Vec::len),
            Some(SAMPLE_PATCH_COUNT)
        );
        import_profile_patches(&root, "copy", &file, PatchMerge::Replace).fixture("replace");
        let replaced = list_profile_patches(&root, "copy").fixture("list");
        assert_eq!(
            replaced["data/settings.ini"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn merge_patch_document_validates_and_merges()
    {
        let root = test_fixture("merge-document");
        let document = serde_json::json!({
            "version": 1,
            "patches": {
                "data/x.ini": [{"op": "set-key", "key": "a", "value": "1"}]
            }
        });
        assert_eq!(
            merge_patch_document(&root, "stress", &document, PatchMerge::Merge).fixture("merge"),
            1
        );
        let listed = list_profile_patches(&root, "stress").fixture("list");
        assert_eq!(listed["data/x.ini"].as_array().map(Vec::len), Some(1));

        // An invalid operation is refused and writes nothing.
        let bad = serde_json::json!({
            "patches": {"data/x.ini": [{"op": "explode"}]}
        });
        assert!(merge_patch_document(&root, "stress", &bad, PatchMerge::Merge).is_err());
        let listed = list_profile_patches(&root, "stress").fixture("list");
        assert_eq!(listed["data/x.ini"].as_array().map(Vec::len), Some(1));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn imported_patch_targets_are_validated_and_normalized_like_added_ones()
    {
        // `patch add` normalizes a target and refuses one that leaves the
        // game folder; import did neither. `../x.ini` was stored and then
        // failed every run; `data\x.ini` became a second key that clear and
        // preview (which look up `data/x.ini`) could not find.
        let root = test_fixture("merge-targets");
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
        merge_patch_document(&root, "stress", &backslashed, PatchMerge::Merge).fixture("merge");
        let listed = list_profile_patches(&root, "stress").fixture("list");
        let targets: Vec<&String> = listed.keys().collect();
        assert_eq!(targets, vec!["data/x.ini"], "one normalized target");
        assert_eq!(listed["data/x.ini"].as_array().map(Vec::len), Some(SAMPLE_PATCH_COUNT));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    #[test]
    fn edits_to_one_file_under_two_spellings_share_one_ordered_list()
    {
        // Patch targets were keyed by their exact spelling. `Data/Settings.ini`
        // and `data/settings.ini` name one file in every game here but became
        // two keys, so a run patched the file once per key in key order
        // (upper case first) rather than in the order the edits were added,
        // and preview and clear saw only the spelling they were given.
        let root = test_fixture("spellings");
        fs::create_dir_all(root.join("data")).fixture("create data dir");
        fs::write(root.join("data").join("settings.ini"), "max=100\n").fixture("write target");
        for (target, match_text, line) in edits_to_one_file_under_two_spellings_share_one_ordered_list_cases()
        {
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "stress",
                target,
                operation: "replace-line",
                match_text: Some(match_text),
                line: Some(line),
                key: None,
                value: None,
                section: None,
            })
            .fixture("add patch");
        }
        let listed = list_profile_patches(&root, "stress").fixture("list");
        assert_eq!(listed.keys().collect::<Vec<_>>(), vec!["data/settings.ini"], "one target for one file");

        let preview = preview_profile_patch(&root, "stress", "DATA/settings.ini").fixture("preview");
        assert_eq!((preview.operations, preview.applied), (SAMPLE_PATCH_COUNT, SAMPLE_PATCH_COUNT));
        assert!(preview.added.iter().any(|line| line.text == "max=300"), "{:?}", preview.added);

        let imported = serde_json::json!({
            "patches": {"DATA/SETTINGS.INI": [{"op": "append-line", "line": "min=1"}]}
        });
        merge_patch_document(&root, "stress", &imported, PatchMerge::Merge).fixture("merge");
        let listed = list_profile_patches(&root, "stress").fixture("list");
        assert_eq!(listed.keys().collect::<Vec<_>>(), vec!["data/settings.ini"], "an import joins the same file");
        assert_eq!(
            clear_profile_patches(&root, "stress", Some("Data/SETTINGS.ini")).fixture("clear"),
            SAMPLE_PATCH_COUNT + 1
        );
        assert!(list_profile_patches(&root, "stress").fixture("list").is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }



    /// Cases for `edits_to_one_file_under_two_spellings_share_one_ordered_list`, declared apart from the logic that reads them.
    fn edits_to_one_file_under_two_spellings_share_one_ordered_list_cases() -> Vec<(&'static str, &'static str, &'static str)>
    {
        return vec![ ("data/settings.ini", "max=100", "max=200"), ("Data\\Settings.ini", "max=200", "max=300"),];
    }
    #[test]
    fn a_target_typed_from_the_game_folder_is_the_same_file()
    {
        // `./data/settings.ini` names the file `data/settings.ini` does, and a
        // run patches it as one. The profile kept it as a second target, so
        // its edits ran first (`.` sorts before letters) whatever order they
        // were added in, and preview and clear under one spelling missed the
        // edits filed under the other.
        let root = test_fixture("dot-prefix");
        fs::create_dir_all(root.join("data")).fixture("create data dir");
        fs::write(root.join("data").join("settings.ini"), "max=100\n").fixture("write target");
        for (target, match_text, line) in a_target_typed_from_the_game_folder_is_the_same_file_cases()
        {
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "stress",
                target,
                operation: "replace-line",
                match_text: Some(match_text),
                line: Some(line),
                key: None,
                value: None,
                section: None,
            })
            .fixture("add patch");
        }

        let listed = list_profile_patches(&root, "stress").fixture("list");
        assert_eq!(listed.keys().collect::<Vec<_>>(), vec!["data/settings.ini"], "one target for one file");
        let preview = preview_profile_patch(&root, "stress", "./data/settings.ini").fixture("preview");
        assert_eq!((preview.operations, preview.applied), (SAMPLE_PATCH_COUNT, SAMPLE_PATCH_COUNT));
        assert!(preview.added.iter().any(|line| line.text == "max=300"), "{:?}", preview.added);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_target_typed_from_the_game_folder_is_the_same_file`, declared apart from the logic that reads them.
    fn a_target_typed_from_the_game_folder_is_the_same_file_cases() -> Vec<(&'static str, &'static str, &'static str)>
    {
        return vec![ ("data/settings.ini", "max=100", "max=200"), ("./data/settings.ini", "max=200", "max=300"),];
    }
    fn test_fixture(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-patch-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        create_profile(&root, "stress").fixture("create profile");
        return root;
    }
}
#[cfg(test)]
mod run_base_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    /// Each patch the fixture adds, with its optional match and set fields.
    type PatchCase<'a> = (
        &'a str,
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
    );
    const SAMPLE_PATCH_CASES: [PatchCase<'static>; 2] = [
        ("data/settings.ini", "replace-line", Some("max=200"), Some("max=300"), None, None),
        ("data/new.ini", "set-key", None, None, Some("a"), Some("2")),
    ];

    #[test]
    fn a_patch_previews_against_the_file_the_run_patches()
    {
        // A run applies a profile's patches after it copies the mods, so the
        // copy a mod ships is what the run patches. The preview read the file
        // in the game folder instead: it reported a patch that matches the
        // mod's copy as matching nothing, and one whose target only a mod
        // provides as missing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-patch-run-base-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("settings.ini"), "max=100\n").fixture("write vanilla settings");
        ensure_state(&root).fixture("create state");
        create_profile(&root, "p").fixture("create profile");
        let payload = root.join("sources").join("m").join("payload").join("data");
        fs::create_dir_all(&payload).fixture("create payload");
        fs::write(payload.join("settings.ini"), "max=200\n").fixture("write the mod's settings");
        fs::write(payload.join("new.ini"), "[main]\na=1\n").fixture("write the mod's new file");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        let mod_json = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": root.join("sources").join("m").display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "payload", "target": ".", "kind": "direct-managed", "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write mod.json");
        add_mod_to_profile_json(&root, "p", &config).fixture("add the mod");
        for (target, operation, match_text, line, key, value) in SAMPLE_PATCH_CASES
        {
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "p",
                target,
                operation,
                match_text,
                line,
                key,
                value,
                section: None,
            })
            .fixture("add patch");
        }

        let settings = preview_profile_patch(&root, "p", "data/settings.ini").fixture("preview settings");
        let added = preview_profile_patch(&root, "p", "data/new.ini").fixture("preview the mod's file");

        assert_eq!(settings.applied, 1, "the mod's copy is what the run patches: {:?}", settings.unmatched);
        assert!(settings.added.iter().any(|line| line.text == "max=300"), "{:?}", settings.added);
        assert!(added.exists, "a mod provides the file the run patches");
        assert_eq!(added.applied, 1, "{:?}", added.unmatched);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    #[test]
    fn edits_to_one_file_in_two_unicode_cases_share_one_list()
    {
        // NTFS folds case beyond ASCII, so `ДАННЫЕ/x.ini` and `данные/x.ini`
        // are one file. Patch targets were compared ASCII-only: the edits
        // became two lists, a run patched the file once per list in key order
        // rather than in the order the edits were added, and clearing one
        // spelling left the other's edits in place.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-patch-unicode-target-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("данные")).fixture("create data dir");
        fs::write(root.join("данные").join("x.ini"), "max=100\n").fixture("write target");
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create profiles");
        crate::workspace::write_profile_json(&root, &ProfileJson { name: "p".to_string(), ..Default::default() })
            .fixture("write profile");
        for (target, match_text, line) in edits_to_one_file_in_two_unicode_cases_share_one_list_cases()
        {
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "p",
                target,
                operation: "replace-line",
                match_text: Some(match_text),
                line: Some(line),
                key: None,
                value: None,
                section: None,
            })
            .fixture("add patch");
        }

        let listed = list_profile_patches(&root, "p").fixture("list");

        assert_eq!(listed.keys().collect::<Vec<_>>(), vec!["данные/x.ini"], "one target for one file");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `edits_to_one_file_in_two_unicode_cases_share_one_list`, declared apart from the logic that reads them.
    fn edits_to_one_file_in_two_unicode_cases_share_one_list_cases() -> Vec<(&'static str, &'static str, &'static str)>
    {
        return vec![("данные/x.ini", "max=100", "max=200"), ("ДАННЫЕ/x.ini", "max=200", "max=300")];
    }
}
