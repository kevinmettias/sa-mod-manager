//! The profile's separators and `ModLoader` priority overrides travel with the bundle and replace the target's own.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_bundle_carries_the_profiles_modloader_priorities()
{
    // A run layers the profile's ModLoader priority overrides onto
    // modloader.ini, and 0 puts a folder in IgnoreMods. The bundle left
    // them out, so the imported profile loaded mods the owner turned off.
    let root = bundle_root("priorities");
    let state = state_directory(&root);
    write_empty_profile(&root, "portable");
    write_modloader_overrides(&state, "portable", &BTreeMap::from([("skygfx".to_string(), 0)]))
        .fixture("write overrides");

    let export = export_profile_bundle(&root, "portable", None).fixture("export");
    import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("restored"),
    force: false,
    activate: false,
})
        .fixture("import");

    assert_eq!(read_modloader_overrides(&state, "restored").get("skygfx"), Some(&0));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn importing_over_a_profile_replaces_its_separators_and_priorities()
{
    // `--force` replaced the profile json but kept the old profile's
    // priority overrides, and its separators when the bundle had none,
    // so the imported profile ran with another profile's IgnoreMods and
    // showed its separators over a different mod list.
    let root = bundle_root("replace-companions");
    let state = state_directory(&root);
    write_empty_profile(&root, "source");
    write_empty_profile(&root, "target");
    write_modloader_overrides(&state, "target", &BTreeMap::from([("skygfx".to_string(), 0)]))
        .fixture("write overrides");
    write_separators(
        &state,
        "target",
        &[Separator {
            id: "sep-1".to_string(),
            name: "Old".to_string(),
            position: 0,
        }],
    )
    .fixture("write separators");

    let export = export_profile_bundle(&root, "source", None).fixture("export");
    import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("target"),
    force: true,
    activate: false,
})
        .fixture("import");

    assert!(read_modloader_overrides(&state, "target").is_empty(), "no stale overrides");
    assert!(read_separators(&state, "target").is_empty(), "no stale separators");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_older_bundle_without_priorities_keeps_the_profiles_own()
{
    // A bundle written before bundles carried priority overrides says
    // nothing about them. Restoring such a pre-update snapshot over its
    // own profile must not take the overrides away.
    let root = bundle_root("older-bundle");
    let state = state_directory(&root);
    write_empty_profile(&root, "portable");
    write_modloader_overrides(&state, "portable", &BTreeMap::from([("skygfx".to_string(), 0)]))
        .fixture("write overrides");
    let export = export_profile_bundle(&root, "portable", None).fixture("export");
    let mut bundle: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&export.path).fixture("read bundle")).fixture("parse bundle");
    bundle
        .as_object_mut()
        .fixture("bundle object")
        .remove("modloader_priority");
    fs::write(&export.path, bundle.to_string()).fixture("write older bundle");

    import_profile_bundle(BundleImportRequest {
    game_root: &root,
    bundle_path: Path::new(&export.path),
    name_override: Some("portable"),
    force: true,
    activate: false,
})
        .fixture("import");

    assert_eq!(read_modloader_overrides(&state, "portable").get("skygfx"), Some(&0));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
