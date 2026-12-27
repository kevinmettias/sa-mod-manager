//! Tests that extraction leaves out what the operating system added to a package.

use crate::prelude::FixtureValue;
use super::super::extract_archive_to_directory;
use super::*;

#[test]
fn extraction_leaves_out_what_the_operating_system_added()
{
    // A permanent install, and a run of a mod with no library copy,
    // extract the archive to staging and copy from there; a whole-folder
    // root then deployed `__MACOSX/` resource forks (`._speed.cs`, which
    // CLEO loads as a script) and Finder's metadata into the game.
    let root = test_root("extract_os_metadata");
    let package = root.join("speedo.zip");
    write_zip_package(
        &package,
        &[
            ("CLEO/speed.cs", "script"),
            ("CLEO/.DS_Store", "finder"),
            ("__MACOSX/CLEO/._speed.cs", "fork"),
        ],
    );
    let target = root.join("out");

    extract_archive_to_directory(&package, &target).fixture("extract");

    assert!(target.join("CLEO").join("speed.cs").is_file());
    assert!(!target.join("__MACOSX").exists(), "no resource forks");
    assert!(!target.join("CLEO").join(".DS_Store").exists(), "no folder metadata");
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_folder_icon_from_a_mac_does_not_stop_the_extraction()
{
    // A Mac folder with a custom icon holds a file named `Icon` plus a
    // carriage return, which Windows cannot create, and Finder adds its
    // resource fork under `__MACOSX/`. Extracting tried to create both and
    // the whole package failed; neither is mod content.
    let root = test_root("extract_mac_icon");
    let package = root.join("pack.zip");
    write_zip_package(
        &package,
        &[
            ("MyMod/CLEO/a.cs", "script"),
            ("MyMod/Icon\r", ""),
            ("__MACOSX/MyMod/._Icon\r", "fork"),
        ],
    );
    let target = root.join("out");

    extract_archive_to_directory(&package, &target).fixture("a Mac folder icon does not stop the extraction");

    assert!(target.join("MyMod").join("CLEO").join("a.cs").is_file());
    assert!(!target.join("__MACOSX").exists());
    remove_directory_if_exists(&root).fixture("remove fixture");
}
