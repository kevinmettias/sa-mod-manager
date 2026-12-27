//! Tests that a staging id naming a folder above staging is refused.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use super::*;

#[test]
fn a_staging_id_naming_a_folder_above_staging_is_refused()
{
    // A run extracts an archive-backed mod into `staging/<mod id>`, clearing
    // that folder first with a recursive delete. The id is read from the
    // mod's mod.json, and a hand-edited `..` cleared the whole state folder
    // (journals, backups, profiles); `../..` would clear the game folder.
    let root = test_root("staging_id");
    let journal = root.join(".sa-mod-manager").join("journals").join("run-p-1.journal");
    fs::create_dir_all(journal.parent().fixture("journals folder")).fixture("create the journals folder");
    fs::write(&journal, "version=1\n").fixture("write a journal");
    let package = root.join("mod.zip");
    write_zip_package(&package, &[("CLEO/x.cs", "x")]);

    for id in a_staging_id_naming_a_folder_above_staging_is_refused_cases()
    {
        assert!(
            crate::parsing::extract_archive_to_named_staging(&package, &root, id).is_err(),
            "`{id}` is refused"
        );
        assert!(journal.is_file(), "the state folder is kept after `{id}`");
    }
    let staged = crate::parsing::extract_archive_to_named_staging(&package, &root, "mod")
        .fixture("a plain id extracts");
    assert!(staged.join("CLEO").join("x.cs").is_file());
    remove_directory_if_exists(&root).fixture("remove fixture");
}

/// Cases for `a_staging_id_naming_a_folder_above_staging_is_refused`, declared apart from the logic that reads them.
pub(super) fn a_staging_id_naming_a_folder_above_staging_is_refused_cases() -> Vec<&'static str>
{
    return vec!["..", "../..", "a/../..", "a/b", ""];
}
