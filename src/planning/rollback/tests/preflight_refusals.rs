//! Tests that a missing backup or a destination changed since the transaction refuses the rollback before anything changes.

use super::super::rollback_journal;
use crate::prelude::*;
use super::*;

#[test]
fn rollback_fails_loudly_when_backup_is_missing_without_mutating()
{
    let game_root = test_root("rollback_missing_backup");
    let dest = game_root.join("data").join("foo.dat");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("data")
        .join("foo.dat");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    fs::create_dir_all(backup.parent().expect("the test fixture is created before this assertion reads it")).expect("the test fixture is created before this assertion reads it");
    write_file(&dest, "modded");
    write_journal(
        &journal,
        &[
            format!(
                "backup={}|{}|fnv64:0000000000000000",
                escape_value(&dest.display().to_string()),
                escape_value(&backup.display().to_string())
            ),
            copy_line(&game_root.join("source").join("foo.dat"), &dest),
        ],
    );

    let err = rollback_journal(&journal, &game_root)
        .unwrap_err()
        .to_string();

    assert!(err.contains("missing backup"));
    assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "modded");
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn rollback_detects_direct_overwrite_conflict_before_restore()
{
    let game_root = test_root("rollback_conflict");
    let dest = game_root.join("data").join("foo.dat");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("data")
        .join("foo.dat");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&dest, "modded");
    write_file(&backup, "vanilla");
    let copied_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
    fs::write(&dest, "changed by later mod").expect("the test fixture is created before this assertion reads it");
    write_journal(
        &journal,
        &[
            backup_line(&dest, &backup),
            format!(
                "copy={}|{}|{}",
                escape_value(
                    &game_root
                        .join("source")
                        .join("foo.dat")
                        .display()
                        .to_string()
                ),
                escape_value(&dest.display().to_string()),
                copied_hash
            ),
        ],
    );

    let err = rollback_journal(&journal, &game_root)
        .unwrap_err()
        .to_string();

    assert!(err.contains("rollback conflict"));
    assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "changed by later mod");
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}
