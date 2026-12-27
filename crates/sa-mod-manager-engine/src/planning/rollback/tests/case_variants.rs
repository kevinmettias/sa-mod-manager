//! Tests that differently cased spellings of one destination roll back as one file.

use super::super::rollback_journal;
use crate::prelude::*;
use super::*;

#[test]
fn rollback_treats_case_variant_writes_as_one_destination()
{
    // Two mods wrote the same game file under different spellings
    // (`readme.txt`, `ReadMe.txt`). The transaction created it, so the
    // later write's "backup" is intermediate state and rollback must
    // delete the file, not resurrect it.
    let game_root = test_root("rollback_case_variant_new");
    let lower = game_root.join("readme.txt");
    let upper = game_root.join("ReadMe.txt");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("ReadMe.txt");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&lower, "second");
    write_file(&backup, "first");
    write_journal(
        &journal,
        &[
            new_line(&lower),
            copy_line(&game_root.join("source").join("readme.txt"), &lower),
            backup_line(&upper, &backup),
            copy_line(&game_root.join("source").join("ReadMe.txt"), &upper),
        ],
    );

    rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

    assert!(
        !lower.exists(),
        "a file the transaction created is removed regardless of spelling"
    );
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[cfg(windows)]
#[test]
fn rollback_treats_non_ascii_case_variants_as_one_destination()
{
    // NTFS folds `Ä`/`ä` (and Cyrillic, Greek...) as one name, as it does
    // ASCII. Two spellings must be one rollback identity, or the first
    // spelling's stale hash is compared against the file and rollback
    // refuses with a false conflict.
    let game_root = test_root("rollback_case_variant_unicode");
    let upper = game_root.join("Äpfel.txt");
    let lower = game_root.join("äpfel.txt");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("äpfel.txt");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&upper, "first");
    let first_copy = copy_line(&game_root.join("source").join("Äpfel.txt"), &upper);
    write_file(&backup, "first");
    write_file(&lower, "second");
    write_journal(
        &journal,
        &[
            new_line(&upper),
            first_copy,
            backup_line(&lower, &backup),
            copy_line(&game_root.join("source").join("äpfel.txt"), &lower),
        ],
    );

    rollback_journal(&journal, &game_root).expect("one file under two spellings rolls back");

    assert!(!upper.exists(), "the file the transaction created is removed");
    remove_directory_if_exists(&game_root).expect("remove fixture");
}

#[test]
fn rollback_restores_the_original_after_case_variant_rewrites()
{
    let game_root = test_root("rollback_case_variant_backup");
    let lower = game_root.join("settings.ini");
    let upper = game_root.join("Settings.ini");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("settings.ini");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&lower, "second");
    write_file(&backup, "vanilla");
    write_journal(
        &journal,
        &[
            backup_line(&lower, &backup),
            copy_line(&game_root.join("source").join("a.ini"), &lower),
            backup_line(&upper, &backup),
            copy_line(&game_root.join("source").join("b.ini"), &upper),
        ],
    );

    rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

    assert_eq!(
        fs::read_to_string(&lower).expect("the test fixture is created before this assertion reads it"),
        "vanilla"
    );
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}
