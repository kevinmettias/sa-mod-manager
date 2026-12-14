//! An install followed by an uninstall gives back exactly the game root it started from.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn installs_and_uninstalls_a_new_runtime_file()
{
    let BootstrapFixture { root, source } = test_fixture("new");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    assert_eq!(install.actions.len(), 1);
    assert_eq!(install.actions[0].action, "copied");
    assert_eq!(fs::read(root.join("loader.asi")).fixture("read dest"), b"loader");
    assert!(state_directory(&root)
        .join("bootstrap-installs")
        .join("m.json")
        .is_file());

    let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
    assert_eq!(uninstall.actions[0].action, "removed");
    assert!(!root.join("loader.asi").exists());
    assert!(!state_directory(&root)
        .join("bootstrap-installs")
        .join("m.json")
        .exists());
    remove_fixture_tree(&root);
}

#[test]
fn restores_an_overwritten_destination()
{
    let BootstrapFixture { root, source } = test_fixture("restore");
    fs::write(source.join("d3d9.dll"), b"new").fixture("write fixture");
    fs::write(root.join("d3d9.dll"), b"original").fixture("write fixture");
    let install = install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    assert_eq!(install.actions[0].action, "overwritten");
    assert!(install.actions[0].backup.is_some());
    assert_eq!(fs::read(root.join("d3d9.dll")).fixture("read dest"), b"new");

    let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
    assert_eq!(uninstall.actions[0].action, "restored");
    assert_eq!(
        fs::read(root.join("d3d9.dll")).fixture("read restored"),
        b"original"
    );
    remove_fixture_tree(&root);
}
