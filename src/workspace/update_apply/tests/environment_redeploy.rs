//! Tests that a batch and its rollback rebuild the environment they change, but never a drifted one.

use crate::prelude::FixtureValue;
use super::*;
use super::super::environment_redeploy::redeploy_active_environment;

#[test]
fn an_update_batch_and_its_rollback_rebuild_the_environment_they_change()
{
    // Applying and rolling back a batch hold the run lock, and rebuilding
    // the environment takes it too: every rebuild was refused as "another
    // run is already in progress", so the environment kept launching the
    // version the batch had just replaced or restored.
    let UpdateFixture { root, v1, v2 } = fixture();
    let game = root.join("game");
    let options = CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    import_package_with_options_as(ImportRequest {
        package: &v1,
        options: &options,
        include_all_options: false,
        refresh_roots: false,
        as_id: Some("m"),
    })
    .fixture("import v1");
    set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
    let source = ModUpdateSource {
        kind: crate::model::UpdateSourceKind::Manual,
        manual_latest_version: Some("2.0".to_string()),
        confirmed: true,
        ..Default::default()
    };
    set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
    let profiles = state_directory(&game).join("profiles");
    fs::create_dir_all(&profiles).fixture("create profiles");
    fs::write(
        profiles.join("default.json"),
        r#"{"version":1,"name":"default","mods":[]}"#,
    )
    .fixture("write profile");
    let config = state_directory(&game).join("mods").join("m").join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game, "default", &config).fixture("add to profile");
    let built = crate::workspace::build_environment(&game, "default").fixture("build");
    let deployed = || {
        let file = collect_files_recursive(Path::new(&built.environment_root))
            .fixture("list the environment")
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name == "Mod.asi"))
            .fixture("the mod is deployed");
        return fs::read_to_string(file).fixture("read the deployed mod");
    };
    assert_eq!(deployed(), "one");
    let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: Some("m"),
        include_dependencies: false,
        profile_only: false,
    })
    .fixture("plan");
    let mut archives = BTreeMap::new();
    archives.insert("m".to_string(), v2.clone());

    let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: true,
        stop_on_error: false,
        progress: None,
    })
    .fixture("apply");

    assert_eq!(applied.batch.status, "applied");
    assert!(applied.environment_rebuilt.is_some(), "{:?}", applied.batch.notes);
    assert_eq!(deployed(), "two", "the environment launches the update");
    let recorded = read_batch(&game, &applied.batch.batch_id).fixture("read the batch");
    assert!(recorded.environment_root.is_some(), "the rebuild is recorded on the batch");

    let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Redeploy)
        .fixture("roll back");

    assert_eq!(rolled.batch.status, "rolled-back");
    assert!(rolled.environment_rebuilt.is_some(), "{:?}", rolled.batch.notes);
    assert_eq!(deployed(), "one", "the environment launches the restored version");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_drifted_environment_is_not_rebuilt_after_an_update()
{
    // An environment that no longer matches its manifest holds changes
    // made inside it. A redeploy after an update says so and leaves it to
    // an explicit rebuild; once that branch went into a helper it only
    // noted the refusal and rebuilt the environment anyway.
    let UpdateFixture { root, v1, .. } = fixture();
    let game = root.join("game");
    let options = CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    import_package_with_options_as(ImportRequest {
        package: &v1,
        options: &options,
        include_all_options: false,
        refresh_roots: false,
        as_id: Some("m"),
    })
    .fixture("import v1");
    let profiles = state_directory(&game).join("profiles");
    fs::create_dir_all(&profiles).fixture("create profiles");
    fs::write(profiles.join("default.json"), r#"{"version":1,"name":"default","mods":[]}"#)
        .fixture("write profile");
    let config = state_directory(&game).join("mods").join("m").join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game, "default", &config).fixture("add to profile");
    let built = crate::workspace::build_environment(&game, "default").fixture("build");
    let deployed = collect_files_recursive(Path::new(&built.environment_root))
        .fixture("list the environment")
        .into_iter()
        .find(|file| file.file_name().is_some_and(|name| name == "Mod.asi"))
        .fixture("the mod is deployed");
    fs::write(&deployed, "edited in the environment").fixture("change the environment");
    let applied: BTreeSet<String> = ["m".to_string()].into_iter().collect();
    let mut notes = Vec::new();

    let rebuilt = redeploy_active_environment(&game, &applied, &mut notes);

    assert!(rebuilt.is_none(), "a drifted environment is not rebuilt: {notes:?}");
    assert_eq!(fs::read_to_string(&deployed).fixture("read"), "edited in the environment");
    assert!(notes.iter().any(|note| note.contains("does not verify")), "{notes:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
