//! Tests that rollback restores an overwritten file from its backup, or leaves an original already in place.

use crate::prelude::FixtureValue;
use super::super::rollback_journal;
use crate::prelude::*;
use super::*;

#[test]
fn rollback_restores_overwritten_file_from_backup()
{
    let game_root = test_root("rollback_restore_overwrite");
    let dest = game_root.join("data").join("handling.cfg");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("data")
        .join("handling.cfg");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&dest, "modded");
    write_file(&backup, "vanilla");
    write_journal(
        &journal,
        &[
            backup_line(&dest, &backup),
            copy_line(&game_root.join("source").join("handling.cfg"), &dest),
        ],
    );

    rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

    assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "vanilla");
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn rollback_skips_backup_when_original_is_already_in_place()
{
    // Reproduces the Improved Streaming 0a/default pair: an intermediate
    // copy overwrote the backup file, then the final copy restored the
    // original. The destination already holds the original, so rollback
    // must not fail on the intermediate backup hash or restore those bytes.
    let game_root = test_root("rollback_skip_original_in_place");
    let dest = game_root
        .join("modloader")
        .join("Improved Streaming")
        .join("ImprovedStreaming.ini");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("modloader")
        .join("Improved Streaming")
        .join("ImprovedStreaming.ini");
    let source = game_root.join("source").join("ImprovedStreaming.ini");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&dest, "default");
    write_file(&backup, "intermediate");
    write_file(&source, "default");
    let original_hash = file_hash(&dest).fixture("the test fixture is created before this assertion reads it");
    let first_backup = format!(
        "backup={}|{}|{}",
        escape_value(&dest.display().to_string()),
        escape_value(&backup.display().to_string()),
        original_hash
    );
    write_journal(
        &journal,
        &[
            first_backup,
            copy_line(&source, &dest),
            backup_line(&dest, &backup),
        ],
    );

    rollback_journal(&journal, &game_root)
        .fixture("the original is already in place, so rollback must succeed");

    assert_eq!(
        fs::read_to_string(&dest).fixture("the test fixture is created before this assertion reads it"),
        "default"
    );
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn rollback_allows_a_single_backup_already_in_place()
{
    // The run copied over the original, then something restored the
    // original bytes before cleanup. There is one backup entry whose hash
    // matches the destination, while the recorded post-copy hash does not.
    // The rollback is a safe no-op and must not abort on the copy hash.
    let game_root = test_root("rollback_single_backup_in_place");
    let dest = game_root
        .join("modloader")
        .join("MixSets")
        .join("MixSets.ini");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("modloader")
        .join("MixSets")
        .join("MixSets.ini");
    let source = game_root.join("source").join("MixSets.ini");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&dest, "original");
    write_file(&backup, "original");
    write_file(&source, "updated");
    let original_hash =
        file_hash(&dest).fixture("the test fixture is created before this assertion reads it");
    write_journal(
        &journal,
        &[
            format!(
                "backup={}|{}|{}",
                escape_value(&dest.display().to_string()),
                escape_value(&backup.display().to_string()),
                original_hash
            ),
            copy_line(&source, &dest),
        ],
    );

    rollback_journal(&journal, &game_root)
        .fixture("the original is already in place, so rollback must succeed");

    assert_eq!(
        fs::read_to_string(&dest).fixture("the test fixture is created before this assertion reads it"),
        "original"
    );
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}
