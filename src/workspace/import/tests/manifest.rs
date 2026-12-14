//! Tests that an import manifest reads back from any valid JSON layout.

use super::*;

/// Fixture values: the import manifest/plan under judgment is what these name.
pub(super) const SAMPLE_IMPORTED_UNIX: u64 = 1234;

pub(super) const SAMPLE_ENTRY_COUNT: usize = 9;

pub(super) const SAMPLE_OPERATION_COUNT: usize = 7;

#[test]
fn read_import_manifest_tolerates_minified_and_reordered_json()
{
    let root = test_root("import_manifest_minified");
    // Minified, fields reordered, whitespace stripped — the old
    // one-field-per-line parser would have yielded zeros for all of these.
    let path = root.join("import.json");
    fs::write(
        &path,
        r#"{"operation_count":7,"id":"minified_mod","imported_unix":1234,"version":1,"entry_count":9,"package":"pkg.7z"}"#,
    )
    .expect("the test fixture is created before this assertion reads it");

    let manifest = read_import_manifest(&path)
        .expect("the test fixture is created before this assertion reads it");

    assert_eq!(manifest.id, "minified_mod");
    assert_eq!(manifest.imported_unix, SAMPLE_IMPORTED_UNIX);
    assert_eq!(manifest.entry_count, SAMPLE_ENTRY_COUNT);
    assert_eq!(manifest.operation_count, SAMPLE_OPERATION_COUNT);
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}
