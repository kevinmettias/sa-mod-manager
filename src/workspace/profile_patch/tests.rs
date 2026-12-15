use super::*;

/// Fixture values: the profile patch under judgment is what this names.
#[cfg(test)]
const SAMPLE_PATCH_COUNT: usize = 2;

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
    let operations = listed
        .get("common/data/handling.dat")
        .and_then(serde_json::Value::as_array)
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
        imported
            .get("data/settings.ini")
            .and_then(serde_json::Value::as_array)
            .map(Vec::len),
        Some(1)
    );

    // The default merges (appends), and --replace swaps the map.
    import_profile_patches(&root, "copy", &file, PatchMerge::Merge).fixture("merge");
    let merged = list_profile_patches(&root, "copy").fixture("list");
    assert_eq!(
        merged
            .get("data/settings.ini")
            .and_then(serde_json::Value::as_array)
            .map(Vec::len),
        Some(SAMPLE_PATCH_COUNT)
    );
    import_profile_patches(&root, "copy", &file, PatchMerge::Replace).fixture("replace");
    let replaced = list_profile_patches(&root, "copy").fixture("list");
    assert_eq!(
        replaced
            .get("data/settings.ini")
            .and_then(serde_json::Value::as_array)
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
    assert_eq!(listed.get("data/x.ini").and_then(serde_json::Value::as_array).map(Vec::len), Some(1));

    // An invalid operation is refused and writes nothing.
    let bad = serde_json::json!({
        "patches": {"data/x.ini": [{"op": "explode"}]}
    });
    assert!(merge_patch_document(&root, "stress", &bad, PatchMerge::Merge).is_err());
    let listed = list_profile_patches(&root, "stress").fixture("list");
    assert_eq!(listed.get("data/x.ini").and_then(serde_json::Value::as_array).map(Vec::len), Some(1));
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
    assert_eq!(
        listed.get("data/x.ini").and_then(serde_json::Value::as_array).map(Vec::len),
        Some(SAMPLE_PATCH_COUNT)
    );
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
