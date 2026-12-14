//! Tests for a mod whose config, original package or library source is gone.

use super::*;

#[test]
fn enabled_mod_with_a_missing_config_blocks_before_copying()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-config-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let profile_dir = state.join("profiles");
    fs::create_dir_all(&profile_dir).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let missing = state.join("mods").join("gone").join("mod.json");
    fs::write(
        profile_dir.join("m.json"),
        format!(
            r#"{{"version":1,"name":"m","game_root":"{}","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
            root.display().to_string().replace('\\', "\\\\"),
            missing.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let outcome = preflight_profile(&root, "m", ForceMode::Unforced).expect("preflight runs");
    assert!(outcome.is_blocked());
    assert!(outcome
        .blockers
        .iter()
        .any(|line| line.contains("no readable mod.json") && line.contains("gone")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_missing_original_package_is_reported_without_blocking()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-package-gone-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("moved").join("source");
    fs::create_dir_all(source.join("files")).fixture("create fixture");
    fs::write(source.join("files").join("a.cs"), b"script").fixture("write fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let config_path = state.join("mods").join("moved").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config parent"))
        .fixture("create fixture");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"moved","package":"Z:/deleted/download.7z","source_root":"{}","enabled":true,"shape":"mixed","review":"auto","install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "moved".to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: config_path,
        root_overrides: std::collections::BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(!report.is_blocked(), "{:?}", report.blockers);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.contains("original package")
                && warning.contains("deleted/download.7z")),
        "a moved download is named: {:?}",
        report.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_missing_library_source_is_a_finding_not_a_failed_preflight()
{
    // The library check walked the mod's source folder to compare it with
    // its import record. With the folder gone (deleted by hand, a failed
    // move) the walk's error ended the whole preflight, so the owner got
    // a bare file-system error instead of the finding that names the mod.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-missing-library-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let library = state.join("library").join("gone");
    fs::create_dir_all(&library).fixture("create fixture");
    fs::write(
        library.join("import.json"),
        serde_json::json!({
            "version": 1,
            "id": "gone",
            "package": "x",
            "imported_unix": 1,
            // literal: allow: the fixture value is the specimen under judgment
            "entry_count": 2,
            "operation_count": 1,
            "archive_sha256": null,
            "source_tree_sha256": null,
            // literal: allow: the fixture value is the specimen under judgment
            "file_count": 2,
            // literal: allow: the fixture value is the specimen under judgment
            "total_bytes": 10
        })
        .to_string(),
    )
    .fixture("write import record");
    let config_dir = state.join("mods").join("gone");
    fs::create_dir_all(&config_dir).fixture("create fixture");
    let config_path = config_dir.join("mod.json");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "gone",
            "package": "x",
            "source_root": library.join("source").display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    fs::write(
        profiles.join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            // literal: allow: the fixture value is the specimen under judgment
            "mods": [{"id": "gone", "enabled": true, "load_order": 100, "config": config_path.display().to_string()}]
        })
        .to_string(),
    )
    .fixture("write fixture");

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight reports, not fails");
    assert!(
        outcome.blockers.iter().chain(outcome.warnings.iter()).any(|line| line.contains("gone")),
        "the missing library source is named: {:?} {:?}",
        outcome.blockers,
        outcome.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_mod_whose_whole_library_source_is_gone_blocks_the_run()
{
    // A library source that lost files blocks a run ("re-import the
    // package"), but only while the mod's import record survives. With the
    // whole library folder gone (deleted, or a profile bundle imported on
    // another machine) preflight only warned per root, and the run
    // reported success having deployed nothing of the mod. A source kept
    // in place outside the library (a dev link, an adopted folder) still
    // only warns.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-library-gone-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let write_mod = |id: &str, source: &Path| {
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": id, "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        return config;
    };
    let library = write_mod("shared", &state.join("library").join("shared").join("source"));
    let in_place = write_mod("devlink", &root.join("work").join("devlink"));
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1, "name": "p",
            "mods": [
                // literal: allow: the fixture value is the specimen under judgment
                {"id": "shared", "enabled": true, "load_order": 100, "config": library.display().to_string()},
                // literal: allow: the fixture value is the specimen under judgment
                {"id": "devlink", "enabled": true, "load_order": 200, "config": in_place.display().to_string()}
            ]
        })
        .to_string(),
    )
    .fixture("write fixture");

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

    assert!(
        outcome.blockers.iter().any(|line| line.starts_with("shared library source is missing") && line.contains("re-import")),
        "the missing library source blocks the run: {:?}",
        outcome.blockers
    );
    assert!(
        !outcome.blockers.iter().any(|line| line.contains("devlink")),
        "a missing in-place source only warns: {:?}",
        outcome.blockers
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
