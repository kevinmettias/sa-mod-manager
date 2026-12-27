//! An exported bundle re-imports as the same profile: its configs, separators, file name and every deployed entry.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn bundle_round_trips_profile_and_mod_config()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-profile-bundle-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("probe").join("source");
    fs::create_dir_all(&source).fixture("create fixture");
    fs::write(
        state.join("library").join("probe").join("import.json"),
        r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:bundle"}"#,
    )
    .fixture("write import identity");
    fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
    fs::write(
        state.join("mods").join("probe").join("mod.json"),
        format!(
            r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"CLEO","kind":"cleo"}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = ProfileJson {
        name: "portable".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "probe".to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: state.join("mods").join("probe").join("mod.json"),
        root_overrides: BTreeMap::new(),
    });
    profile.extra.insert(
        "skip_files".to_string(),
        serde_json::json!(["skip.cs"]),
    );
    write_profile_json(&root, &profile).fixture("write profile");
    write_separators(
        &state,
        "portable",
        &[Separator {
            id: "sep-1".to_string(),
            name: "Visuals".to_string(),
            position: 0,
        }],
    )
    .fixture("write separators");

    let export = export_profile_bundle(&root, "portable", None).fixture("export");
    assert_eq!(export.mods, 1);
    fs::remove_file(state.join("profiles").join("portable.json")).fixture("remove profile");
    fs::remove_file(state.join("mods").join("probe").join("mod.json"))
        .fixture("remove config");

    let import = import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("restored"),
    force: false,
    activate: false,
})
    .fixture("import");
    assert_eq!(import.profile, "restored");
    assert_eq!(import.imported_mods, 1);
    assert!(
        import.content_mismatches.is_empty(),
        "the matching local source is recognized"
    );
    let read = load_profile_for_edit(&root, "restored").fixture("read profile");
    assert_eq!(read.mods.len(), 1);
    let separators = read_separators(&state, "restored");
    let [separator] = separators.as_slice() else {
        panic!("the separator travels with the bundle, got {}", separators.len());
    };
    assert_eq!(separator.name, "Visuals");
    assert_eq!(
        read.extra
            .get("skip_files")
            .and_then(serde_json::Value::as_array)
            .map(Vec::len),
        Some(1)
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_bundle_is_named_by_the_profile_it_was_exported_from()
{
    // A profile is identified by its file. One copied in Explorer keeps
    // the original's name inside, and the bundle carried that name, so
    // importing the copy's bundle collided with, or with --force
    // overwrote, the original profile.
    let root = bundle_root("named-by-file");
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("create profiles");
    for file in a_bundle_is_named_by_the_profile_it_was_exported_from_cases()
    {
        fs::write(profiles.join(file), r#"{"version":1,"name":"original","mods":[]}"#)
            .fixture("write profile");
    }
    let export = export_profile_bundle(&root, "copy", None).fixture("export");
    fs::remove_file(profiles.join("copy.json")).fixture("remove the copy");

    let import = import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: None,
    force: false,
    activate: false,
})
        .fixture("the copy imports as itself");

    assert_eq!(import.profile, "copy");
    assert_eq!(
        fs::read_to_string(profiles.join("original.json")).fixture("read original"),
        r#"{"version":1,"name":"original","mods":[]}"#,
        "the original is untouched"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `a_bundle_is_named_by_the_profile_it_was_exported_from`, declared apart from the logic that reads them.
pub(super) fn a_bundle_is_named_by_the_profile_it_was_exported_from_cases() -> Vec<&'static str>
{
    return vec!["original.json", "copy.json"];
}

#[test]
fn a_bundle_keeps_every_entry_the_profile_deploys()
{
    // The profile reader gives an entry without `config` its default
    // mods/<id>/mod.json and the run deploys an entry whose id differs in
    // case from its config's. The bundle dropped both, and an update
    // rollback restores the profile through a bundle, so it deleted them.
    let root = bundle_root("entries");
    let state = state_directory(&root);
    for id in a_bundle_keeps_every_entry_the_profile_deploys_cases()
    {
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &config,
            format!(r#"{{"version":1,"id":"{id}","package":"x","enabled":true,"install_roots":[]}}"#),
        )
        .fixture("write config");
    }
    fs::create_dir_all(state.join("profiles")).fixture("create profiles");
    fs::write(
        state.join("profiles").join("portable.json"),
        serde_json::json!({
            "version": 1,
            "name": "portable",
            "mods": [
                {"id": "probe", "enabled": true, "load_order": 0},
                {
                    "id": "SkyGfx",
                    "enabled": true,
                    "load_order": 1,
                    "config": state.join("mods").join("skygfx").join("mod.json"),
                },
            ],
        })
        .to_string(),
    )
    .fixture("write profile");

    let export = export_profile_bundle(&root, "portable", None).fixture("export");
    import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("restored"),
    force: false,
    activate: false,
})
        .fixture("import");

    let restored = load_profile_for_edit(&root, "restored").fixture("read profile");
    let mut ids: Vec<String> = restored.mods.iter().map(|entry| entry.id.to_ascii_lowercase()).collect();
    ids.sort();
    assert_eq!(ids, vec!["probe".to_string(), "skygfx".to_string()]);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `a_bundle_keeps_every_entry_the_profile_deploys`, declared apart from the logic that reads them.
pub(super) fn a_bundle_keeps_every_entry_the_profile_deploys_cases() -> Vec<&'static str>
{
    return vec!["probe", "skygfx"];
}

#[test]
fn profile_bundle_refuses_duplicate_mod_ids()
{
    let root = bundle_root("duplicate-mods");
    fs::create_dir_all(&root).fixture("create fixture");
    let path = root.join("duplicate.json");
    fs::write(
        &path,
        serde_json::json!({
            "kind": "samm-profile",
            "version": 1,
            "profile": {"version": 1, "name": "duplicate", "mods": []},
            "mods": [
                {"id": "probe", "config": {"version": 1, "id": "probe"}},
                {"id": "probe", "config": {"version": 1, "id": "probe"}},
            ],
        })
        .to_string(),
    )
    .fixture("write duplicate bundle");
    let error = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
    .expect_err("duplicate mod ids are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    assert!(error.to_string().contains("probe"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
