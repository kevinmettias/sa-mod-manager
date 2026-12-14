//! Tests that rollback restores and removes files marked read-only since the transaction.

use crate::prelude::FixtureValue;
use super::super::rollback_journal;
use crate::prelude::*;
use super::*;

#[test]
fn rollback_restores_and_removes_files_marked_read_only_since()
{
    // A player or a tool marks a config read-only to keep its settings.
    // Windows refuses to replace or delete a read-only file, so cleanup
    // could not put the original back over it, or take a mod's new file
    // out, and the run stayed applied.
    let game_root = test_root("rollback_read_only");
    let dest = game_root.join("data").join("settings.ini");
    let backup = state_directory(&game_root).join("backups").join("tx").join("data").join("settings.ini");
    let added = game_root.join("modloader").join("added.ini");
    let journal = state_directory(&game_root).join("journals").join("tx.journal");
    write_file(&dest, "modded");
    write_file(&backup, "vanilla");
    write_file(&added, "added");
    write_journal(
        &journal,
        &[
            backup_line(&dest, &backup),
            copy_line(&game_root.join("source").join("settings.ini"), &dest),
            new_line(&added),
            copy_line(&game_root.join("source").join("added.ini"), &added),
        ],
    );
    for path in read_only_paths(&dest, &added)
    {
        let mut permissions = fs::metadata(path).fixture("metadata").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions).fixture("mark read-only");
    }

    rollback_journal(&journal, &game_root).fixture("roll back over read-only files");

    assert_eq!(fs::read_to_string(&dest).fixture("read restored"), "vanilla");
    assert!(!added.exists(), "the added file is removed");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

/// How many restored paths the fixture marks read-only.
pub(super) const READ_ONLY_PATH_COUNT: usize = 2;

/// The two restored paths the fixture marks read-only before rolling back.
pub(super) fn read_only_paths<'a>(dest: &'a Path, added: &'a Path) -> [&'a Path; READ_ONLY_PATH_COUNT]
{
return [dest, added];
}
