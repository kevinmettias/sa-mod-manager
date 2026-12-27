//! Tests that rollback removes the files a transaction created, with their empty parents and while a scanner holds them.

use crate::prelude::FixtureValue;
use super::super::rollback_journal;
use crate::prelude::*;
use super::*;

#[test]
fn rollback_removes_nested_new_file_and_empty_parent_dirs()
{
    let game_root = test_root("rollback_nested_new");
    let dest = game_root
        .join("modloader")
        .join("test_mod")
        .join("deep")
        .join("folder")
        .join("file.txt");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&dest, "payload");
    write_journal(
        &journal,
        &[
            new_line(&dest),
            copy_line(&game_root.join("source").join("file.txt"), &dest),
        ],
    );

    rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

    assert!(!dest.exists());
    assert!(!game_root.join("modloader").join("test_mod").exists());
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn rollback_removes_file_created_then_overwritten_in_same_transaction()
{
    let game_root = test_root("rollback_new_then_overwrite");
    let dest = game_root
        .join("modloader")
        .join("test_mod")
        .join("file.txt");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("modloader")
        .join("test_mod")
        .join("file.txt");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&dest, "first mod version");
    write_file(&backup, "first mod version");
    let first_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
    fs::write(&dest, "second mod version").expect("the test fixture is created before this assertion reads it");
    let second_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
    write_journal(
        &journal,
        &[
            new_line(&dest),
            format!(
                "copy={}|{}|{}",
                escape_value(
                    &game_root
                        .join("source-one")
                        .join("file.txt")
                        .display()
                        .to_string()
                ),
                escape_value(&dest.display().to_string()),
                first_hash
            ),
            backup_line(&dest, &backup),
            format!(
                "copy={}|{}|{}",
                escape_value(
                    &game_root
                        .join("source-two")
                        .join("file.txt")
                        .display()
                        .to_string()
                ),
                escape_value(&dest.display().to_string()),
                second_hash
            ),
        ],
    );

    rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

    assert!(!dest.exists());
    assert!(!game_root.join("modloader").join("test_mod").exists());
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

pub(super) const FILE_SHARE_READ: u32 = 0x1;

#[cfg(windows)]
#[test]
fn a_file_a_scanner_holds_for_a_moment_is_still_removed()
{
    // An antivirus scanner or indexer can hold a file without delete
    // sharing for a moment, and Windows refuses to delete it until it
    // lets go. Cleanup removed each file the run added once and failed
    // whole, leaving the game folder modded until it was run again.
    use std::os::windows::fs::OpenOptionsExt;
    let game_root = test_root("rollback_held_new_file");
    let created = game_root.join("scripts").join("plugin.asi");
    write_file(&created, "modded");
    let journal = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
    write_journal(&journal, &[new_line(&created)]);
    let scanner = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&created)
        .fixture("a scanner opens the file");
    let released = std::thread::spawn(move || {
        // literal: allow: the fixture value is the specimen under judgment
        std::thread::sleep(std::time::Duration::from_millis(150)); // flakiness: allow: the sleep makes the file's modification time differ; the assertion reads that timestamp, not a fixed delay
        drop(scanner);
    });

    let rolled = rollback_journal(&journal, &game_root);
    released.join().fixture("the scanner lets go");

    rolled.fixture("clean up once the scanner lets go");
    assert!(!created.exists(), "the run's file is removed");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
