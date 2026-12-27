//! How an import binds each mod config to a source: the local library, an in-place folder, a content mismatch or a missing source.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn bundle_import_reports_a_source_tree_identity_mismatch()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-profile-bundle-identity-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("probe").join("source");
    fs::create_dir_all(&source).fixture("create fixture");
    let import_json = state.join("library").join("probe").join("import.json");
    fs::write(
        &import_json,
        r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:expected"}"#,
    )
    .fixture("write import identity");
    fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
    fs::write(
        state.join("mods").join("probe").join("mod.json"),
        format!(
            r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write config");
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
    write_profile_json(&root, &profile).fixture("write profile");
    let export = export_profile_bundle(&root, "portable", None).fixture("export");

    // The local package was re-imported from different content after the
    // bundle was written.
    fs::write(
        &import_json,
        r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":9,"source_tree_sha256":"sha256:different"}"#,
    )
    .fixture("change identity");
    let import = import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("restored"),
    force: false,
    activate: false,
})
    .fixture("import");
    assert_eq!(import.content_mismatches, vec!["probe".to_string()]);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn bundle_import_keeps_existing_in_place_source()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-profile-bundle-in-place-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let external = root.join("adopted").join("probe-mod");
    fs::create_dir_all(&external).fixture("create in-place fixture");
    fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
    fs::write(
        state.join("mods").join("probe").join("mod.json"),
        format!(
            r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"CLEO","kind":"cleo"}}]}}"#,
            external.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = ProfileJson {
        name: "linked".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "probe".to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: state.join("mods").join("probe").join("mod.json"),
        root_overrides: BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");

    let export = export_profile_bundle(&root, "linked", None).fixture("export");
    fs::remove_file(state.join("profiles").join("linked.json")).fixture("remove profile");
    fs::remove_file(state.join("mods").join("probe").join("mod.json"))
        .fixture("remove config");

    let import = import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("relinked"),
    force: false,
    activate: false,
})
    .fixture("import");
    assert_eq!(import.imported_mods, 1);
    assert_eq!(import.in_place_sources, 1);
    assert!(import.missing_library.is_empty());
    let config_text = fs::read_to_string(state.join("mods").join("probe").join("mod.json"))
        .fixture("read imported config");
    let config: serde_json::Value =
        serde_json::from_str(&config_text).fixture("parse imported config");
    assert_eq!(
        config
            .get("source_root")
            .and_then(serde_json::Value::as_str),
        Some(external.display().to_string().as_str())
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The round-trip probe's import and the `source_root` it wrote.
pub(super) struct RoundTripProbe
{
    pub(super) import: ProfileBundleImport,
    pub(super) source_root: Option<String>,
}

/// Export a profile holding one mod `probe` whose config names `package`
/// and `source_root`, remove both, import the bundle again, and return the
/// import with the `source_root` it wrote.
pub(super) fn round_trip_probe(
    root: &Path,
    package: &Path,
    source_root: &Path,
    imported_as: &str,
) -> RoundTripProbe
{
    let state = state_directory(root);
    let config_path = state.join("mods").join("probe").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("create fixture");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "probe",
            "package": package,
            "source_root": source_root,
            "enabled": true,
            "install_roots": [{"source": ".", "target": "CLEO", "kind": "cleo"}],
        })
        .to_string(),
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
        config: config_path.clone(),
        root_overrides: BTreeMap::new(),
    });
    write_profile_json(root, &profile).fixture("write profile");
    let export = export_profile_bundle(root, "portable", None).fixture("export");
    fs::remove_file(state.join("profiles").join("portable.json")).fixture("remove profile");
    fs::remove_file(&config_path).fixture("remove config");

    let import = import_profile_bundle(BundleImportRequest {
    game_root: root,
    bundle_path: Path::new(&export.path),
    name_override: Some(imported_as),
    force: false,
    activate: false,
})
        .fixture("import");
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).fixture("read config")).fixture("parse config");
    let source_root = written
        .get("source_root")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    return RoundTripProbe { import, source_root };
}

#[test]
fn a_library_mod_without_its_source_is_reported_missing_not_bound_elsewhere()
{
    // A library mod whose extracted source is gone was bound to whatever
    // its config named that still existed: its download archive, which a
    // run cannot read as a folder, or another install's library, which
    // that install's updates and removals then changed under this one.
    let root = bundle_root("missing-source");
    let archive = root.join("downloads").join("SkyGfx.zip");
    fs::create_dir_all(archive.parent().fixture("downloads")).fixture("create downloads");
    fs::write(&archive, b"zip").fixture("write archive");
    let gone = state_directory(&root).join("library").join("probe").join("source");
    let probe = round_trip_probe(&root, &archive, &gone, "from-archive");
    assert_eq!(probe.import.missing_library, vec!["probe".to_string()], "the archive");
    assert_eq!(probe.import.in_place_sources, 0);
    assert_ne!(
        probe.source_root.as_deref(),
        Some(archive.display().to_string().as_str())
    );

    let other_library = root
        .join("other-install")
        .join(".sa-mod-manager")
        .join("library")
        .join("probe")
        .join("source");
    fs::create_dir_all(&other_library).fixture("create the other install's library");
    let probe = round_trip_probe(&root, &archive, &other_library, "from-other-library");
    assert_eq!(
        probe.import.missing_library,
        vec!["probe".to_string()],
        "another install's library"
    );
    assert_eq!(probe.import.in_place_sources, 0);
    assert_ne!(
        probe.source_root.as_deref(),
        Some(other_library.display().to_string().as_str())
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
