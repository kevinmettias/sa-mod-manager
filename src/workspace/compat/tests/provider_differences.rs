//! Tests for comparing providers' copies of a conflicting file and the patch documents built from the differences.

use super::*;

#[test]
fn a_games_text_data_files_are_compared_by_line()
{
    let root = crate::test_support::test_fixture_root("declared-text-data");
    let game = crate::test_support::StubGame {
        id: "crate-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[("compatibility", "[content]\ntext_data_extensions = [\"crd\"]\n")],
    };
    game.write(&root);
    assert!(!is_config_conflict_target("data/depots.crd"));
    let loaded = crate::test_support::AddedPackages::load(&root);
    assert!(is_config_conflict_target("data/Depots.CRD"));
    drop(loaded);
    assert!(is_config_conflict_target("data/maps/LA.ide"));
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn provider_differences_report_the_lines_each_copy_sets()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-conflict-diff-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let old_root = root.join("old");
    let new_root = root.join("new");
    fs::create_dir_all(&old_root).expect("create fixture");
    fs::create_dir_all(&new_root).expect("create fixture");
    fs::write(
        old_root.join("alsoft.ini"),
        "# old copy\nformat=int16\n[general]\nshared=1\n",
    )
    .expect("write fixture");
    fs::write(
        new_root.join("alsoft.ini"),
        "# new copy\nformat=float32\n[general]\nshared=1\n",
    )
    .expect("write fixture");
    let root_json = || ModInstallRootJson {
        source: ".".to_string(),
        target: ".".to_string(),
        kind: "direct_managed".to_string(),
        enabled: true,
        optional: false,
    };
    let mods = vec![
        IndexedMod {
            id: "old".to_string(),
            skip_files: Vec::new(),
            source_root: old_root,
            roots: vec![root_json()],
        },
        IndexedMod {
            id: "new".to_string(),
            skip_files: Vec::new(),
            source_root: new_root,
            roots: vec![root_json()],
        },
    ];
    let differences = provider_differences(
        &mods,
        "alsoft.ini",
        &["old".to_string(), "new".to_string()],
        "new",
    );

    assert_eq!(differences.len(), SAMPLE_FILE_COUNT);
    let winner = differences.first().fixture("the winner's entry");
    assert_eq!(winner.role, "winner");
    assert_eq!(winner.mod_id, "new");
    let loser = differences.get(1).fixture("the loser's entry");
    assert_eq!(loser.mod_id, "old");
    assert_eq!(loser.comparison, "text");
    assert!(
        loser
            .winner_lines
            .iter()
            .any(|line| line.text == "format=float32")
    );
    assert!(
        loser
            .loser_lines
            .iter()
            .any(|line| line.text == "format=int16")
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn byte_identical_copies_are_classified_as_identical()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-conflict-same-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let old_root = root.join("old");
    let new_root = root.join("new");
    fs::create_dir_all(&old_root).fixture("create fixture");
    fs::create_dir_all(&new_root).fixture("create fixture");
    let contents = "# shared copy\nformat=int16\n[general]\nshared=1\n";
    fs::write(old_root.join("alsoft.ini"), contents).fixture("write fixture");
    fs::write(new_root.join("alsoft.ini"), contents).fixture("write fixture");
    let root_json = || ModInstallRootJson {
        source: ".".to_string(),
        target: ".".to_string(),
        kind: "direct_managed".to_string(),
        enabled: true,
        optional: false,
    };
    let mods = vec![
        IndexedMod {
            id: "old".to_string(),
            skip_files: Vec::new(),
            source_root: old_root,
            roots: vec![root_json()],
        },
        IndexedMod {
            id: "new".to_string(),
            skip_files: Vec::new(),
            source_root: new_root.clone(),
            roots: vec![root_json()],
        },
    ];
    let differences = provider_differences(
        &mods,
        "alsoft.ini",
        &["old".to_string(), "new".to_string()],
        "new",
    );

    assert_eq!(differences.len(), SAMPLE_FILE_COUNT);
    let loser = differences.get(1).fixture("the loser's entry");
    assert_eq!(loser.comparison, "identical");
    assert!(loser.winner_lines.is_empty());
    assert!(loser.loser_lines.is_empty());
    assert!(is_all_copies_identical(&differences));

    // One differing copy makes the target a real line-level conflict.
    fs::write(new_root.join("alsoft.ini"), "# changed\nformat=float32\n").fixture("write");
    let changed = provider_differences(
        &mods,
        "alsoft.ini",
        &["old".to_string(), "new".to_string()],
        "new",
    );
    assert_eq!(changed.get(1).fixture("the loser's entry").comparison, "text");
    assert!(!is_all_copies_identical(&changed));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn binary_copies_are_compared_for_identity()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-conflict-binary-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let old_root = root.join("old");
    let new_root = root.join("new");
    fs::create_dir_all(&old_root).expect("create fixture");
    fs::create_dir_all(&new_root).expect("create fixture");
    fs::write(old_root.join("probe.asi"), b"abcdef").expect("write fixture");
    fs::write(new_root.join("probe.asi"), b"abcdef").expect("write fixture");
    fs::write(old_root.join("other.asi"), b"abcdea").expect("write fixture");
    fs::write(new_root.join("other.asi"), b"abcdez").expect("write fixture");
    let root_json = || ModInstallRootJson {
        source: ".".to_string(),
        target: ".".to_string(),
        kind: "direct_managed".to_string(),
        enabled: true,
        optional: false,
    };
    let mods = vec![
        IndexedMod {
            id: "old".to_string(),
            skip_files: Vec::new(),
            source_root: old_root,
            roots: vec![root_json()],
        },
        IndexedMod {
            id: "new".to_string(),
            skip_files: Vec::new(),
            source_root: new_root,
            roots: vec![root_json()],
        },
    ];
    let providers = ["old".to_string(), "new".to_string()];

    let same = provider_differences(&mods, "probe.asi", &providers, "new");
    assert_eq!(same.get(1).fixture("the loser's entry").comparison, "identical");
    assert!(is_all_copies_identical(&same));

    let differing = provider_differences(&mods, "other.asi", &providers, "new");
    assert_eq!(differing.get(1).fixture("the loser's entry").comparison, "binary");
    assert!(!is_all_copies_identical(&differing));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_lone_reference_is_not_an_identical_conflict()
{
    let reference = ProviderDifference {
        mod_id: "only".to_string(),
        role: "winner".to_string(),
        source: None,
        comparison: "reference".to_string(),
        winner_lines: Vec::new(),
        loser_lines: Vec::new(),
    };
    assert!(!is_all_copies_identical(&[reference]));
    assert!(!is_all_copies_identical(&[]));
}

#[test]
fn patch_template_keeps_the_losing_providers_values()
{
    let differences = vec![
        ProviderDifference {
            mod_id: "winner".to_string(),
            role: "winner".to_string(),
            source: None,
            comparison: "text".to_string(),
            winner_lines: Vec::new(),
            loser_lines: Vec::new(),
        },
        ProviderDifference {
            mod_id: "loser".to_string(),
            role: "loser".to_string(),
            source: None,
            comparison: "text".to_string(),
            winner_lines: vec![
                LineAt {
                    line: SAMPLE_FIRST_MATCHING_LINE,
                    text: "APC 13000 4.5".to_string(),
                    section: None,
                    ambiguous_key: false,
                },
                LineAt {
                    line: SAMPLE_NEXT_MATCHING_LINE,
                    text: "Volume=0.5".to_string(),
                    section: Some("Handling".to_string()),
                    ambiguous_key: false,
                },
            ],
            loser_lines: vec![
                LineAt {
                    line: SAMPLE_FIRST_MATCHING_LINE,
                    text: "APC 13000 2.5".to_string(),
                    section: None,
                    ambiguous_key: false,
                },
                LineAt {
                    line: SAMPLE_NEXT_MATCHING_LINE,
                    text: "Volume=0.8".to_string(),
                    section: Some("Handling".to_string()),
                    ambiguous_key: false,
                },
            ],
        },
    ];
    let document = patch_template_for_target("data/x.dat", &differences);
    let operations = document
        .get("patches")
        .and_then(|patches| patches.get("data/x.dat"))
        .and_then(serde_json::Value::as_array)
        .fixture("operations array");
    assert_eq!(operations.len(), SAMPLE_FILE_COUNT);
    assert!(operations.iter().any(|operation| {
        operation["key"] == "APC" && operation["value"] == "13000 2.5"
    }));
    assert!(operations.iter().any(|operation| {
        operation["key"] == "Volume" && operation["value"] == "0.8"
    }));
    assert!(
        operations.iter().any(|operation| {
            operation["key"] == "Volume" && operation["section"] == "Handling"
        }),
        "a sectioned setting keeps its section so the patch cannot rewrite every copy: {operations:?}"
    );
    assert!(operations
        .iter()
        .all(|operation| operation["op"] == "set-key"));
}

fn difference_text(mod_id: &str, role: &str) -> ProviderDifference
{
    return ProviderDifference {
        mod_id: mod_id.to_string(),
        role: role.to_string(),
        source: None,
        comparison: "text".to_string(),
        winner_lines: Vec::new(),
        loser_lines: Vec::new(),
    };
}

#[test]
fn losing_differences_are_the_requested_mods_loser_entries()
{
    let explanation = Explanation {
        query: "settings.ini".to_string(),
        profile: "p".to_string(),
        external_matches: Vec::new(),
        cross_kind: Vec::new(),
        bootstrap_matches: Vec::new(),
        modloader_conflicts: Vec::new(),
        modloader_ignored: Vec::new(),
        matches: vec![ExplainedTarget {
            target: "modloader/shared/settings.ini".to_string(),
            category: "Config".to_string(),
            providers: Vec::new(),
            winner: "b".to_string(),
            winner_override: None,
            protected: None,
            documentation: false,
            mergeable: false,
            differences: vec![
                difference_text("b", "winner"),
                difference_text("a", "loser"),
                difference_text("c", "loser"),
            ],
        }],
    };
    let differences = losing_differences_for_mod(
        &explanation,
        "a",
        "MODLOADER/SHARED/SETTINGS.INI",
    );
    assert_eq!(differences.len(), 1);
    assert_eq!(differences.first().fixture("one losing entry").mod_id, "a");
    let winner_differences =
        losing_differences_for_mod(&explanation, "b", "modloader/shared/settings.ini");
    assert!(winner_differences.is_empty(), "the winner is not a loser");
}

#[test]
fn a_single_value_patch_is_a_valid_set_key_document()
{
    let document = single_value_patch_document(
        "modloader/shared/settings.ini",
        "quality",
        "2",
        Some("GENERAL"),
    );
    let extra: BTreeMap<String, serde_json::Value> = document
        .as_object()
        .map(|object| {
            object
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default();
    let patches = parse_profile_patches(&extra).fixture("parses as profile patches");
    assert!(patches.contains_key("modloader/shared/settings.ini"));
    let operation = document
        .get("patches")
        .and_then(|patches| patches.get("modloader/shared/settings.ini"))
        .and_then(|operations| operations.get(0))
        .fixture("the patch operation");
    assert_eq!(operation["op"], "set-key");
    assert_eq!(operation["key"], "quality");
    assert_eq!(operation["value"], "2");
    assert_eq!(
        operation["section"], "GENERAL",
        "a sectioned line keeps its section in the patch"
    );
}
