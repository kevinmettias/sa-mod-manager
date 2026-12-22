//! Tests of how one item's failure or staleness affects the rest of the batch.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_failed_dependency_skips_its_dependent()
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
    for id in a_failed_dependency_skips_its_dependent_cases()
    {
        import_package_with_options_as(ImportRequest {
        package: &v1,
        options: &options,
        include_all_options: false,
        refresh_roots: false,
        as_id: Some(id),
    })
            .fixture("import");
    }
    let profiles = state_directory(&game).join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    fs::write(
        profiles.join("default.json"),
        r#"{"version":1,"name":"default","mods":[]}"#,
    )
    .fixture("profile");
    let plan_id = "plan-deps";
    let plan = serde_json::json!({
        "version": 1,
        "plan_id": plan_id,
        "created_unix": 1,
        "profile": "default",
        "items": [
            {
                "mod_id": "dep",
                "to_version": "2.0",
                "source_kind": "manual",
                "include": true,
                "is_dependency": true,
                "dependency_of": ["m"]
            },
            {
                "mod_id": "m",
                "to_version": "2.0",
                "source_kind": "manual",
                "include": true,
                "is_dependency": false,
                "dependency_of": []
            }
        ],
        "skipped": [],
        "notes": []
    });
    let plans = state_directory(&game).join("update").join("plans");
    fs::create_dir_all(&plans).fixture("plans");
    fs::write(
        plans.join(format!("{plan_id}.json")),
        serde_json::to_string(&plan).fixture("plan"),
    )
    .fixture("write plan");
    let mut archives = BTreeMap::new();
    archives.insert("dep".to_string(), root.join("missing-dep.zip"));
    archives.insert("m".to_string(), v2.clone());
    let applied =
        apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id,
    archives: &archives,
    redeploy: false,
    stop_on_error: false,
    progress: None,
}).fixture("apply");
    let statuses: BTreeMap<&str, &str> = applied
        .batch
        .items
        .iter()
        .map(|item| (item.mod_id.as_str(), item.status.as_str()))
        .collect();
    assert_eq!(statuses.get("dep").copied(), Some("failed"));
    assert_eq!(statuses.get("m").copied(), Some("skipped-dependency-failed"));
    // The dependent was not imported despite its valid archive.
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

/// Cases for `a_failed_dependency_skips_its_dependent`, declared apart from the logic that reads them.
pub(super) fn a_failed_dependency_skips_its_dependent_cases() -> Vec<&'static str>
{
    return vec!["dep", "m"];
}

#[test]
fn stop_on_error_skips_the_remaining_updates()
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
    assert_eq!(plan.items.len(), SAMPLE_ITEM_COUNT);
    let mut archives = BTreeMap::new();
    archives.insert("a".to_string(), root.join("missing-a.zip"));
    archives.insert("b".to_string(), root.join("missing-b.zip"));
    let applied = apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id: &plan.plan_id,
    archives: &archives,
    redeploy: false,
    stop_on_error: true,
    progress: None,
})
        .fixture("apply");
    let failed = applied
        .batch
        .items
        .iter()
        .filter(|item| item.status == "failed")
        .count();
    let skipped = applied
        .batch
        .items
        .iter()
        .filter(|item| item.status == "skipped-after-error")
        .count();
    assert_eq!(failed, 1);
    assert_eq!(skipped, 1);
    assert!(applied
        .batch
        .notes
        .iter()
        .any(|note| note.contains("stopped after the first failure")));
    assert_eq!(applied.batch.status, "failed");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn continue_on_error_tries_the_remaining_updates()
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
    let applied = apply_update_plan(UpdateApplyRequest {
    game_root: &game,
    plan_id: &plan.plan_id,
    archives: &archives,
    redeploy: false,
    stop_on_error: false,
    progress: None,
})
        .fixture("apply");
    assert_eq!(applied.batch.items.len(), SAMPLE_ITEM_COUNT);
    assert!(applied
        .batch
        .items
        .iter()
        .all(|item| item.status == "failed"));
    assert!(applied
        .batch
        .notes
        .iter()
        .all(|note| !note.contains("stopped after the first failure")));
    assert!(
        applied
            .batch
            .notes
            .iter()
            .any(|note| note.contains("results:") && note.contains("2 failed")),
        "the batch distinguishes outcome kinds: {:?}",
        applied.batch.notes
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_update_plan_never_applies_to_a_mod_that_changed_since_it_was_made()
{
    // A plan records the version each update starts from, but applying
    // it never looked: a plan for 1.0 -> 2.0 applied after the owner had
    // installed 3.0 replaced 3.0 with 2.0, and one applied after the mod
    // was removed imported it again.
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
    let mut archives = BTreeMap::new();
    archives.insert("m".to_string(), v2.clone());
    let apply = || {
        return apply_update_plan(UpdateApplyRequest {
            game_root: &game,
            plan_id: &plan.plan_id,
            archives: &archives,
            redeploy: false,
            stop_on_error: false,
            progress: None,
        })
        .fixture("apply");
    };
    let library_source = state_directory(&game).join("library").join("m").join("source").join("Mod.asi");
    let before = fs::read_to_string(&library_source).fixture("read source");

    // The owner installs 3.0 after the plan was made.
    set_mod_release_version(&game, "m", Some("3.0"), Some("numeric")).fixture("newer version");
    let applied = apply();
    assert_eq!(applied.batch.items.first().fixture("the stale item").status, "skipped-stale");
    assert_eq!(fs::read_to_string(&library_source).fixture("read source"), before, "3.0 is not replaced");
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        read_mod_config_json(&config_path).fixture("read config").release_version.as_deref(),
        Some("3.0")
    );

    // The owner removes the mod; the old plan must not bring it back.
    crate::workspace::remove_mod(&game, "m", crate::workspace::LibraryRetention::Discard).fixture("remove");
    let applied = apply();
    assert_eq!(applied.batch.items.first().fixture("the stale item").status, "skipped-stale");
    assert!(!config_path.exists(), "the removed mod is not imported again");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
