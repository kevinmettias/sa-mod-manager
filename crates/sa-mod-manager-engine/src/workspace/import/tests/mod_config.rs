//! Tests of the mod.json an import writes: readme text it records, user fields it keeps, and profile switches it carries to split roots.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_readme_ending_in_a_dos_end_of_file_mark_still_imports()
{
    // Readme instructions are recorded in the generated mod.json. A
    // trailing \x1a reached it unescaped, the JSON was invalid, and the
    // import failed with "generated mod json is invalid" on every retry.
    let root = test_root("readme_control_character");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("DosMod");
    fs::create_dir_all(package.join("CLEO")).fixture("create fixture");
    fs::write(package.join("CLEO").join("x.cs"), b"script").fixture("write fixture");
    fs::write(
        package.join("Readme.txt"),
        b"Copy the CLEO folder to your GTA SA folder.\x1a",
    )
    .fixture("write fixture");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    import_package_with_options(
        &package,
        &options,
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )
    .fixture("import");

    assert!(state_directory(&game_root).join("mods").join("dosmod").join("mod.json").is_file());
    remove_directory_if_exists(&root).fixture("remove fixture");
}

/// The two files the split-root package carries.
pub(super) const SAMPLE_PROFILE_SWITCH_FILES: [(&str, &[u8]); 2] =
    [("CLEO/spawner.cs", b"script"), ("models/car.dff", b"model")];

#[test]
fn a_profiles_switch_for_a_split_root_carries_to_its_parts()
{
    // A car pack imported before the planner split a whole-package root
    // around a separately routed folder had a `.` root; a profile switched
    // it off. A re-import plans `models` beside `CLEO` instead, so the
    // profile's setting named a root the mod no longer has and the models
    // were deployed again.
    let root = test_root("split_root_profile_setting");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("carpack");
    for (path, body) in SAMPLE_PROFILE_SWITCH_FILES
    {
        let file = package.join(path);
        fs::create_dir_all(file.parent().fixture("parent")).fixture("create fixture");
        fs::write(&file, body).fixture("write fixture");
    }
    let state = state_directory(&game_root);
    let config_path = state.join("mods").join("carpack").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("parent")).fixture("create fixture");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "carpack",
            "package": package,
            "enabled": true,
            "install_roots": [
                {"source": ".", "target": "modloader/100_carpack", "kind": "modloader", "enabled": true, "optional": false},
                {"source": "CLEO", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": ".", "target": "modloader/100_carpack", "kind": "modloader"},
                {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
            ]
        })
        .to_string(),
    )
    .fixture("write the earlier config");
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            // literal: allow: the fixture value is the specimen under judgment
            "mods": [{"id": "carpack", "enabled": true, "load_order": 100, "config": config_path,
                      "root_overrides": {".": false}}]
        })
        .to_string(),
    )
    .fixture("write profile");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
        .fixture("re-import");

    let profile = read_profile_json(&state.join("profiles").join("p.json")).fixture("read profile");
    let overrides = &profile.mods.first().fixture("the profile's mod").root_overrides;
    assert_eq!(
        ProfileRootOverride::for_root(overrides, "models").and_then(|over| over.enabled),
        Some(false),
        "the part stays switched off in this profile: {overrides:?}"
    );
    assert!(ProfileRootOverride::for_root(overrides, "CLEO").is_none(), "a root of its own is untouched");
    assert!(ProfileRootOverride::for_root(overrides, ".").is_none(), "the setting moved: {overrides:?}");
    remove_directory_if_exists(&root).fixture("remove fixture");
}

/// The two files the retargeted split-root package carries.
pub(super) const SAMPLE_SPLIT_RETARGET_FILES: [(&str, &[u8]); 2] =
    [("CLEO/spawner.cs", b"script"), ("models/car.dff", b"model")];

#[test]
fn a_split_roots_switch_carries_to_its_parts_when_the_root_was_also_retargeted()
{
    // The switch of a root that a re-import splits carries to its parts.
    // When the profile had also retargeted that root, the setting stays
    // where it is (a retarget does not carry), so nothing was removed and
    // the profile was not written back: the parts' carried switch was
    // lost, and the models deployed again.
    let root = test_root("split_root_retargeted_setting");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("carpack");
    for (path, body) in SAMPLE_SPLIT_RETARGET_FILES
    {
        let file = package.join(path);
        fs::create_dir_all(file.parent().fixture("parent")).fixture("create fixture");
        fs::write(&file, body).fixture("write fixture");
    }
    let state = state_directory(&game_root);
    let config_path = state.join("mods").join("carpack").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("parent")).fixture("create fixture");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "carpack",
            "package": package,
            "enabled": true,
            "install_roots": [
                {"source": ".", "target": "modloader/100_carpack", "kind": "modloader", "enabled": true, "optional": false},
                {"source": "CLEO", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": ".", "target": "modloader/100_carpack", "kind": "modloader"},
                {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
            ]
        })
        .to_string(),
    )
    .fixture("write the earlier config");
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            // literal: allow: the fixture value is the specimen under judgment
            "mods": [{"id": "carpack", "enabled": true, "load_order": 100, "config": config_path,
                      "root_overrides": {".": {"enabled": false, "target": "modloader/custom"}}}]
        })
        .to_string(),
    )
    .fixture("write profile");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
        .fixture("re-import");

    let profile = read_profile_json(&state.join("profiles").join("p.json")).fixture("read profile");
    let overrides = &profile.mods.first().fixture("the profile's mod").root_overrides;
    assert_eq!(
        ProfileRootOverride::for_root(overrides, "models").and_then(|over| over.enabled),
        Some(false),
        "the part stays switched off in this profile: {overrides:?}"
    );
    assert!(ProfileRootOverride::for_root(overrides, "CLEO").is_none(), "a root of its own is untouched");
    assert!(
        ProfileRootOverride::for_root(overrides, ".").is_some_and(|over| over.target.is_some()),
        "the retarget stays with the root it named: {overrides:?}"
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_reimport_keeps_the_user_fields_of_a_mod_json_saved_with_a_byte_order_mark()
{
    // A mod.json saved by Windows PowerShell or Notepad starts with a
    // UTF-8 byte-order mark. Every reader of mod.json takes it, but the
    // re-import read the old config as plain JSON, failed, and wrote the
    // new one without merging: the review approval and the hand-added
    // fields were lost.
    let root = test_root("import_bom_config");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("Cars");
    fs::create_dir_all(package.join("modloader").join("cars")).fixture("create fixture");
    fs::write(package.join("modloader").join("cars").join("car.dff"), b"car").fixture("write fixture");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let import = || {
        return import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep);
    };
    import().fixture("import");
    let config_path = state_directory(&game_root).join("mods").join("cars").join("mod.json");
    let text = read_capped(&config_path, MAX_CONTROL_FILE_BYTES).fixture("read config");
    let mut config: serde_json::Value = serde_json::from_str(&text).fixture("parse config");
    let fields = config.as_object_mut().fixture("config object");
    fields.insert("review".to_string(), serde_json::json!("approved"));
    fields.insert("requires".to_string(), serde_json::json!(["skygfx"]));
    let mut saved = "\u{feff}".to_string();
    saved.push_str(&serde_json::to_string_pretty(&config).fixture("serialize config"));
    fs::write(&config_path, saved).fixture("save with a byte-order mark");

    import().fixture("re-import");

    let config = read_mod_config_json(&config_path).fixture("read config");
    assert_eq!(config.review, Some(crate::model::ReviewState::Approved), "the approval survives the re-import");
    assert_eq!(config.requires, vec!["skygfx".to_string()], "the hand-added requirement survives");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
