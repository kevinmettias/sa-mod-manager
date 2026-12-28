//! Tests for findings about version history, in-place packages, bootstrap installs and trash batches.

use crate::prelude::FixtureValue;
use super::*;
use crate::workspace::doctor::manager_records::unusable_since_the_last_whole_one;
use crate::workspace::state_backup::StateBackupEntry;

#[test]
fn doctor_reports_version_history_with_missing_snapshots()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-versions-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let versions = state_directory(&root)
        .join("library")
        .join("m")
        .join("versions");
    fs::create_dir_all(&versions).fixture("versions");
    fs::write(
        versions.join("index.json"),
        r#"{"version":1,"mod_id":"m","entries":[{"key":"gone","captured_unix":1,"reason":"pre-import","files":1,"bytes":1}]}"#,
    )
    .fixture("index");
    let mut findings = Vec::new();
    collect_version_history_findings(&root, &mut findings);
    let [finding] = findings.as_slice() else {
        panic!("expected one finding, got {findings:?}");
    };
    assert_eq!(finding.id, "updates.version-history-damaged");
    assert!(
        finding
            .evidence
            .iter()
            .any(|line| line == "m: gone"),
        "{:?}",
        finding.evidence
    );
    remove_fixture(&root);
}

#[test]
fn doctor_warns_about_a_missing_in_place_package_source()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-local-package-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let state = state_directory(&root);
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("default.json"),
        r#"{"version":1,"name":"default","mods":[]}"#,
    )
    .expect("write fixture");
    let manifest_dir = state.join("local-packages").join("devmod");
    fs::create_dir_all(&manifest_dir).expect("create fixture");
    fs::write(
        manifest_dir.join("manifest.json"),
        serde_json::json!({
            "version": 1,
            "id": "devmod",
            "name": "devmod",
            "source": root.join("gone").display().to_string(),
            "target": "modloader/DevMod",
            "kind": "dev",
            "files": 1,
            "bytes": 1,
        })
        .to_string(),
    )
    .expect("write fixture");

    let told = || {
        let report = collect_doctor_report(&root).expect("doctor report");
        let finding = report.findings.into_iter().find(|finding| finding.id == "local-packages.devmod.source-missing");
        return finding.expect("a missing in-place source is reported");
    };
    let finding = told();
    assert_eq!(finding.severity, Severity::Info, "the profile does not use it");
    assert!(finding.evidence.iter().any(|evidence| evidence.contains("gone")));
    fs::write(
        profiles.join("default.json"),
        r#"{"version":1,"name":"default","mods":[{"id":"devmod","enabled":true,"load_order":100,"config":"x"}]}"#,
    )
    .expect("write fixture");
    assert_eq!(told().severity, Severity::Warning, "a run of the profile goes without it");
    remove_fixture(&root);
}

#[test]
fn doctor_reports_bootstrap_install_drift()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-bootstrap-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("source")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(root.join("source").join("loader.asi"), b"loader")
        .fixture("write fixture");
    let state = state_directory(&root);
    fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
    let config = serde_json::json!({
        "version": 1,
        "id": "m",
        "package": "x",
        "source_root": root.join("source").display().to_string(),
        "enabled": true,
        "install_roots": [{
            "source": ".",
            "target": ".",
            "kind": "bootstrap",
            "enabled": true,
            "optional": false
        }]
    });
    fs::write(state.join("mods").join("m").join("mod.json"), config.to_string())
        .fixture("write fixture");
    crate::workspace::install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

    let mut findings = Vec::new();
    collect_bootstrap_install_findings(&root, &mut findings);
    assert!(findings.is_empty(), "a fresh install is healthy");

    fs::write(root.join("loader.asi"), b"tampered").fixture("write fixture");
    let mut findings = Vec::new();
    collect_bootstrap_install_findings(&root, &mut findings);
    assert!(
        findings
            .iter()
            .any(|finding| finding.id == "bootstrap-install-drift"),
        "{findings:?}"
    );

    // A manifest left by a crash in progress is reported as recoverable,
    // not as drift the user must reconcile by hand.
    let manifest_path = state.join("bootstrap-installs").join("m.json");
    let mut manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&manifest_path).fixture("read manifest"),
    )
    .fixture("parse manifest");
    manifest
        .as_object_mut()
        .fixture("the manifest is a JSON object")
        .insert("in_progress".to_string(), serde_json::json!(true));
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
    )
    .fixture("write manifest");
    let mut findings = Vec::new();
    collect_bootstrap_install_findings(&root, &mut findings);
    assert!(
        findings
            .iter()
            .any(|finding| finding.id == "bootstrap-install-incomplete"),
        "{findings:?}"
    );
    remove_fixture(&root);
}

#[test]
fn doctor_reports_an_interrupted_trash_batch()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-trash-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let batch = crate::workspace::trash::trash_root(&root).join("interrupted");
    fs::create_dir_all(&batch).fixture("create fixture");
    let manifest = serde_json::json!({
        "version": 1,
        "created_unix": unix_now(),
        "in_progress": true,
        "entries": [{
            "original": root.join("victim.txt").display().to_string(),
            "trashed": "file/0-victim.txt",
            "kind": "file"
        }]
    });
    fs::write(
        batch.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).fixture("serialize"),
    )
    .fixture("write manifest");
    let mut findings = Vec::new();
    collect_trash_findings(&root, &mut findings);
    let finding = findings
        .iter()
        .find(|finding| finding.id == "trash-batch-incomplete")
        .fixture("interrupted trash batch is reported");
    assert!(
        finding
            .suggested_fix
            .as_deref()
            .is_some_and(|fix| fix.contains("trash restore interrupted")),
        "{finding:?}"
    );
    remove_fixture(&root);
}

#[test]
fn an_unfinished_state_backup_is_told_of_until_a_whole_one_follows()
{
    let made = |id: &str, created_unix: u64, in_progress: bool| {
        return StateBackupEntry {
            id: id.to_string(),
            scope: "game".to_string(),
            game_root: None,
            reason: String::new(),
            created_unix,
            trigger: String::new(),
            in_progress,
            files: 1,
            bytes: 1,
            digest: None,
            error: None,
        };
    };
    let told = |backups: Vec<StateBackupEntry>| -> Vec<String> {
        return unusable_since_the_last_whole_one(backups, 1_000)
            .into_iter()
            .map(|backup| return backup.id)
            .collect();
    };

    assert_eq!(told(vec![made("cut off", 900, true), made("whole", 800, false)]), ["cut off"]);
    // The advice is to make a new one: that has to settle it.
    assert!(told(vec![made("whole", 950, false), made("cut off", 900, true)]).is_empty());
    assert!(told(vec![made("being written", 990, true)]).is_empty());
}
