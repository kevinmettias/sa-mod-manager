//! Tests of importing archives: options inside a nested archive, and Mac-zipped packages with resource forks.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn all_options_reaches_the_options_of_an_archive_inside_the_package()
{
    // outer.zip holds only inner.zip. `--all-options` collected the
    // options of the outer archive (none); after extraction the package
    // was re-analysed, but the inner archive's Optional/ was planned
    // without being included, so --all-options left it out.
    use std::io::Write;
    let zip_bytes = |entries: &[(&str, &[u8])]| -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in entries
        {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .fixture("start entry");
            zip.write_all(bytes).fixture("write entry");
        }
        return zip.finish().fixture("finish zip").into_inner();
    };
    let root = test_root("all_options_nested");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let inner = zip_bytes(&[
        ("CLEO/main.cs", b"main"),
        ("Optional/CLEO/extra.cs", b"extra"),
    ]);
    let package = root.join("outer.zip");
    fs::write(&package, zip_bytes(&[("inner.zip", &inner)])).fixture("write package");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    import_package_with_options(
        &package,
        &options,
        OptionSelection::IncludeAll,
        RootRefresh::Keep,
    )
    .fixture("import");

    let config = read_mod_config_json(
        &state_directory(&game_root).join("mods").join("outer").join("mod.json"),
    )
    .fixture("read config");
    assert!(
        config
            .included_options
            .iter()
            .any(|option| option.to_ascii_lowercase().contains("optional")),
        "included: {:?}, available: {:?}",
        config.included_options,
        config.available_options
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}

/// The zip entries the Mac-zipped fixture writes.
pub(super) const SAMPLE_MAC_RESOURCE_FILES: [(&str, &[u8]); 5] = [
    ("CLEO/speed.cs", b"script"),
    ("models/car.dff", b"dff"),
    ("models/.DS_Store", b"finder"),
    ("__MACOSX/CLEO/._speed.cs", b"\x00\x05\x16\x07fork"),
    ("__MACOSX/models/._car.dff", b"\x00\x05\x16\x07fork"),
];

#[test]
fn an_archive_zipped_on_a_mac_installs_none_of_its_resource_forks()
{
    // Finder's Compress adds `__MACOSX/` with an AppleDouble `._name` for
    // every file. The planner read `__MACOSX/CLEO` as a second CLEO root,
    // so `._speed.cs`, a resource fork, was deployed into CLEO/ where CLEO
    // loads every `.cs` as a script; whole-package roots carried the rest.
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in SAMPLE_MAC_RESOURCE_FILES
    {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .fixture("start entry");
        zip.write_all(bytes).fixture("write entry");
    }
    let root = test_root("mac_resource_forks");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("speedo.zip");
    fs::write(&package, zip.finish().fixture("finish zip").into_inner()).fixture("write package");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
        .fixture("import");

    let config = read_mod_config_json(
        &state_directory(&game_root).join("mods").join("speedo").join("mod.json"),
    )
    .fixture("read config");
    let sources: Vec<&str> = config.install_roots.iter().map(|root| root.source.as_str()).collect();
    assert!(
        sources.iter().any(|source| source.eq_ignore_ascii_case("CLEO")),
        "the real script still installs: {sources:?}"
    );
    assert!(
        !sources.iter().any(|source| source.to_ascii_lowercase().contains("__macosx")),
        "no root installs the resource forks: {sources:?}"
    );
    let source = state_directory(&game_root).join("library").join("speedo").join("source");
    assert!(source.join("CLEO").join("speed.cs").is_file());
    assert!(!source.join("__MACOSX").exists(), "the library keeps no resource forks");
    assert!(!source.join("models").join(".DS_Store").exists(), "nor Finder's folder metadata");
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_mac_zipped_package_holding_an_archive_imports()
{
    // Finder writes a resource fork for every file, the inner archive's
    // included: `__MACOSX/._inner.zip` is AppleDouble data with a .zip
    // name. Nested extraction unpacks every archive in the package, so it
    // tried to unpack that fork and the import failed.
    use std::io::Write;
    let zip_bytes = |entries: &[(&str, &[u8])]| -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in entries
        {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .fixture("start entry");
            zip.write_all(bytes).fixture("write entry");
        }
        return zip.finish().fixture("finish zip").into_inner();
    };
    let inner = zip_bytes(&[("CLEO/speed.cs", b"script")]);
    let root = test_root("mac_nested_fork");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("speedo.zip");
    fs::write(
        &package,
        zip_bytes(&[
            ("inner.zip", &inner),
            ("__MACOSX/._inner.zip", b"\x00\x05\x16\x07 Mac OS X        resource fork"),
        ]),
    )
    .fixture("write package");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
        .fixture("a Mac-zipped package holding an archive imports");

    let source = state_directory(&game_root).join("library").join("speedo").join("source");
    assert!(source.join("CLEO").join("speed.cs").is_file(), "the inner archive's content is there");
    assert!(!source.join("__MACOSX").exists());
    remove_directory_if_exists(&root).fixture("remove fixture");
}
