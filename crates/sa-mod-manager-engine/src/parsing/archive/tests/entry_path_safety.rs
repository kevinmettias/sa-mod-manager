//! Tests that reserved, colliding and escaping entry names are refused and folder spellings merge.

use zip::write::SimpleFileOptions;
use crate::prelude::FixtureValue;
use super::super::{ensure_contained_entry, entry_name_hazard, extract_archive_to_directory};
use crate::prelude::*;
use super::*;

#[test]
fn rejects_reserved_and_case_colliding_archive_names()
{
    assert!(entry_name_hazard("CON.txt").is_some());
    assert!(entry_name_hazard("mods/NUL/file.txt").is_some());
    assert!(entry_name_hazard("stream:name").is_some());
    assert!(entry_name_hazard("trailing. ").is_some());
    assert!(entry_name_hazard("modloader/Test/file.txt").is_none());

    let root = test_root("unsafe_names");
    let reserved = root.join("reserved.zip");
    write_zip_package(&reserved, &[("CON.txt", "x")]);
    let err = extract_archive_to_directory(&reserved, &root.join("out-reserved"))
        .expect_err("reserved name is refused")
        .to_string();
    assert!(err.contains("reserved device name"));

    let colliding = root.join("colliding.zip");
    write_zip_package(&colliding, &[("A.txt", "one"), ("a.txt", "two")]);
    let err = extract_archive_to_directory(&colliding, &root.join("out-colliding"))
        .expect_err("case collision is refused")
        .to_string();
    assert!(err.contains("case-colliding"));
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn entries_that_reach_the_same_file_by_another_spelling_are_refused()
{
    // `./b.txt` and `b.txt`, `a//b.txt` and `a/b.txt`, and `Ä.txt` and
    // `ä.txt` are one file on NTFS. Parallel workers extracting both
    // would truncate and write it through separate handles, leaving a mix
    // of the two that import then records as authoritative.
    let root = test_root("respelled_names");
    for (index, pair) in [
        [("./b.txt", "one"), ("b.txt", "two")],
        [("a//b.txt", "one"), ("a/b.txt", "two")],
        [("Ä.txt", "one"), ("ä.txt", "two")],
    ]
    .iter()
    .enumerate()
    {
        let package = root.join(format!("pair-{index}.zip"));
        write_zip_package(&package, pair);
        let err = extract_archive_to_directory(&package, &root.join(format!("out-{index}")))
            .expect_err("two spellings of one file are refused")
            .to_string();
        assert!(err.contains("case-colliding"), "{pair:?}: {err}");
    }
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn two_spellings_of_one_folder_extract_as_that_folder()
{
    // A zip packed on Linux can hold `CLEO/` and `cleo/` as two folder
    // entries. Windows merges them into one folder, and the same files
    // without the folder entries extracted fine, but the folder entries
    // alone made the archive refused as ambiguous.
    let root = test_root("folder_spellings");
    let package = root.join("folders.zip");
    {
        let file = fs::File::create(&package).fixture("create the zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        zip.add_directory("Mod/CLEO/", options).fixture("add CLEO/");
        zip.add_directory("Mod/cleo/", options).fixture("add cleo/");
        zip.start_file("Mod/CLEO/first.cs", options).fixture("start first.cs");
        zip.write_all(b"first").fixture("write first.cs");
        zip.start_file("Mod/cleo/second.cs", options).fixture("start second.cs");
        zip.write_all(b"second").fixture("write second.cs");
        zip.finish().fixture("finish the zip");
    }
    let target = root.join("out");

    extract_archive_to_directory(&package, &target).fixture("two spellings of a folder extract");

    let extracted = |name: &str| {
        return ["CLEO", "cleo"].iter().any(|folder| target.join("Mod").join(folder).join(name).is_file());
    };
    assert!(extracted("first.cs") && extracted("second.cs"), "both scripts are extracted");
    let clash = root.join("clash.zip");
    write_zip_package(&clash, &[("Mod/CLEO/", ""), ("Mod/cleo", "a file")]);
    let err = extract_archive_to_directory(&clash, &root.join("out-clash"))
        .expect_err("a file spelled like a folder is still refused")
        .to_string();
    assert!(err.contains("case-colliding"), "{err}");
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths()
{
    let package = Path::new("mod.7z");
    // Safe relative paths pass.
    for safe in seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases()
    {
        assert!(ensure_contained_entry(safe, package).is_ok(), "{safe}");
    }
    // Traversal, absolute, and drive-qualified paths are refused.
    for unsafe_path in seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases_2()
    {
        let err = ensure_contained_entry(unsafe_path, package)
            .unwrap_err()
            .to_string();
        assert!(err.contains("unsafe entry path"), "{unsafe_path}: {err}");
    }
}

/// Cases for `seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths`, declared apart from the logic that reads them.
pub(super) fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases() -> Vec<&'static str>
{
    return vec!["modloader/Test/file.txt", "CLEO/script.cs", "readme.txt", "a/b/c.dat",];
}

/// Cases for `seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths`, declared apart from the logic that reads them.
pub(super) fn seven_zip_entry_containment_rejects_escapes_and_allows_safe_paths_cases_2() -> Vec<&'static str>
{
    return vec!["../escape.txt", "modloader/../../escape.txt", "/etc/passwd", r"C:\Windows\system32\evil.dll", r"..\..\outside.txt",];
}
