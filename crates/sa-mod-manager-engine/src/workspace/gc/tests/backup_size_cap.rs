//! Tests of the backup size cap: oldest backups go first and hardlinked data counts once.

use super::*;

pub(super) const SAMPLE_FILE_BYTES: usize = 64;

pub(super) const SAMPLE_KEEP: usize = 10;

pub(super) const SAMPLE_MAX_BYTES: u64 = 100;

#[test]
fn size_cap_removes_oldest_remaining_backups()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-size-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("journals")).fixture("create fixture");
    for txid in size_cap_removes_oldest_remaining_backups_cases()
    {
        fs::write(state.join("journals").join(format!("{txid}.journal")), "version=1\n")
            .fixture("write fixture");
        let backup = state.join("backups").join(txid);
        fs::create_dir_all(&backup).fixture("create fixture");
        fs::write(backup.join("file.bin"), vec![0u8; SAMPLE_FILE_BYTES]).fixture("write fixture");
    }
    let options = GcOptions {
        keep: SAMPLE_KEEP,
        max_bytes: Some(SAMPLE_MAX_BYTES),
        ..Default::default()
    };
    let report = collect_gc_with(&root, &options).fixture("collect");
    assert_eq!(report.backups.len(), 1);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `size_cap_removes_oldest_remaining_backups`, declared apart from the logic that reads them.
pub(super) fn size_cap_removes_oldest_remaining_backups_cases() -> Vec<&'static str>
{
    return vec!["a", "b"];
}

#[test]
fn size_cap_counts_a_hardlinked_backup_once()
{
    // Identical originals are hardlinked, so two runs' backups of one
    // file take its size once on disk. The cap added each link at full
    // size, so it trashed an older backup set (still needed to roll its
    // run back) to free space it never freed.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-size-linked-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("journals")).fixture("create fixture");
    for txid in size_cap_counts_a_hardlinked_backup_once_cases()
    {
        fs::write(state.join("journals").join(format!("{txid}.journal")), "version=1\n")
            .fixture("write fixture");
        fs::create_dir_all(state.join("backups").join(txid)).fixture("create fixture");
    }
    let first = state.join("backups").join("a").join("file.bin");
    fs::write(&first, vec![0u8; SAMPLE_FILE_BYTES]).fixture("write fixture");
    fs::hard_link(&first, state.join("backups").join("b").join("file.bin")).fixture("link fixture");
    let options = GcOptions {
        keep: SAMPLE_KEEP,
        max_bytes: Some(SAMPLE_MAX_BYTES),
        ..Default::default()
    };

    let report = collect_gc_with(&root, &options).fixture("collect");

    assert!(report.backups.is_empty(), "64 bytes on disk is under the cap: {:?}", report.backups);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `size_cap_counts_a_hardlinked_backup_once`, declared apart from the logic that reads them.
pub(super) fn size_cap_counts_a_hardlinked_backup_once_cases() -> Vec<&'static str>
{
    return vec!["a", "b"];
}
