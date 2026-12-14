//! Tests that the keep-ini option leaves a rewritten modloader.ini in place however the journal spells it.

use crate::prelude::FixtureValue;
use super::super::{RollbackOptions, rollback_journal_with_options};
use crate::prelude::*;
use super::*;

#[test]
fn keep_ini_leaves_a_rewritten_modloader_ini_in_place()
{
    let game_root = test_root("rollback_keep_ini");
    let ini = game_root.join("modloader").join("modloader.ini");
    let ini_backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("modloader")
        .join("modloader.ini");
    let data = game_root.join("data").join("foo.dat");
    let data_backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("data")
        .join("foo.dat");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    // The ini was rewritten after the run, so its current hash no longer
    // matches the journal's final copy hash. `--keep-ini` must skip it and
    // still restore the other file.
    write_file(&ini, "changed after the run");
    write_file(&ini_backup, "original ini");
    write_file(&data, "modded");
    write_file(&data_backup, "vanilla");
    write_journal(
        &journal,
        &[
            backup_line(&ini, &ini_backup),
            copy_line(&game_root.join("source").join("modloader.ini"), &ini),
            backup_line(&data, &data_backup),
            copy_line(&game_root.join("source").join("foo.dat"), &data),
        ],
    );

    rollback_journal_with_options(
        &journal,
        &game_root,
        RollbackOptions {
            keep_modloader_ini: true,
            ..RollbackOptions::default()
        },
    )
    .fixture("keep-ini must not abort on the rewritten ini");

    assert_eq!(
        fs::read_to_string(&ini).fixture("the test fixture is created before this assertion reads it"),
        "changed after the run"
    );
    assert_eq!(
        fs::read_to_string(&data).fixture("the test fixture is created before this assertion reads it"),
        "vanilla"
    );
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn keep_ini_leaves_the_ini_however_the_journal_spells_its_path()
{
    // A mod that ships `ModLoader/modloader.ini` is journaled under its
    // own spelling, and a cleanup can be given the game root in another
    // case. Windows resolves every spelling to the one ini, but
    // `--keep-ini` matched only the exact path, so it restored the ini
    // anyway or aborted on the user's later edit.
    let game_root = test_root("rollback_keep_ini_spelling");
    let ini = game_root.join("modloader").join("modloader.ini");
    let journaled_ini = game_root.join("ModLoader").join("modloader.ini");
    let ini_backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("modloader")
        .join("modloader.ini");
    let data = game_root.join("data").join("foo.dat");
    let data_backup = game_root
        .join(".sa-mod-manager")
        .join("backups")
        .join("tx")
        .join("data")
        .join("foo.dat");
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    write_file(&ini, "ini the run wrote");
    write_file(&ini_backup, "original ini");
    write_file(&data, "modded");
    write_file(&data_backup, "vanilla");
    write_journal(
        &journal,
        &[
            backup_line(&journaled_ini, &ini_backup),
            copy_line(&game_root.join("source").join("modloader.ini"), &journaled_ini),
            backup_line(&data, &data_backup),
            copy_line(&game_root.join("source").join("foo.dat"), &data),
        ],
    );
    write_file(&ini, "changed after the run");

    rollback_journal_with_options(
        &journal,
        &game_root,
        RollbackOptions {
            keep_modloader_ini: true,
            ..RollbackOptions::default()
        },
    )
    .fixture("keep-ini must not abort on the rewritten ini");

    assert_eq!(
        fs::read_to_string(&ini).fixture("the test fixture is created before this assertion reads it"),
        "changed after the run"
    );
    assert_eq!(
        fs::read_to_string(&data).fixture("the test fixture is created before this assertion reads it"),
        "vanilla"
    );
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}
