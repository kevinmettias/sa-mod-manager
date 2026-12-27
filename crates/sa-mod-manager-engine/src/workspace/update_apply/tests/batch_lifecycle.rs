//! Tests of a batch from plan to apply to rollback: its durable outline, progress, run lock and recorded versions.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn the_batch_outline_is_durable_before_mutation()
{
    let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
    let plan =
        build_update_plan(UpdatePlanRequest {
    game_root: &game,
    profile_name: "default",
    mod_id: None,
    include_dependencies: true,
    profile_only: false,
}).fixture("plan");
    let mut archives = BTreeMap::new();
    archives.insert("a".to_string(), root.join("missing-a.zip"));
    archives.insert("b".to_string(), root.join("missing-b.zip"));
    // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
    let saw_pending = std::cell::RefCell::new(false);
    let callback = |_: UpdateApplyProgress| {
        if *saw_pending.borrow()
        {
            return;
        }
        let directory = state_directory(&game).join("update").join("batches");
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        for entry in entries.flatten()
        {
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let pending = value
                .get("items")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .any(|item| item["status"] == "pending")
                })
                .unwrap_or(false);
            if pending
            {
                *saw_pending.borrow_mut() = true;
            }
        }
    };
    let _ = apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id: &plan.plan_id,
    archives: &archives,
    redeploy: false,
    stop_on_error: false,
    progress: Some(&callback),
})
    .fixture("apply");
    assert!(
        *saw_pending.borrow(),
        "the batch record must already name pending items before downloads/imports run"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn apply_reports_progress_stages()
{
    let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
    let plan =
        build_update_plan(UpdatePlanRequest {
    game_root: &game,
    profile_name: "default",
    mod_id: None,
    include_dependencies: true,
    profile_only: false,
}).fixture("plan");
    let mut archives = BTreeMap::new();
    archives.insert("a".to_string(), root.join("missing-a.zip"));
    archives.insert("b".to_string(), root.join("missing-b.zip"));
    // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
    let events = std::cell::RefCell::new(Vec::new());
    let callback = |progress: UpdateApplyProgress| {
        events.borrow_mut().push(progress);
    };
    let _ = apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id: &plan.plan_id,
    archives: &archives,
    redeploy: false,
    stop_on_error: false,
    progress: Some(&callback),
})
    .fixture("apply");
    let events = events.into_inner();
    assert!(events
        .iter()
        .any(|progress| progress.stage == "applying a"));
    assert!(events
        .iter()
        .any(|progress| progress.stage == "applying b"));
    assert_eq!(events.last().fixture("finished").stage, "finished");
    assert!(events.iter().all(|progress| progress.total_items == SAMPLE_ITEM_COUNT));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn applying_updates_is_refused_while_another_run_holds_the_lock()
{
    let UpdateFixture { root, v1: _v1, v2: _v2 } = fixture();
    let game = root.join("game");
    let held = acquire_run_lock(&game).expect("first run lock");
    let error = apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id: "unused",
    archives: &BTreeMap::new(),
    redeploy: false,
    stop_on_error: false,
    progress: None,
})
        .expect_err("a second writer must be refused");
    assert!(
        format!("{error}").contains("another run is already in progress"),
        "{error}"
    );
    let error = rollback_update_batch(&game, "unused", Redeployment::Skip)
        .expect_err("rollback is a writer too");
    assert!(
        format!("{error}").contains("another run is already in progress"),
        "{error}"
    );
    drop(held);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_applied_update_no_longer_reports_itself_available()
{
    // Applying 1.0 -> 2.0 wrote the new version to mod.json but left the
    // update check's cached result, so the badge, the panel and `update
    // status` still offered 1.0 -> 2.0 until the owner checked again.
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
    fs::write(profiles.join("default.json"), r#"{"version":1,"name":"default","mods":[]}"#)
        .fixture("write profile");
    let config_path = state_directory(&game).join("mods").join("m").join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game, "default", &config_path).fixture("add m");
    let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: Some("m"),
        include_dependencies: false,
        profile_only: false,
    })
    .fixture("plan");
    assert_eq!(
        crate::workspace::read_update_cache(&game).get("m").map(|item| item.status.clone()).as_deref(),
        Some("update-available")
    );
    let mut archives = BTreeMap::new();
    archives.insert("m".to_string(), v2.clone());

    apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
    .fixture("apply");

    let cached = crate::workspace::read_update_cache(&game);
    assert!(
        cached.get("m").is_none_or(|item| item.status != "update-available"),
        "the applied update is not offered again: {:?}",
        cached.get("m").map(|item| (&item.current_version, &item.status))
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn plans_applies_and_rolls_back_a_manual_update()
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
    let version_dir = state_directory(&game).join("game");
    fs::create_dir_all(&version_dir).fixture("version dir");
    fs::write(
        version_dir.join("version.json"),
        r#"{"version":1,"adapter":"gta-sa","variant":"sa-1.0-us","display":"1.0 US","detected_unix":1,"generation":1,"evidence":[]}"#,
    )
    .fixture("version record");
    let plan = build_update_plan(UpdatePlanRequest {
    game_root: &game,
    profile_name: "default",
    mod_id: Some("m"),
    include_dependencies: false,
    profile_only: false,
}).fixture("plan");
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items.first().fixture("the planned item").mod_id, "m");
    assert_eq!(
        plan.items.first().fixture("the planned item").compatibility.as_deref(),
        Some("not-declared"),
        "the review plan evaluates compatibility against the installed version"
    );
    assert!(
        plan.notes
            .iter()
            .any(|note| note.contains("manual download")),
        "a source without a known download size is called out"
    );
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
    assert_eq!(applied.batch.status, "applied");
    assert!(
        applied.batch.items.first().fixture("the applied item").captured_key.is_some(),
        "the rollback identity is recorded with the applied item"
    );
    assert!(
        applied.batch.profile_revision.is_some(),
        "the batch records the profile revision it started from"
    );
    let snapshot = state_directory(&game)
        .join("update")
        .join("snapshots")
        .join(format!("{}.json", applied.batch.batch_id));
    assert!(snapshot.is_file(), "the profile is snapshotted before applying");
    assert_eq!(
        applied.batch.snapshot.as_deref(),
        Some(snapshot.display().to_string().as_str())
    );
    assert!(applied
        .batch
        .notes
        .iter()
        .any(|note| note.contains("profile snapshot")));
    // A later edit changes the profile; a batch rollback must restore the
    // pre-update bundle, not just the mod sources.
    fs::write(
        profiles.join("default.json"),
        r#"{"version":1,"name":"default","mods":[],"launch_args":["-changed"]}"#,
    )
    .fixture("edit profile after apply");
    let batches = list_update_batches(&game).fixture("list batches");
    assert_eq!(batches.len(), 1);
    assert_eq!(batches.first().fixture("the listed batch").batch_id, applied.batch.batch_id);
    assert_eq!(
        fs::read_to_string(
            game.join(".sa-mod-manager")
                .join("library")
                .join("m")
                .join("source")
                .join("Mod.asi")
        )
        .fixture("read source"),
        "two"
    );
    let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");
    assert_eq!(rolled.batch.status, "rolled-back");
    assert!(
        rolled
            .batch
            .notes
            .iter()
            .any(|note| note.contains("restored the pre-update profile snapshot"))
    );
    let restored_profile =
        read_profile_json(&profiles.join("default.json")).fixture("restored profile");
    assert!(
        restored_profile.launch_args.is_empty(),
        "the batch rollback restores the pre-update profile"
    );
    assert_eq!(
        fs::read_to_string(
            game.join(".sa-mod-manager")
                .join("library")
                .join("m")
                .join("source")
                .join("Mod.asi")
        )
        .fixture("read source"),
        "one"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
