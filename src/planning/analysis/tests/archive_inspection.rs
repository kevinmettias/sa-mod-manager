//! Tests for 7-Zip archive listings and deep inspection of nested archives.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use zip::write::SimpleFileOptions;
use super::*;

#[test]
fn deep_analysis_reports_nested_archive_shape()
{
    let root = test_root("deep_nested_shape");
    let inner = root.join("inner.zip");
    write_zip_package(&inner, &[("CLEO/nested.cs", "script")]);
    let inner_bytes = fs::read(&inner).fixture("the test fixture is created before this assertion reads it");
    let outer = root.join("outer.zip");
    write_zip_package_bytes(&outer, &[("mods/inner.zip", &inner_bytes)]);

    let shallow = analyze_package(&outer, &root).fixture("the test fixture is created before this assertion reads it");
    assert!(shallow.nested.is_empty());

    let deep = analyze_package_with_options(
        &outer,
        &root,
        AnalyzeOptions {
            deep: true,
        },
    )
    .fixture("the test fixture is created before this assertion reads it");
    let [nested] = deep.nested.as_slice() else {
        panic!("expected one nested archive, got {:?}", deep.nested);
    };
    assert_eq!(nested.path, "mods/inner.zip");
    assert_eq!(nested.depth, 1);
    assert_eq!(nested.shape, PackageShape::CleoPackage);
    assert_eq!(nested.entry_count, 1);
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn deep_analysis_stops_at_the_depth_cap()
{
    let root = test_root("deep_depth_cap");
    let payload_zip = root.join("leaf.zip");
    write_zip_package(&payload_zip, &[("CLEO/leaf.cs", "script")]);
    let mut payload = fs::read(&payload_zip).fixture("the test fixture is created before this assertion reads it");
    for level in 0..SAMPLE_LEVELS_02
    {
        let wrapper = root.join(format!("layer-{level}.zip"));
        let name = format!("layer-{level}.zip");
        write_zip_package_bytes(&wrapper, &[(name.as_str(), &payload)]);
        payload = fs::read(&wrapper).fixture("the test fixture is created before this assertion reads it");
    }
    let outer = root.join("deepest.zip");
    fs::write(&outer, &payload).fixture("the test fixture is created before this assertion reads it");

    let report = analyze_package_with_options(
        &outer,
        &root,
        AnalyzeOptions {
            deep: true,
        },
    )
    .fixture("the test fixture is created before this assertion reads it");
    // Layers 1..=3 are inspected; the fourth is past the cap.
    assert_eq!(report.nested.len(), super::super::DEEP_INSPECT_MAX_DEPTH);
    assert!(report.nested.iter().all(|info| info.depth <= super::super::DEEP_INSPECT_MAX_DEPTH));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

pub(super) fn write_zip_package_bytes(path: &Path, entries: &[(&str, &[u8])])
{
    let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    for (name, bytes) in entries
    {
        zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
        zip.write_all(bytes).fixture("the test fixture is created before this assertion reads it");
    }
    zip.finish().fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn the_7zip_listing_header_never_becomes_a_package_entry()
{
    // `7z l -slt` first describes the archive itself (`Path = <the path
    // it was given>`), then prints `----------` before the entries. For
    // a package path given relative (run from the package's folder) that
    // header path is relative too and must not become a phantom file.
    let transcript = the_7zip_listing_header_never_becomes_a_package_entry_cases();
    let mut fields = crate::model::ArchiveEntryFields::default();
    let mut entries = Vec::new();
    for line in transcript
    {
        super::super::parse_archive_listing_line(line, &mut fields, &mut entries);
    }
    fields.flush_into(&mut entries);
    let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
    assert_eq!(paths, vec!["readme.txt"]);
}

/// Cases for `the_7zip_listing_header_never_becomes_a_package_entry`, declared apart from the logic that reads them.
pub(super) fn the_7zip_listing_header_never_becomes_a_package_entry_cases() -> Vec<&'static str>
{
    return vec!["7-Zip 23.01 (x64)", "", "Listing archive: docs.7z", "", "--", "Path = docs.7z", "Type = 7z", "Physical Size = 9", "", "----------", "Path = readme.txt", "Size = 5", "Folder = -", "",];
}
