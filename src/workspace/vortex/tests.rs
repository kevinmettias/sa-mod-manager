use super::*;

/// Fixture values: the download filenames under judgment are what these name.
const SAMPLE_FILE_ID: u64 = 2760;
const SAMPLE_SECOND_ID: u64 = 18;
const SAMPLE_THIRD_ID: u64 = 14;
const SAMPLE_DOWNLOAD_ID: u64 = 10;
const SAMPLE_RECORD_ID: u64 = 123;
const SAMPLE_DOWNLOAD_COUNT: usize = 2;

#[test]
fn a_nexus_id_whose_page_names_another_mod_is_not_kept()
{
    // The Nexus id is guessed from the file name. When its page named a
    // different mod, the import kept the local name but still saved the
    // guessed id and page URL, so the next metadata refresh pulled in
    // that unrelated mod's title, picture and description.
    let local = ModDisplayRecord {
        title: Some("My Car Pack".to_string()),
        nexus_domain: Some("gta5".to_string()),
        nexus_mod_id: Some(SAMPLE_RECORD_ID),
        page_url: Some(format!("https://www.nexusmods.com/gta5/mods/{SAMPLE_RECORD_ID}")),
        ..Default::default()
    };
    let hosted = ModDisplayRecord {
        title: Some("Completely Different Mod".to_string()),
        ..Default::default()
    };

    let kept = reconcile_hosted_record(local, hosted, "My Car Pack");

    assert_eq!(kept.title.as_deref(), Some("My Car Pack"));
    assert_eq!(kept.nexus_mod_id, None, "the rejected id is not kept");
    assert_eq!(kept.page_url, None, "nor its page");
}

#[test]
fn parses_common_vortex_download_names()
{
    let parsed = parse_vortex_file_name("REFramework-2760-v-1595-1699057950.zip");
    assert_eq!(parsed.display_name, "RE Framework");
    assert_eq!(parsed.nexus_mod_id, Some(SAMPLE_FILE_ID));
    assert_eq!(parsed.version.as_deref(), Some("1595"));

    let parsed =
        parse_vortex_file_name("Ninja Gaiden 2 Black - Mod Loader v1.3.1-18-v-1-3-1-1739338465.zip");
    assert_eq!(parsed.display_name, "Ninja Gaiden 2 Black Mod Loader");
    assert_eq!(parsed.nexus_mod_id, Some(SAMPLE_SECOND_ID));
    assert_eq!(parsed.version.as_deref(), Some("1.3.1")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

    let parsed = parse_vortex_file_name("Prepackaged UE4SS-14-1-0-1738032254.zip");
    assert_eq!(parsed.display_name, "Prepackaged UE4SS");
    assert_eq!(parsed.nexus_mod_id, Some(SAMPLE_THIRD_ID));
    assert_eq!(parsed.version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

    let parsed = parse_vortex_file_name("eternalmodinjector_df86c.zip");
    assert_eq!(parsed.nexus_mod_id, None);
    assert!(parsed.display_name.to_ascii_lowercase().contains("eternalmodinjector"));
}

#[test]
fn hosted_names_are_only_accepted_when_they_resemble_the_download()
{
    assert!(is_name_match(Some("RE Framework"), "RE Framework"));
    assert!(is_name_match(Some("REFramework"), "RE Framework"));
    assert!(is_name_match(Some("Prop Vehicles Project"), "Prop Vehicles Project"));
    assert!(!is_name_match(Some("Some Unrelated Mod"), "Prop Vehicles Project"));
    assert!(!is_name_match(None, "Prop Vehicles Project"));
}

#[test]
fn lists_only_game_buckets_not_extensions_by_default()
{
    let root = test_fixture("list");
    fs::create_dir_all(root.join("downloads").join("gta4")).fixture("create bucket");
    fs::create_dir_all(root.join("downloads").join("site")).fixture("create site");
    fs::write(root.join("downloads").join("gta4").join("Fix-10-1-1700000000.zip"), b"zip")
        .fixture("write download");
    fs::write(root.join("downloads").join("site").join("Extension 12 1 2026.zip"), b"zip")
        .fixture("write extension");
    let downloads =
        list_vortex_downloads_from(&root.join("downloads"), ExtensionFilter::Exclude).fixture("list");
    assert_eq!(downloads.len(), 1);
    let download = downloads.first().fixture("one game download");
    assert_eq!(download.game_id, "gta4");
    assert_eq!(download.nexus_mod_id, Some(SAMPLE_DOWNLOAD_ID));
    let with_extensions =
        list_vortex_downloads_from(&root.join("downloads"), ExtensionFilter::Include).fixture("list extensions");
    assert_eq!(with_extensions.len(), SAMPLE_DOWNLOAD_COUNT);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn dry_run_selects_the_game_bucket_and_reports_the_filename_identity()
{
    let root = test_fixture("dry_run");
    let downloads = root.join("downloads");
    fs::create_dir_all(downloads.join("gta4")).fixture("create bucket");
    fs::write(
        downloads
            .join("gta4")
            .join("Prop Vehicles Project-233008-1.4-1700000000.zip"),
        b"placeholder",
    )
    .fixture("write download");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let report = import_vortex_downloads_from(
        &downloads,
        &game_root,
        &VortexImportOptions {
            vortex_game: Some("gta4".to_string()),
            dry_run: true,
            fetch_metadata: false,
            ..Default::default()
        },
    )
    .fixture("dry run");
    assert_eq!(report.imported, 1);
    let entry = report.entries.first().fixture("one import entry");
    assert_eq!(entry.status, "would import");
    assert_eq!(entry.display_name, "Prop Vehicles Project");
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        entry.mod_id.as_deref(),
        Some("prop_vehicles_project-233008-1.4-1700000000")
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn imports_a_vortex_archive_and_seeds_its_display_name()
{
    use std::io::Write;
    let root = test_fixture("import");
    let downloads = root.join("downloads");
    fs::create_dir_all(downloads.join("gta4")).fixture("create bucket");
    let archive = downloads
        .join("gta4")
        .join("Test Mod-123-1.0-1700000000.zip");
    let file = fs::File::create(&archive).fixture("create zip");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("modloader/TestMod/readme.txt", options)
        .fixture("start zip entry");
    zip.write_all(b"A test mod.").fixture("write zip entry");
    zip.start_file("modloader/TestMod/model.dff", options)
        .fixture("start zip model");
    zip.write_all(b"model").fixture("write zip model");
    zip.finish().fixture("finish zip");

    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let report = import_vortex_downloads_from(
        &downloads,
        &game_root,
        &VortexImportOptions {
            vortex_game: Some("gta4".to_string()),
            dry_run: false,
            fetch_metadata: false,
            ..Default::default()
        },
    )
    .fixture("import");
    assert_eq!(report.imported, 1, "{:?}", report.entries);
    assert_eq!(report.entries.first().map(|entry| entry.display_name.as_str()), Some("Test Mod"));
    let state = state_directory(&game_root);
    let config_path = state.join("mods").join("test_mod-123-1.0-1700000000").join("mod.json");
    assert!(config_path.is_file(), "mod config written");
    let display = read_display_meta(&state);
    let record = display
        .get("test_mod-123-1.0-1700000000")
        .fixture("display record");
    assert_eq!(record.title.as_deref(), Some("Test Mod"));
    assert_eq!(record.version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert_eq!(record.nexus_mod_id, Some(SAMPLE_RECORD_ID));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn test_fixture(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-vortex-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root).fixture("remove old fixture");
    }
    fs::create_dir_all(&root).fixture("create fixture");
    return root;
}
