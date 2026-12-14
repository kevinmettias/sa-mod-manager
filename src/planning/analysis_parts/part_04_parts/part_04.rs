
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

/// Of builds offered side by side for each architecture (`x86/` beside
/// `x64/`), only the one the game's executable runs is no choice: it installs,
/// and the other stays offered. Whatever rule made them choices (variant names,
/// shared file names), installing neither left the mod installing nothing.
fn release_own_architecture_build(adapter: Option<GameAdapterId>, state: &mut EntryClassificationState)
{
    let Some(adapter) = adapter else {
        return;
    };
    let wanted_64_bit = adapter.is_64_bit_game();
    let mut released = Vec::new();
    for option in &state.option_roots
    {
        if folder_build_bitness(option) != Some(wanted_64_bit)
        {
            continue;
        }
        let parent = option.rsplit_once('/').map_or("", |(parent, _name)| parent);
        let siblings = state.option_roots.iter().filter(|other| {
            let other_parent = other.rsplit_once('/').map_or("", |(parent, _name)| parent);
            return other_parent == parent && *other != option;
        });
        let mut other_builds = siblings.map(|other| folder_build_bitness(other));
        let paired = other_builds.clone().any(|bitness| bitness == Some(!wanted_64_bit));
        let alone = !other_builds.any(|bitness| bitness == Some(wanted_64_bit));
        if paired && alone
        {
            released.push(option.clone());
        }
    }
    if released.is_empty()
    {
        return;
    }
    for option in &released
    {
        state.option_roots.remove(option);
    }
    let width = if wanted_64_bit { "64" } else { "32" };
    state.context_hints.insert(format!(
        "the {width}-bit build matches the game's executable and installs; the other build stays an option"
    ));
}

/// Whether a folder's name marks a 64-bit build (`x64`, `Win64`, `64 bit`) or
/// a 32-bit one (`x86`, `Win32`, `32-bit`); `None` when it marks neither.
fn folder_build_bitness(folder: &str) -> Option<bool>
{
    let name = folder.rsplit('/').next().unwrap_or(folder).to_ascii_lowercase();
    let tokens: Vec<&str> = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    let says = |markers: &[&str], width: &str| {
        let marked = tokens.iter().any(|token| markers.contains(token));
        let spelled = tokens.windows(BITNESS_WORDS).any(|pair| pair == [width, "bit"]);
        return marked || spelled;
    };
    let is_64 = says(&["x64", "win64", "amd64"], "64");
    let is_32 = says(&["x86", "x32", "win32"], "32");
    if is_64 == is_32
    {
        return None;
    }
    return Some(is_64);
}

/// `64 bit`: a width followed by the word "bit".
const BITNESS_WORDS: usize = 2;

/// Sibling folders holding the same payload, file for file (`Chrome/wheels.dff`
/// beside `Black/wheels.dff`), are versions of one thing whatever their names.
/// San Andreas loads mod files by name (`ModLoader`, CLEO), so installed together
/// both copies load and which one the game shows is chance: each becomes an
/// option group, skipped until included. Documentation, uninstall trees and
/// data files `ModLoader` merges are no payload, and a conditional add-on stays
/// optional on its own. Other games tell content apart by folder too (two GTA V
/// `dlcpacks/<name>/dlc.rpf` are two add-ons), so the rule is San Andreas's.
fn mark_identical_payload_siblings(
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
    state: &mut EntryClassificationState,
)
{
    if adapter != Some(GameAdapterId::GtaSa)
    {
        return;
    }
    // Each folder's payload, relative to the folder.
    let mut payloads: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        if !is_name_matched_payload(&path)
        {
            continue;
        }
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        for depth in 1..parts.len()
        {
            let (Some(folder), Some(rest)) = (parts.get(..depth), parts.get(depth..)) else {
                continue;
            };
            let relative = rest.join("/").to_ascii_lowercase();
            payloads.entry(folder.join("/")).or_default().insert(relative);
        }
    }
    let mut versions: BTreeMap<(String, BTreeSet<String>), Vec<String>> = BTreeMap::new();
    for (folder, payload) in payloads
    {
        let (parent, name) = folder.rsplit_once('/').unwrap_or(("", folder.as_str()));
        if is_conditional_folder_name(&name.to_ascii_lowercase())
        {
            continue;
        }
        versions.entry((parent.to_string(), payload)).or_default().push(folder.clone());
    }
    // Folders another rule already offers as a choice keep that rule's hint.
    let alternatives: Vec<String> = versions
        .into_values()
        .filter(|folders| folders.len() >= MIN_EFFECTIVE)
        .flatten()
        .filter(|folder| !state.option_roots.contains(folder))
        .collect();
    if alternatives.is_empty()
    {
        return;
    }
    state.option_roots.extend(alternatives);
    state.context_hints.insert(
        "sibling folders hold the same files; they are versions of one mod — include one".to_string(),
    );
}

/// Whether a package file is payload San Andreas loads by its name: not
/// documentation, not an uninstall tree, not a data file `ModLoader` merges.
fn is_name_matched_payload(path: &str) -> bool
{
    return !is_documentation_path(path)
        && !is_uninstall_path(path)
        && !crate::planning::is_mergeable_game_resource_file(path);
}

/// Whether the line holds `token` as whole words. A one-word token is one of
/// the line's words; a phrase (`infernus txd`, how `infernus.txd` reads once
/// punctuation is normalized) stands between spaces, and the line's own start
/// and end count as spaces: a phrase that began or ended the line was missed.
fn has_line_token(needle: LineNeedle<'_>) -> bool
{
    let line = needle.line;
    let token = needle.needle;
    return line
        .split_whitespace()
        .map(trim_name_edges)
        .any(|part| part == token)
        || format!(" {line} ").contains(&format!(" {token} "));
}

/// A package folder listed as a program reading it sees it, the way the
/// import copies it into the library: a folder reached through a junction or
/// link is listed, with its files, under the link's path. A folder already
/// listed (a link back to an ancestor) is not entered again, and a dangling
/// link is left out.
struct FolderListing<'a>
{
    root: &'a Path,
    visited: BTreeSet<PathBuf>,
    entries: Vec<PackageEntry>,
}

fn list_folder_entries_inner(dir: &Path, listing: &mut FolderListing<'_>) -> Result<(), AppError>
{
    let Ok(canonical) = fs::canonicalize(dir) else {
        return Ok(());
    };
    if !listing.visited.insert(canonical)
    {
        return Ok(());
    }
    for entry in fs::read_dir(dir)?
    {
        let path = entry?.path();
        // `fs::metadata` follows a link; a dangling one has none.
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        let package_entry = package_entry_from_folder(listing.root, &path, &metadata);
        listing.entries.push(package_entry);
        if metadata.is_dir()
        {
            list_folder_entries_inner(&path, listing)?;
        }
    }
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
