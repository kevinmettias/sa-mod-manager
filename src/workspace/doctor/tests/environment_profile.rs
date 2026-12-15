//! Tests for findings about environment-mode profiles.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn doctor_names_stale_and_hardlinked_environments()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-environment-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.extra.insert(
        "deployment".to_string(),
        serde_json::json!("environment"),
    );
    write_profile_json(&root, &profile).fixture("write profile");
    let deployments = state.join("deployments").join("p");
    // A built environment has its root; a manifest alone is a build that
    // never finished.
    fs::create_dir_all(deployments.join("root")).fixture("deployments");
    fs::write(
        deployments.join("environment.json"),
        serde_json::json!({
            "version": 1,
            "profile": "p",
            "install_root": root.display().to_string(),
            "environment_root": root.join("env").display().to_string(),
            "created_unix": 0,
            "write_isolated": false,
            "recipe_sha256": "sha256:test",
            "base": [],
            "overlay": [],
            "stats": {"linked_base_files": 1},
        })
        .to_string(),
    )
    .fixture("manifest");
    let mut findings = Vec::new();
    collect_environment_deployment_findings(&root, "p", &mut findings);
    let ids: Vec<&str> = findings.iter().map(|finding| finding.id.as_str()).collect();
    assert!(ids.contains(&"environment.stale"), "{ids:?}");
    assert!(ids.contains(&"environment.hardlinked"), "{ids:?}");

    fs::remove_file(deployments.join("environment.json")).fixture("remove manifest");
    let mut findings = Vec::new();
    collect_environment_deployment_findings(&root, "p", &mut findings);
    assert_eq!(findings.first().map(|finding| finding.id.as_str()), Some("environment.missing"));
    remove_fixture(&root);
}

#[test]
fn doctor_names_an_environment_whose_profile_is_gone()
{
    // A backup restore drops a profile created after the backup and
    // leaves its built environment, a full copy of the game, in
    // deployments/. Nothing launches, rebuilds or cleans it up, and no
    // view listed it, so it stayed on disk unseen.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-orphan-environment-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(state.join("profiles").join("kept.json"), b"{\"name\":\"kept\",\"mods\":[]}")
        .fixture("write fixture");
    for profile in ["kept", "gone"]
    {
        let environment = state.join("deployments").join(profile).join("root");
        fs::create_dir_all(&environment).fixture("create fixture");
        fs::write(environment.join("gta_sa.exe"), b"exe").fixture("write fixture");
    }

    let report = collect_doctor_report(&root).fixture("doctor report");

    let named: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|finding| finding.id.starts_with("environment.") && finding.id.ends_with(".orphaned"))
        .collect();
    assert_eq!(named.len(), 1, "only the environment without a profile: {named:?}");
    let fix = named.first().and_then(|finding| finding.suggested_fix.as_deref());
    assert!(fix.is_some_and(|fix| fix.contains("environment delete gone --yes")), "{named:?}");
    remove_fixture(&root);
}
