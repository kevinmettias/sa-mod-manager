
/// Strip quotes and punctuation from a word's edges so a quoted folder name
/// still matches: readmes write `"models"`, `'models'`, `(models)` and, in a
/// file decoded from a legacy codepage, `�models�`. Dots, dashes and
/// underscores stay: they are part of folder names such as `-Main` or
/// `v1.0.2`.
fn trim_name_edges(part: &str) -> &str
{
    return part.trim_matches(|character: char| {
        !(character.is_alphanumeric() || character == '_' || character == '-' || character == '.')
    });
}

fn list_folder_entries_inner(
    root: &Path,
    dir: &Path,
    entries: &mut Vec<PackageEntry>,
) -> Result<(), AppError>
{
    for entry in fs::read_dir(dir)?
    {
        let entry = entry?;
        // Recording every entry is the loop's job; only a directory needs to be
        // descended into, and `entry.path()` gives that path without a binding.
        push_folder_entry(root, &entry, entries)?;
        let metadata = entry.metadata()?;
        if metadata.is_dir()
        {
            list_folder_entries_inner(root, &entry.path(), entries)?;
        }
    }
    return Ok(());
}

fn push_folder_entry(
    root: &Path,
    entry: &fs::DirEntry,
    entries: &mut Vec<PackageEntry>,
) -> Result<(), AppError>
{
    let path = entry.path();
    let metadata = entry.metadata()?;
    let package_entry = package_entry_from_folder(root, &path, &metadata);
    entries.push(package_entry);
    return Ok(());
}

fn package_entry_from_folder(root: &Path, path: &Path, metadata: &fs::Metadata) -> PackageEntry
{
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let size = if metadata.is_file() {
        metadata.len()
    } else {
        0
    };
    return PackageEntry {
        path: rel,
        size,
        is_dir: metadata.is_dir(),
    };
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    include!("../part_04_tests_01.rs");
    include!("../part_04_tests_02.rs");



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
            super::parse_archive_listing_line(line, &mut fields, &mut entries);
        }
        fields.flush_into(&mut entries);
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, vec!["readme.txt"]);
    }


    /// Cases for `the_7zip_listing_header_never_becomes_a_package_entry`, declared apart from the logic that reads them.
    fn the_7zip_listing_header_never_becomes_a_package_entry_cases() -> Vec<&'static str>
    {
        return vec!["7-Zip 23.01 (x64)", "", "Listing archive: docs.7z", "", "--", "Path = docs.7z", "Type = 7z", "Physical Size = 9", "", "----------", "Path = readme.txt", "Size = 5", "Folder = -", "",];
    }
    #[test]
    fn a_stale_readme_naming_an_absent_folder_is_not_applied()
    {
        let root = test_root("stale_readme_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("ehi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Installation:\nExtract the folder \"EHI\" to your Modloader folder.\n",
                ),
                (
                    "Readme (original).txt",
                    "Installation:\nDrag all files from the \"GTA San Andreas\" folder to the root game folder.\n",
                ),
                ("EHI/CLEO/script.cs", "script"),
                ("EHI/map.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let stale = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag all files"))
            .expect("the stale sentence is recorded");
        assert!(
            stale.source.is_none() && stale.target.is_none(),
            "a folder from an older version is not borrowed from this package"
        );
        assert!(
            stale.confidence < crate::settings::readme_auto_confidence(),
            "the stale sentence is not auto-applied: {}",
            stale.confidence
        );
        let primary = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("extract the folder"))
            .expect("the current sentence is parsed");
        assert_eq!(primary.target.as_deref(), Some("modloader"));
        assert!(
            primary
                .source
                .as_deref()
                .is_some_and(|source| source.ends_with("EHI")),
            "the folder this package actually contains is the source: {:?}",
            primary.source
        );
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| {
                operation.source_root.ends_with("EHI")
                    && operation.target_root.starts_with(root.join("modloader"))
            }),
            "the author's ModLoader placement stands: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.ends_with("EHI")
                    || operation.target_root != root),
            "the stale root placement is not applied"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
}
