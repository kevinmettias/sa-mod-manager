//! An uninstall refuses a changed file, another game folder's record, and whatever its dry run refuses.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn refuses_to_remove_a_file_changed_after_install()
{
    let BootstrapFixture { root, source } = test_fixture("changed");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    fs::write(root.join("loader.asi"), b"tampered").fixture("write fixture");
    let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("changed file");
    assert!(error.to_string().contains("changed since the install"));
    assert_eq!(
        fs::read(root.join("loader.asi")).fixture("read tampered"),
        b"tampered"
    );
    remove_fixture_tree(&root);
}

#[test]
fn an_uninstall_never_acts_on_another_game_folder()
{
    // The record stores absolute paths and lives in the game folder's
    // own state, so a copied game folder carries a record naming the
    // original. Uninstalling in the copy restored or removed the
    // original's files and dropped the copy's record.
    let BootstrapFixture { root, source } = test_fixture("other-folder");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    let copy = root.with_file_name(format!(
        "{}-copy",
        root.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("game")
    ));
    let state = state_directory(&root);
    for file in crate::prelude::collect_files_recursive(&state).fixture("list state")
    {
        let relative = file.strip_prefix(&root).fixture("relative");
        let destination = copy.join(relative);
        fs::create_dir_all(destination.parent().fixture("parent")).fixture("create copy");
        fs::copy(&file, &destination).fixture("copy state");
    }
    fs::write(copy.join("loader.asi"), b"loader").fixture("copy loader");

    let uninstall = uninstall_bootstrap(&copy, "m", DryRun::Apply);

    assert!(uninstall.is_err(), "the copied record names another folder's files");
    assert_eq!(fs::read(root.join("loader.asi")).fixture("read original"), b"loader", "the original is untouched");
    remove_fixture_tree(&copy);
    remove_fixture_tree(&root);
}

#[test]
fn an_uninstall_refuses_what_its_dry_run_refuses()
{
    // A real uninstall marked the record in progress before reading it,
    // so it always took the lenient interrupted-install path: a file
    // deleted since the install passed as "unchanged", and the manifest
    // and backups were dropped, while the dry run refused.
    let BootstrapFixture { root, source } = test_fixture("dry-run-agrees");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    fs::remove_file(root.join("loader.asi")).fixture("delete the installed file");

    let checked = uninstall_bootstrap(&root, "m", DryRun::Check);
    let applied = uninstall_bootstrap(&root, "m", DryRun::Apply);

    assert!(checked.is_err(), "the dry run refuses");
    assert!(applied.is_err(), "the uninstall refuses the same file");
    assert!(
        state_directory(&root).join("bootstrap-installs").join("m.json").is_file(),
        "the install record is kept"
    );
    remove_fixture_tree(&root);
}
