//! Tests that gc keeps the newest journals and breaks equal timestamps by transaction id.

use super::*;

/// Fixture values: the GC report under judgment is what these name.
pub(super) const SAMPLE_OLD_AGE_DAYS: u64 = 30;

pub(super) const SAMPLE_MIDDLE_AGE_DAYS: u64 = 20;

pub(super) const SAMPLE_NEW_AGE_DAYS: u64 = 10;

pub(super) const SAMPLE_JOURNAL_KEEP: usize = 2;

pub(super) const SAMPLE_STAMP_AGE_SECS: u64 = 60;

#[test]
fn keeps_newest_transactions_and_moves_older_to_trash()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let journals = state.join("journals");
    let backups = state.join("backups");
    fs::create_dir_all(&journals).fixture("create fixture");
    fs::create_dir_all(&backups).fixture("create fixture");
    for (age, txid) in keeps_newest_transactions_and_moves_older_to_trash_cases()
    {
        let journal = journals.join(format!("{txid}.journal"));
        fs::write(&journal, "version=1\n").fixture("write fixture");
        fs::File::options()
            .write(true)
            .open(&journal)
            .fixture("open fixture")
            .set_modified(
                SystemTime::now() - Duration::from_secs(age),
            )
            .fixture("set fixture mtime");
        fs::create_dir_all(backups.join(txid)).fixture("create fixture");
        fs::write(backups.join(txid).join("file.bin"), b"data").fixture("write fixture");
    }

    let report = collect_gc(&root, 1).fixture("collect");
    assert_eq!(report.journals.len(), SAMPLE_JOURNAL_KEEP, "only the newest is kept");

    let applied = run_gc(&root, 1, DryRun::Apply).fixture("run gc");
    assert!(journals.join("new.journal").exists());
    assert!(!journals.join("old.journal").exists());
    assert!(backups.join("new").exists());
    assert!(!backups.join("old").exists());
    assert!(!applied.trash_batches.is_empty());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `keeps_newest_transactions_and_moves_older_to_trash`, declared apart from the logic that reads them.
pub(super) fn keeps_newest_transactions_and_moves_older_to_trash_cases() -> Vec<(u64, &'static str)>
{
    return vec![(SAMPLE_OLD_AGE_DAYS, "old"), (SAMPLE_MIDDLE_AGE_DAYS, "middle"), (SAMPLE_NEW_AGE_DAYS, "new")];
}

#[test]
fn equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-ties-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let journals = state.join("journals");
    fs::create_dir_all(&journals).fixture("create fixture");
    let stamp = SystemTime::now() - Duration::from_secs(SAMPLE_STAMP_AGE_SECS);
    for txid in equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak_cases()
    {
        let path = journals.join(format!("{txid}.journal"));
        fs::write(&path, "version=1\n").fixture("write fixture");
        fs::File::options()
            .write(true)
            .open(&path)
            .fixture("open fixture")
            .set_modified(stamp)
            .fixture("set fixture mtime");
    }
    let report = collect_gc(&root, 1).fixture("collect");
    assert_eq!(report.journals.len(), SAMPLE_JOURNAL_KEEP);
    assert!(
        !report.journals.iter().any(|path| path.ends_with("c-new.journal")),
        "the lexicographically latest txid is kept: {:?}",
        report.journals
    );
    assert!(
        report.journals.iter().any(|path| path.ends_with("a-old.journal")),
        "{:?}",
        report.journals
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak`, declared apart from the logic that reads them.
pub(super) fn equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak_cases() -> Vec<&'static str>
{
    return vec!["a-old", "b-middle", "c-new"];
}
