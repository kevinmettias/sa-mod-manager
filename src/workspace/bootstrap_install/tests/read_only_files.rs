//! Read-only sources and read-only game files install, uninstall and get their attribute back.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn a_read_only_source_file_can_still_be_uninstalled()
{
    // Archives (7z, rar) and copied folders can carry the read-only
    // attribute. Deploying such a file must not leave a destination the
    // manager can no longer remove or restore its original over.
    let BootstrapFixture { root, source } = test_fixture("read-only-source");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    fs::write(source.join("d3d9.dll"), b"new").fixture("write fixture");
    fs::write(root.join("d3d9.dll"), b"original").fixture("write fixture");
    for name in a_read_only_source_file_can_still_be_uninstalled_cases()
    {
        let path = source.join(name);
        let mut permissions = fs::metadata(&path).fixture("read fixture").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).fixture("mark fixture read-only");
    }

    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    assert_eq!(fs::read(root.join("loader.asi")).fixture("read dest"), b"loader");
    let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply)
        .fixture("the manager can undo its own deployment of a read-only source");

    assert!(!root.join("loader.asi").exists(), "the new file is removed");
    assert_eq!(
        fs::read(root.join("d3d9.dll")).fixture("read restored"),
        b"original",
        "the overwritten original is restored"
    );
    assert_eq!(uninstall.actions.len(), SAMPLE_ACTION_COUNT);
    remove_fixture_tree(&root);
}

/// Cases for `a_read_only_source_file_can_still_be_uninstalled`, declared apart from the logic that reads them.
pub(super) fn a_read_only_source_file_can_still_be_uninstalled_cases() -> Vec<&'static str>
{
    return vec!["loader.asi", "d3d9.dll"];
}

#[test]
fn a_read_only_game_file_is_replaced_and_given_back_read_only()
{
    // Files copied from a game disc keep the read-only attribute, and the
    // ASI loader replaces one of them (`vorbisFile.dll`). Windows refuses
    // to rename over a read-only file, so `bootstrap-install` failed with
    // "Access is denied"; a run already clears the attribute to replace a
    // file and gives it back when it restores the original.
    let BootstrapFixture { root, source } = test_fixture("read-only-destination");
    fs::write(source.join("d3d9.dll"), b"new").fixture("write fixture");
    let dest = root.join("d3d9.dll");
    fs::write(&dest, b"original").fixture("write fixture");
    let mut permissions = fs::metadata(&dest).fixture("read fixture").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&dest, permissions).fixture("mark the original read-only");

    install_bootstrap(&root, "m", DryRun::Apply).fixture("install over the read-only original");
    assert_eq!(fs::read(&dest).fixture("read dest"), b"new");
    uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");

    assert_eq!(fs::read(&dest).fixture("read restored"), b"original");
    assert!(fs::metadata(&dest).fixture("stat").permissions().readonly(), "the original is read-only again");
    sa_mod_manager_file_system::clear_read_only(&dest).fixture("let the fixture go");
    remove_fixture_tree(&root);
}
