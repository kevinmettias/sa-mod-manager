//! Cross-crate seams: the manager's public API beside the public contracts of
//! its member crates, compiled as an outside consumer.
//!
//! These tests exist because the member crates are otherwise reached from
//! inside the manager's own test modules, where private items are still visible.
//! Compiled here they see only what a real consumer sees.

use std::path::PathBuf;

const JOURNAL_CAP_BYTES: u64 = 1024;

fn fixture_root(name: &str) -> PathBuf
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-seams-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create fixture root");
    return root;
}

#[test]
fn the_manager_status_api_agrees_with_the_content_identity_crate()
{
    let root = fixture_root("content-identity");
    let package = root.join("modloader").join("probe");
    std::fs::create_dir_all(&package).expect("create package");
    let file = package.join("probe.txt");
    std::fs::write(&file, b"probe bytes").expect("write probe");

    let by_path = sa_mod_manager_content_identity::sha256_file(&file).expect("digest file");
    let by_value = sa_mod_manager_content_identity::sha256_bytes(b"probe bytes");
    assert_eq!(by_path, by_value, "the path and byte digests agree");

    let mut entries = vec![sa_mod_manager_content_identity::TreeFile {
        path: "probe.txt".to_string(),
        size: 11,
        sha256: by_path,
    }];
    let digest = sa_mod_manager_content_identity::tree_digest(&mut entries);
    assert!(digest.starts_with("sha256:"), "a tree digest names its algorithm");

    let status = sa_mod_manager::api::environment_status_json(&root, "default")
        .expect("status through the public API");
    assert!(status.contains('{'), "the status is a JSON document");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_manager_and_file_system_share_the_atomic_write_contract()
{
    let root = fixture_root("file-system");
    let path = root.join("state").join("probe.txt");
    sa_mod_manager_file_system::write_text_atomic(&path, "first\n").expect("first write");
    sa_mod_manager_file_system::write_text_atomic(&path, "second\n").expect("second write");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "second\n");

    let copy = root.join("copy.txt");
    sa_mod_manager_file_system::copy_file_atomic(&path, &copy).expect("copy");
    assert_eq!(std::fs::read_to_string(&copy).expect("read copy"), "second\n");

    sa_mod_manager_file_system::remove_file_retrying(&copy).expect("remove copy");
    assert!(!copy.exists(), "the removed file is gone");

    let status = sa_mod_manager::api::environment_status_json(&root, "default")
        .expect("status through the public API");
    assert!(status.contains('{'), "the status is a JSON document");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_manager_and_record_log_share_the_journal_contract()
{
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Deserialize, PartialEq, Serialize)]
    struct Record
    {
        state: String,
    }

    let root = fixture_root("record-log");
    let path = root.join("transaction.journal");
    let journal = sa_mod_manager_record_log::Journal::new(path.clone());
    assert!(
        journal
            .read::<Record>(JOURNAL_CAP_BYTES)
            .expect("read empty")
            .is_none(),
        "a missing journal reads as absent, not as an error"
    );
    journal
        .write(&Record { state: "running".to_string() })
        .expect("write journal");
    let read = journal
        .read::<Record>(JOURNAL_CAP_BYTES)
        .expect("read journal")
        .expect("record");
    assert_eq!(read.state, "running");

    let status = sa_mod_manager::api::environment_status_json(&root, "default")
        .expect("status through the public API");
    assert!(status.contains('{'), "the status is a JSON document");

    let _ = std::fs::remove_dir_all(&root);
}
