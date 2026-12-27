//! An interrupted install or uninstall is recovered by a rerun, and refuses a file changed since it was written.

use crate::prelude::FixtureValue;
use crate::prelude::sha256_file;
use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn an_interrupted_install_is_recoverable_and_leaves_unapplied_files_alone()
{
    let BootstrapFixture { root, source } = test_fixture("interrupted");
    fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
    fs::write(source.join("d3d9.dll"), b"new-d3d").fixture("write fixture");
    fs::write(root.join("d3d9.dll"), b"original").fixture("write fixture");
    let state = state_directory(&root);
    // Simulate a crash: the overwrite landed and its backup exists, while
    // the new file was never copied.
    fs::write(root.join("d3d9.dll"), b"new-d3d").fixture("write fixture");
    let backup = state.join("bootstrap-backups").join("m").join("1-d3d9.dll");
    fs::create_dir_all(backup.parent().fixture("parent")).fixture("create fixture");
    fs::write(&backup, b"original").fixture("write fixture");
    let manifest = BootstrapManifest {
        version: 1,
        mod_id: "m".to_string(),
        installed_unix: unix_now(),
        in_progress: true,
        files: vec![
            BootstrapManifestFile {
                destination: root.join("d3d9.dll").display().to_string(),
                action: "overwritten".to_string(),
                backup: Some(
                    "bootstrap-backups/m/1-d3d9.dll".to_string(),
                ),
                sha256: Some(sha256_file(&source.join("d3d9.dll")).fixture("hash")),
                read_only: false,
            },
            BootstrapManifestFile {
                destination: root.join("a.asi").display().to_string(),
                action: "copied".to_string(),
                backup: None,
                sha256: Some(sha256_file(&source.join("a.asi")).fixture("hash")),
                read_only: false,
            },
        ],
    };
    write_manifest(
        &state.join("bootstrap-installs").join("m.json"),
        manifest,
    )
    .fixture("write manifest");
    let statuses = collect_bootstrap_installs(&root);
    assert!(statuses.first().expect("the bootstrap install").in_progress);

    let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("recover");
    let [first, second, ..] = uninstall.actions.as_slice() else {
        panic!("expected two uninstall actions, got {}", uninstall.actions.len());
    };
    assert_eq!(first.action, "restored");
    assert_eq!(second.action, "unchanged");
    assert_eq!(
        fs::read(root.join("d3d9.dll")).fixture("read restored"),
        b"original"
    );
    assert!(!root.join("a.asi").exists());
    assert!(!state.join("bootstrap-installs").join("m.json").exists());
    remove_fixture_tree(&root);
}

#[test]
fn an_interrupted_install_refuses_a_file_changed_since_it_was_written()
{
    let BootstrapFixture { root, source } = test_fixture("interrupted-changed");
    fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
    fs::write(root.join("a.asi"), b"tampered").fixture("write fixture");
    let state = state_directory(&root);
    let manifest = BootstrapManifest {
        version: 1,
        mod_id: "m".to_string(),
        installed_unix: unix_now(),
        in_progress: true,
        files: vec![BootstrapManifestFile {
            destination: root.join("a.asi").display().to_string(),
            action: "copied".to_string(),
            backup: None,
            sha256: Some(sha256_file(&source.join("a.asi")).fixture("hash")),
            read_only: false,
        }],
    };
    write_manifest(
        &state.join("bootstrap-installs").join("m.json"),
        manifest,
    )
    .fixture("write manifest");
    let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file");
    assert!(error.to_string().contains("changed since the install"));
    assert_eq!(fs::read(root.join("a.asi")).fixture("read"), b"tampered");
    assert!(state.join("bootstrap-installs").join("m.json").exists());
    remove_fixture_tree(&root);
}

#[test]
fn an_interrupted_uninstall_is_finished_by_a_rerun()
{
    let BootstrapFixture { root, source } = test_fixture("uninstall-resume");
    fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
    fs::write(source.join("b.asi"), b"new-b").fixture("write fixture");
    fs::write(root.join("a.asi"), b"old-a").fixture("write fixture");
    fs::write(root.join("b.asi"), b"old-b").fixture("write fixture");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

    // A file that changed since the install refuses the uninstall before
    // anything is restored.
    fs::write(root.join("b.asi"), b"tampered").fixture("write fixture");
    uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file refuses");
    assert_eq!(fs::read(root.join("a.asi")).fixture("read"), b"new-a", "nothing restored");
    let state = state_directory(&root);
    let manifest_path = state.join("bootstrap-installs").join("m.json");
    let mut manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&manifest_path).fixture("read manifest"),
    )
    .fixture("parse manifest");
    assert_ne!(manifest.get("in_progress"), Some(&serde_json::json!(true)), "the record is not marked");

    // An uninstall interrupted after restoring a.asi: the record is marked
    // in progress and b.asi still holds what the install wrote. A rerun
    // leaves the already-restored file alone and restores the other.
    fs::write(root.join("b.asi"), b"new-b").fixture("write fixture");
    fs::write(root.join("a.asi"), b"old-a").fixture("write fixture");
    manifest
        .as_object_mut()
        .expect("the manifest is a JSON object")
        .insert("in_progress".to_string(), serde_json::json!(true));
    fs::write(&manifest_path, manifest.to_string()).fixture("write manifest");
    uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("finish uninstall");
    assert_eq!(fs::read(root.join("a.asi")).fixture("read"), b"old-a");
    assert_eq!(fs::read(root.join("b.asi")).fixture("read"), b"old-b");
    assert!(!manifest_path.exists());
    assert!(!state.join("bootstrap-backups").join("m").exists());
    remove_fixture_tree(&root);
}
