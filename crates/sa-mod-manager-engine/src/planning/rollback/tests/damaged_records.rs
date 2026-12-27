//! Tests that a torn final record is ignored and a malformed record refuses the rollback.

use super::super::rollback_journal;
use crate::prelude::*;
use super::*;

#[test]
fn a_torn_final_journal_record_does_not_block_recovery()
{
    // A kill or power loss while a record is written leaves the journal's
    // last line unterminated. Every destructive step happens only after
    // its backup=/new= record is synced, so a torn final record never
    // stands for an unrecorded change; it must not make the transaction
    // permanently unrecoverable.
    let game_root = test_root("rollback_torn_copy");
    let state = game_root.join(".sa-mod-manager");
    let first = game_root.join("data").join("first.dat");
    let backup = state.join("backups").join("tx").join("data").join("first.dat");
    write_file(&backup, "original");
    write_file(&first, "modded");
    let second = game_root.join("data").join("second.dat");
    write_file(&second, "new");
    let source = game_root.join("source");
    let journal = state.join("journals").join("tx.journal");
    let mut text = "version=1\nmode=ephemeral-run\n".to_string();
    for line in torn_journal_lines(&first, &second, &backup, &source)
    {
        text.push_str(&line);
        text.push('\n');
    }
    // The copy record for `second` was cut off after its second field.
    text.push_str(&format!(
        "copy={}|{}",
        escape_value(&source.join("second.dat").display().to_string()),
        escape_value(&second.display().to_string())
    ));
    write_file(&journal, &text);

    rollback_journal(&journal, &game_root).expect("recover past a torn final record");

    assert_eq!(fs::read_to_string(&first).expect("read restored"), "original");
    assert!(!second.exists(), "the recorded new file is removed");
    remove_directory_if_exists(&game_root).expect("remove fixture");
}

/// How many journal lines the fixture writes before it tears the next one.
pub(super) const TORN_JOURNAL_LINE_COUNT: usize = 3;

/// The three journal lines the fixture writes before it tears the fourth.
pub(super) fn torn_journal_lines(
first: &Path,
second: &Path,
backup: &Path,
source: &Path,
) -> [String; TORN_JOURNAL_LINE_COUNT]
{
return [
    backup_line(first, backup),
    copy_line(&source.join("first.dat"), first),
    new_line(second),
];
}

#[test]
fn a_torn_final_record_is_never_acted_on()
{
    // A torn `new=` path can be a prefix naming a different, existing
    // file (`data/gta` from `data/gta.dat`). Acting on it would delete a
    // file the transaction never created.
    let game_root = test_root("rollback_torn_new");
    let state = game_root.join(".sa-mod-manager");
    let unrelated = game_root.join("data").join("gta");
    write_file(&unrelated, "user file");
    let journal = state.join("journals").join("tx.journal");
    let mut text = "version=1\nmode=ephemeral-run\n".to_string();
    text.push_str(&format!("new={}", escape_value(&unrelated.display().to_string())));
    write_file(&journal, &text);

    rollback_journal(&journal, &game_root).expect("an interrupted record is ignored");

    assert_eq!(
        fs::read_to_string(&unrelated).expect("the unrelated file survives"),
        "user file"
    );
    remove_directory_if_exists(&game_root).expect("remove fixture");
}

#[test]
fn malformed_journal_entry_aborts_rollback_loudly()
{
    let game_root = test_root("rollback_malformed");
    let dest = game_root.join("data").join("foo.dat");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&dest, "modded");
    // A truncated `backup=` line (only one field) must fail the whole rollback
    // rather than being silently skipped into a partial restore.
    write_journal(
        &journal,
        &[format!(
            "backup={}",
            escape_value(&dest.display().to_string())
        )],
    );

    let err = rollback_journal(&journal, &game_root)
        .unwrap_err()
        .to_string();

    assert!(err.contains("corrupt"), "{err}");
    assert!(err.contains("backup"), "{err}");
    // Nothing was mutated: the destructive restore never ran.
    assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "modded");
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}
