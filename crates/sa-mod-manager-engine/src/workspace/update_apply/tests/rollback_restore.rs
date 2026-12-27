//! Tests of which items a rollback restores, and how failed or unrecorded restores and the profile snapshot are handled.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn rollback_restores_version_write_failures_and_retries_failed_items()
{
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
    import_package_with_options_as(ImportRequest {
        package: &v2,
        options: &options,
        include_all_options: false,
        refresh_roots: false,
        as_id: Some("m"),
    })
        .fixture("import v2");
    let captured_key = list_mod_versions(&game, "m")
        .fixture("versions")
        .into_iter()
        .find(|entry| entry.reason == "pre-import")
        .map(|entry| entry.key)
        .fixture("pre-import capture");
    let batch = UpdateBatch {
        version: 1,
        batch_id: "batch-rollback-statuses".to_string(),
        plan_id: "plan".to_string(),
        created_unix: 1,
        profile: "default".to_string(),
        profile_revision: None,
        items: vec![
            UpdateBatchItem {
                mod_id: "m".to_string(),
                from_version: Some("1.0".to_string()),
                to_version: "2.0".to_string(),
                captured_key: Some(captured_key.clone()),
                archive_sha256: None,
                status: "applied-version-write-failed".to_string(),
                error: None,
                reached_import: None,
            },
            UpdateBatchItem {
                mod_id: "m".to_string(),
                from_version: Some("1.0".to_string()),
                to_version: "2.0".to_string(),
                captured_key: Some(captured_key),
                archive_sha256: None,
                status: "rollback-failed".to_string(),
                error: Some("previous failure".to_string()),
                reached_import: None,
            },
        ],
        status: "partially-applied".to_string(),
        snapshot: None,
        environment_root: None,
        notes: Vec::new(),
    };
    write_batch(&game, &batch).fixture("write batch");
    let rolled =
        rollback_update_batch(&game, "batch-rollback-statuses", Redeployment::Skip).fixture("rollback");
    assert_eq!(rolled.batch.status, "rolled-back");
    assert!(rolled
        .batch
        .items
        .iter()
        .all(|item| item.status == "rolled-back"));
    assert_eq!(
        fs::read_to_string(
            game.join(".sa-mod-manager")
                .join("library")
                .join("m")
                .join("source")
                .join("Mod.asi")
        )
        .fixture("read source"),
        "one",
        "the pre-import version is restored"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn rollback_without_a_recorded_identity_is_incomplete()
{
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
    import_package_with_options_as(ImportRequest {
        package: &v2,
        options: &options,
        include_all_options: false,
        refresh_roots: false,
        as_id: Some("m"),
    })
        .fixture("import v2");
    let batch = UpdateBatch {
        version: 1,
        batch_id: "batch-no-key".to_string(),
        plan_id: "plan".to_string(),
        created_unix: 1,
        profile: "default".to_string(),
        profile_revision: None,
        items: vec![UpdateBatchItem {
            mod_id: "m".to_string(),
            from_version: Some("1.0".to_string()),
            to_version: "2.0".to_string(),
            captured_key: None,
            archive_sha256: None,
            status: "applied".to_string(),
            error: None,
            reached_import: None,
        }],
        status: "applied".to_string(),
        snapshot: None,
        environment_root: None,
        notes: Vec::new(),
    };
    write_batch(&game, &batch).fixture("write batch");
    let rolled = rollback_update_batch(&game, "batch-no-key", Redeployment::Skip).fixture("rollback");
    assert_eq!(rolled.batch.status, "rollback-incomplete");
    let item = rolled.batch.items.first().fixture("the item without a key");
    assert_eq!(item.status, "rollback-unavailable");
    assert!(
        item
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("cannot be restored"),
        "{:?}",
        item.error
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_batch_whose_items_failed_before_importing_rolls_back_cleanly()
{
    // Both archives were missing, so nothing was captured or imported.
    // The rollback still counted the `failed` items as changed and with
    // no captured version called them unrestorable: the batch could
    // never become `rolled-back`, on any re-run.
    let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
    let plan = build_update_plan(UpdatePlanRequest {
    game_root: &game,
    profile_name: "default",
    mod_id: None,
    include_dependencies: true,
    profile_only: false,
}).fixture("plan");
    let mut archives = BTreeMap::new();
    archives.insert("a".to_string(), root.join("missing-a.zip"));
    archives.insert("b".to_string(), root.join("missing-b.zip"));
    let applied = apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id: &plan.plan_id,
    archives: &archives,
    redeploy: false,
    stop_on_error: false,
    progress: None,
})
        .fixture("apply");

    let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");

    assert_eq!(rolled.batch.status, "rolled-back", "{:?}", rolled.batch.items);
    assert!(
        rolled
            .batch
            .items
            .iter()
            .all(|item| item.status != "rollback-unavailable"),
        "{:?}",
        rolled.batch.items
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_mod_whose_restore_fails_keeps_the_config_of_its_live_files()
{
    // The batch rollback re-imports the pre-update profile snapshot with
    // force, which also rewrote the mod's mod.json. When the mod's own
    // restore had just failed, its source stayed at the new version while
    // its config described the old one.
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
    }).fixture("import v1");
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
    let config_path = state_directory(&game).join("mods").join("m").join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game, "default", &config_path).fixture("add m");
    let plan = build_update_plan(UpdatePlanRequest {
    game_root: &game,
    profile_name: "default",
    mod_id: Some("m"),
    include_dependencies: false,
    profile_only: false,
}).fixture("plan");
    let mut archives = BTreeMap::new();
    archives.insert("m".to_string(), v2.clone());
    let applied = apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id: &plan.plan_id,
    archives: &archives,
    redeploy: false,
    stop_on_error: false,
    progress: None,
})
        .fixture("apply");
    let key = applied.batch.items.first().fixture("the applied item").captured_key.clone().fixture("captured key");
    let library = state_directory(&game).join("library").join("m");
    fs::write(
        library.join("versions").join(&key).join("source").join("Mod.asi"),
        b"damaged",
    )
    .fixture("damage the captured version");

    let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");

    assert_eq!(rolled.batch.items.first().fixture("the damaged item").status, "rollback-failed");
    assert_eq!(
        fs::read_to_string(library.join("source").join("Mod.asi")).fixture("read source"),
        "two",
        "the live source stays at the new version"
    );
    let config = read_mod_config_json(&config_path).fixture("read config");
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        config.release_version.as_deref(),
        Some("2.0"),
        "the config still describes the files it deploys"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_batch_restores_its_snapshot_after_the_game_folder_moved()
{
    // A batch records its pre-update profile snapshot by absolute path.
    // Once the game folder moved, that path named the old place, and the
    // rollback ended incomplete with the snapshot "missing" though it had
    // moved along with the batch.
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
    let snapshot = snapshots_root(&game).join("batch-moved.json");
    let export = crate::workspace::profile_bundle::export_profile_bundle(&game, "default", Some(&snapshot))
        .fixture("snapshot the profile");
    let batch = UpdateBatch {
        version: 1,
        batch_id: "batch-moved".to_string(),
        plan_id: "plan".to_string(),
        created_unix: 1,
        profile: "default".to_string(),
        profile_revision: None,
        items: Vec::new(),
        status: "applied".to_string(),
        snapshot: Some(export.path.clone()),
        environment_root: None,
        notes: Vec::new(),
    };
    write_batch(&game, &batch).fixture("write batch");
    let moved = root.join("moved");
    copy_tree_contents(&game, &moved).fixture("copy the game folder");
    fs::remove_dir_all(&game).fixture("remove the old game folder");

    let rolled = rollback_update_batch(&moved, "batch-moved", Redeployment::Skip).fixture("rollback");

    assert_eq!(rolled.batch.status, "rolled-back", "{:?}", rolled.batch.notes);
    assert!(!game.exists(), "nothing is written to the old place");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
