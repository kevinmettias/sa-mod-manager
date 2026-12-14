//! Tests of native zip extraction: symlink entries are detected and parallel workers extract every file.

use crate::prelude::FixtureValue;
use super::super::extract_archive_to_directory;
use super::super::zip_extraction::is_symlink_mode;
use crate::prelude::*;
use super::*;

pub(super) const MODE_SYMLINK: u32 = 0o120777;

pub(super) const MODE_REGULAR: u32 = 0o100644;

pub(super) const MODE_DIRECTORY: u32 = 0o040755;

pub(super) const PARALLEL_ZIP_TEST_FILE_COUNT: usize = 40;

pub(super) const PARALLEL_ZIP_TEST_DIRECTORY_MODULUS: usize = 3;

#[test]
fn symlink_modes_are_detected_and_regular_modes_are_not()
{
    // Extraction skips any entry whose unix mode marks it a symlink (S_IFLNK),
    // the bits real unix archivers set on link entries.
    assert!(is_symlink_mode(Some(MODE_SYMLINK)));
    assert!(!is_symlink_mode(Some(MODE_REGULAR))); // regular file
    assert!(!is_symlink_mode(Some(MODE_DIRECTORY))); // directory
    assert!(!is_symlink_mode(None)); // no unix mode recorded
}

#[test]
fn parallel_zip_extraction_extracts_every_file_correctly()
{
    let root = test_root("zip_parallel");
    let package = root.join("many.zip");
    // Enough files across nested dirs to fan out over multiple workers.
    let entries: Vec<(String, String)> = (0..PARALLEL_ZIP_TEST_FILE_COUNT)
        .map(|idx| {
            let name = if idx % PARALLEL_ZIP_TEST_DIRECTORY_MODULUS == 0 {

                format!("data/file-{idx:02}.txt")
            } else {
                format!("cleo/nested/file-{idx:02}.txt")
            };
            (name, format!("payload-{idx}"))
        })
        .collect();
    let entry_refs: Vec<(&str, &str)> = entries
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_str()))
        .collect();
    write_zip_package(&package, &entry_refs);

    let target = root.join("out");
    extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

    for (name, content) in &entries
    {
        assert_eq!(fs::read_to_string(target.join(name)).fixture("the test fixture is created before this assertion reads it"), *content);
    }
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}
