//! Tests of staging and swapping a mod's library source: stale files go, and a failed import or refused archive leaves the library as it was.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn replace_import_source_removes_stale_files()
{
    let root = test_root("replace_removes_stale");
    let source = root.join("source");
    let staged = root.join(".pending-source-test");
    fs::create_dir_all(&source)
        .expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&staged)
        .expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("old_only.txt"), "old")
        .expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("shared.txt"), "old")
        .expect("the test fixture is created before this assertion reads it");
    fs::write(staged.join("shared.txt"), "new")
        .expect("the test fixture is created before this assertion reads it");
    fs::write(staged.join("new_only.txt"), "new")
        .expect("the test fixture is created before this assertion reads it");

    replace_import_source(&source, &staged, "test_mod")
        .expect("the test fixture is created before this assertion reads it");

    assert!(!source.join("old_only.txt").exists());
    assert_eq!(
        fs::read_to_string(source.join("shared.txt"))
            .expect("the test fixture is created before this assertion reads it"),
        "new"
    );
    assert_eq!(
        fs::read_to_string(source.join("new_only.txt"))
            .expect("the test fixture is created before this assertion reads it"),
        "new"
    );
    assert!(!staged.exists());
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn replace_import_source_restores_old_source_when_new_source_cannot_move()
{
    let root = test_root("replace_restores_old");
    let source = root.join("source");
    let staged = root.join(".missing-pending-source-test");
    fs::create_dir_all(&source)
        .expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("existing.txt"), "old")
        .expect("the test fixture is created before this assertion reads it");

    let result = replace_import_source(&source, &staged, "test_mod");

    assert!(result.is_err());
    assert_eq!(
        fs::read_to_string(source.join("existing.txt"))
            .expect("the test fixture is created before this assertion reads it"),
        "old"
    );
    remove_directory_if_exists(&root)
        .expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_reimport_that_fails_after_the_source_swap_leaves_the_mod_as_it_was()
{
    // The new library source was swapped in before import.json and
    // mod.json were written; a failure after the swap left new files
    // beside a new import.json and the old mod.json, so a run deployed
    // the new files by the old roots. Here the mod.json write fails.
    let root = test_root("import_atomic_swap");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("Pack");
    let payload = package.join("modloader").join("pack");
    fs::create_dir_all(&payload).fixture("create fixture");
    fs::write(payload.join("a.dff"), b"v1").fixture("write fixture");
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
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )
    .fixture("import v1");
    let state = state_directory(&game_root);
    let library = state.join("library").join("pack");
    let manifest_v1 = fs::read(library.join("import.json")).fixture("read import.json");

    fs::write(payload.join("a.dff"), b"v2-changed").fixture("write v2");
    fs::write(payload.join("b.dff"), b"new").fixture("write v2");
    let config = state.join("mods").join("pack").join("mod.json");
    let set_read_only = |read_only: bool| {
        let mut permissions = fs::metadata(&config).fixture("stat").permissions();
        // the test toggles read-only to model a locked config, and clippy's lint targets production permission changes rather than fixture setup
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(read_only);
        fs::set_permissions(&config, permissions).fixture("set permissions");
    };
    set_read_only(true);

    import_package_with_options(
        &package,
        &options,
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )
        .expect_err("the mod.json write fails");
    set_read_only(false);

    assert_eq!(
        fs::read(library.join("source").join("modloader").join("pack").join("a.dff"))
            .fixture("read library source"),
        b"v1",
        "the previous library source is back"
    );
    assert!(!library.join("source").join("modloader").join("pack").join("b.dff").exists());
    assert_eq!(
        fs::read(library.join("import.json")).fixture("read import.json"),
        manifest_v1,
        "import.json describes the source that is in place"
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}

/// The refused zip entries: one ordinary name and one device name.
pub(super) const SAMPLE_REFUSED_IMPORT_FILES: [(&str, &[u8]); 2] =
    [("refused.asi", b"asi"), ("NUL.ini", b"device")];

#[test]
fn a_refused_first_import_leaves_no_library_folder()
{
    // An import creates `library/<id>` before it extracts into it. When the
    // archive was refused (an unsafe entry, a broken file) the empty folder
    // stayed, and doctor reported a library folder with no manifest for a
    // mod that never existed.
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in SAMPLE_REFUSED_IMPORT_FILES
    {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .fixture("start entry");
        zip.write_all(bytes).fixture("write entry");
    }
    let root = test_root("refused_first_import");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let package = root.join("refused.zip");
    fs::write(&package, zip.finish().fixture("finish zip").into_inner()).fixture("write package");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    let refused = import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep);

    assert!(refused.is_err(), "the unsafe archive is refused");
    let library = state_directory(&game_root).join("library").join("refused");
    assert!(!library.exists(), "no library folder is left for a mod that was never imported");
    remove_directory_if_exists(&root).fixture("remove fixture");
}
