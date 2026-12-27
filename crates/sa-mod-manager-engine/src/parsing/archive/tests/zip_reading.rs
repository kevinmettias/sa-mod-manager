//! Tests that native zips are listed, read and extracted without external tools.

use crate::prelude::FixtureValue;
use super::super::{extract_archive_to_directory, list_archive_entries_native, read_package_text_file};
use crate::prelude::*;
use super::*;

#[test]
fn zip_archives_are_listed_read_and_extracted_without_external_tools()
{
    let root = test_root("native_zip");
    let package = root.join("package.zip");
    write_zip_package(
        &package,
        &[
            ("README.txt", "Install with Mod Loader."),
            ("modloader/Test/file.txt", "payload"),
        ],
    );

    let entries = list_archive_entries_native(&package).fixture("the test fixture is created before this assertion reads it").fixture("the test fixture is created before this assertion reads it");
    let readme = read_package_text_file(&package, "README.txt", SAMPLE_READ_LIMIT)
        .fixture("the test fixture is created before this assertion reads it")
        .fixture("the test fixture is created before this assertion reads it");
    let target = root.join("extract");
    extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

    assert!(entries.iter().any(|entry| entry.path == "README.txt"));
    assert!(readme.contains("Mod Loader"));
    assert_eq!(
        fs::read_to_string(target.join("modloader").join("Test").join("file.txt")).fixture("the test fixture is created before this assertion reads it"),
        "payload"
    );
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_zip_with_backslash_separators_can_be_read_by_its_listed_path()
{
    // Windows PowerShell 5.1 Compress-Archive stores `Mod\README.txt`.
    // The listing normalizes that to `Mod/README.txt`; reading the file
    // by its listed path must find the entry, or install instructions and
    // plugin headers in subfolders are silently skipped.
    let root = test_root("zip_backslash_names");
    let package = root.join("package.zip");
    write_zip_package(&package, &[("Mod\\README.txt", "Install with Mod Loader.")]);

    let entries = list_archive_entries_native(&package).fixture("list").fixture("native zip");
    assert!(entries.iter().any(|entry| entry.path == "Mod/README.txt"));
    let readme = read_package_text_file(&package, "Mod/README.txt", SAMPLE_READ_LIMIT)
        .fixture("read")
        .fixture("the listed entry is readable");
    assert!(readme.contains("Mod Loader"));
    remove_directory_if_exists(&root).fixture("remove fixture");
}
