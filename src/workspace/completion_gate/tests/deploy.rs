//! Tests of which profile edits since a deploy stop it from counting as evidence for the current revision.

use super::*;

#[test]
fn a_deploy_is_not_evidence_for_a_profile_whose_skips_changed_since()
{
    // The gate tied deploy evidence to a hash of enabled mod ids, order,
    // config paths and source trees, so a skip, a winner, an option or
    // a ModLoader priority changed after the deploy still read as the
    // current profile revision, validated by that deploy.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gate-revision-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "p", Path::new("a.journal")).fixture("record prepared");
    record_deploy_event(&root, crate::model::DeployEventKind::RolledBack, "", Path::new("a.journal")).fixture("record rollback");
    profile.extra.insert("skip_files".to_string(), serde_json::json!(["weapon.dat"]));
    write_profile_json(&root, &profile).fixture("skip a file");

    let report = collect_completion_gate(&root, "p").fixture("gate");

    let deploy = report.items.iter().find(|item| item.id == "deploy").fixture("deploy item");
    assert_eq!(deploy.status, GateStatus::Attention, "{}", deploy.detail);
    assert!(deploy.detail.contains("profile changed since"), "{}", deploy.detail);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_deploy_is_still_evidence_after_a_launch_setting_changes()
{
    // The deploy's revision hashed the profile file whole, so binding a
    // save vault or editing the launch arguments after a deploy read as
    // "profile changed since", though neither changes what deploys.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gate-launch-setting-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "p", Path::new("a.journal")).fixture("record prepared");
    record_deploy_event(&root, crate::model::DeployEventKind::RolledBack, "", Path::new("a.journal")).fixture("record rollback");
    profile.launch_args = vec!["-windowed".to_string()];
    profile.extra.insert("save_set".to_string(), serde_json::json!("vault-p"));
    write_profile_json(&root, &profile).fixture("write launch settings");

    let report = collect_completion_gate(&root, "p").fixture("gate");

    let deploy = report.items.iter().find(|item| item.id == "deploy").fixture("deploy item");
    assert_eq!(deploy.status, GateStatus::Ok, "{}", deploy.detail);
    assert!(deploy.detail.contains("current profile revision"), "{}", deploy.detail);
    fs::remove_dir_all(&root).fixture("remove fixture");
}
