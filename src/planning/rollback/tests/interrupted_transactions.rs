//! Tests that a transaction cut off at any durable journal prefix or mid-copy rolls back to the original folder.

use crate::prelude::FixtureValue;
use super::super::rollback_journal;
use crate::prelude::*;
use super::*;

/// Fixture write-counts: the rollback prefix under judgment is what these name.
pub(super) const TOTAL_FILES: u32 = 4;

pub(super) const PARTIAL_THREE: u32 = 3;

pub(super) const PARTIAL_TWO: u32 = 2;

/// Termination can land on any durable journal prefix, and a copy can
/// complete before its `copy=` line is written. Every combination must
/// roll back to the pre-transaction tree: an overwritten file restored,
/// a created file removed.
#[test]
fn every_durable_prefix_and_copy_gap_rolls_back_to_the_original()
{
    // Lines: 1 backup(existing), 2 copy(existing), 3 new(created),
    // 4 copy(created).
    for written in 0..=TOTAL_FILES
    {
        for (copy_existing, copy_created) in every_durable_prefix_and_copy_gap_rolls_back_to_the_original_cases()
        {
            // A copy cannot happen before the line that preserves its
            // destination is durable, and a copy line implies its copy.
                if copy_existing && written < 1
                {
                    continue;
                }
                if copy_created && written < PARTIAL_THREE
                {
                    continue;
                }
                if written >= PARTIAL_TWO && !copy_existing
                {
                    continue;
                }
                if written >= TOTAL_FILES && !copy_created
                {
                    continue;
                }
                let case = format!(
                    "rollback_matrix_{written}_{}_{}",
                    u8::from(copy_existing),
                    u8::from(copy_created)
                );
                let game_root = test_root(&case);
                let existing = game_root.join("data").join("handling.cfg");
                let created = game_root.join("data").join("new.asi");
                let backup = game_root
                    .join(".sa-mod-manager")
                    .join("backups")
                    .join("tx")
                    .join("data")
                    .join("handling.cfg");
                write_file(&backup, "vanilla");
                write_file(
                    &existing,
                    if copy_existing
                    {
                        "modded"
                    }
                    else
                    {
                        "vanilla"
                    },
                );
                if copy_created
                {
                    write_file(&created, "created");
                }
                let journal = game_root
                    .join(".sa-mod-manager")
                    .join("journals")
                    .join("tx.journal");
                let source = game_root.join("source").join("payload");
                let mut lines = Vec::new();
                if written >= 1
                {
                    let backup_line_value = backup_line(&existing, &backup);
                    lines.push(backup_line_value);
                }
                if written >= PARTIAL_TWO
                {
                    let copy_line_value_2 = copy_line(&source, &existing);
                    lines.push(copy_line_value_2);
                }
                if written >= PARTIAL_THREE
                {
                    lines.push(new_line(&created));
                }
                if written >= TOTAL_FILES
                {
                    let copy_line_value = copy_line(&source, &created);
                    lines.push(copy_line_value);
                }
                write_journal(&journal, &lines);

                rollback_journal(&journal, &game_root).fixture("rollback");

                assert_eq!(
                    fs::read_to_string(&existing).fixture("existing file"),
                    "vanilla",
                    "case {case}: the overwritten file is restored"
                );
                assert!(
                    !created.exists(),
                    "case {case}: the created file is removed"
                );
                remove_directory_if_exists(&game_root).fixture("remove fixture");
        }
    }
}

/// Cases for `every_durable_prefix_and_copy_gap_rolls_back_to_the_original`, declared apart from the logic that reads them.
pub(super) fn every_durable_prefix_and_copy_gap_rolls_back_to_the_original_cases() -> Vec<(bool, bool)>
{
    return vec![(false, false), (true, false), (true, true)];
}

#[test]
fn a_copy_interrupted_mid_file_leaves_no_staged_copy_behind()
{
    // Each file is copied to `<dest>.sa-tmp` and renamed into place. A
    // process killed mid-copy (a crash, power loss) leaves that partial
    // copy beside the destination, and the rollback that recovers the run
    // restored the destination but left the staged copy in the game.
    let game_root = test_root("rollback_interrupted_copy");
    let replaced = game_root.join("models").join("gta3.img");
    let backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("models")
        .join("gta3.img");
    let created = game_root.join("modloader").join("car").join("car.dff");
    write_file(&replaced, "original");
    write_file(&backup, "original");
    let journal = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
    write_journal(&journal, &[backup_line(&replaced, &backup), new_line(&created)]);
    let staged = |dest: &Path| {
        let mut name = dest.as_os_str().to_os_string();
        name.push(".sa-tmp");
        return PathBuf::from(name);
    };
    write_file(&staged(&replaced), "partial copy of the mod's archive");
    write_file(&staged(&created), "partial");

    rollback_journal(&journal, &game_root).fixture("recover the interrupted run");

    assert_eq!(fs::read_to_string(&replaced).fixture("read the original"), "original");
    assert!(!created.exists());
    assert!(!staged(&replaced).exists(), "the staged copy beside the original is removed");
    assert!(!staged(&created).exists(), "the staged copy of a new file is removed");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
