//! Tests that a plan binds the reviewed artifact and never shares an id with another process's plan.

use crate::prelude::FixtureValue;
use super::*;
use super::super::super::update_check::DownloadInfo;
use super::super::plan_building::{UpdateItemOrigin, item_from_check};
use super::super::record_store::{NEXT_PLAN, plan_path};

#[test]
fn plan_items_bind_the_artifact_identity()
{
    let item = UpdateCheckItem {
        mod_id: "m".to_string(),
        current_version: Some("1.0".to_string()),
        latest_version: "2.0".to_string(),
        scheme: "numeric".to_string(),
        relation: crate::prelude::VersionRelation::Newer,
        status: "update-available".to_string(),
        source_kind: "github".to_string(),
        page_url: Some("https://example.invalid/m".to_string()),
        download: DownloadInfo {
            url: Some("https://example.invalid/m.zip".to_string()),
            name: Some("m.zip".to_string()),
            sha256: Some("sha256:abc".to_string()),
            size: Some(SAMPLE_DOWNLOAD_SIZE),
        },
        evidence: None,
        confidence: Some(1.0),
        checked_unix: 1,
    };
    let planned = item_from_check(&item, UpdateItemOrigin::Direct);
    assert_eq!(
        planned.download.url.as_deref(),
        Some("https://example.invalid/m.zip")
    );
    assert_eq!(planned.download.sha256.as_deref(), Some("sha256:abc"));
    assert_eq!(planned.download.name.as_deref(), Some("m.zip"));
    assert_eq!(planned.download.size, Some(SAMPLE_DOWNLOAD_SIZE));
}

#[test]
fn a_plan_never_overwrites_another_process_plan_made_in_the_same_second()
{
    // Plan ids were `update-<seconds>-<counter>`, and every process's
    // counter starts at zero: two `update plan` commands within a second
    // wrote the same file, so applying the first reviewed plan id
    // installed the second plan. The plan below would get exactly the id
    // another process's plan already has.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-update-plan-id-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game = root.join("game");
    fs::create_dir_all(state_directory(&game).join("profiles")).fixture("create fixture");
    fs::write(game.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(
        state_directory(&game).join("profiles").join("default.json"),
        r#"{"version":1,"name":"default","mods":[]}"#,
    )
    .fixture("write profile");
    let taken = format!(
        "update-{}-{}",
        unix_now(),
        NEXT_PLAN.load(std::sync::atomic::Ordering::Relaxed)
    );
    fs::create_dir_all(plans_root(&game)).fixture("create plans");
    let plan_path_value = plan_path(&game, &taken);
    fs::write(plan_path_value, "another process's plan").fixture("write plan");

    let plan = build_update_plan(UpdatePlanRequest {
    game_root: &game,
    profile_name: "default",
    mod_id: None,
    include_dependencies: false,
    profile_only: false,
}).fixture("plan");

    assert_ne!(plan.plan_id, taken, "a fresh id is chosen");
    assert_eq!(
        fs::read_to_string(plan_path(&game, &taken)).fixture("read"),
        "another process's plan",
        "the other plan is untouched"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
