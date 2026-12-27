//! A failed install restores the files it already changed and leaves no record behind.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;

#[cfg(windows)]
pub(super) const FILE_SHARE_READ: u32 = 0x1;

#[cfg(windows)]
#[test]
fn a_failed_install_restores_earlier_files_and_leaves_no_manifest()
{
    use std::os::windows::fs::OpenOptionsExt;
    let BootstrapFixture { root, source } = test_fixture("failure");
    fs::write(source.join("a.asi"), b"new-a").fixture("write fixture");
    fs::write(source.join("b.asi"), b"new-b").fixture("write fixture");
    fs::write(root.join("a.asi"), b"old-a").fixture("write fixture");
    fs::write(root.join("b.asi"), b"old-b").fixture("write fixture");
    // The game holds `b.asi` open without delete sharing, so it cannot be
    // replaced. (A read-only original no longer fails an install.)
    let locked = root.join("b.asi");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&locked)
        .fixture("the game holds the file");

    install_bootstrap(&root, "m", DryRun::Apply)
        .expect_err("writing over a held destination fails the install");

    assert_eq!(
        fs::read(root.join("a.asi")).fixture("the test fixture is created before this assertion reads it"),
        b"old-a",
        "an earlier overwritten file is restored"
    );
    assert_eq!(
        fs::read(&locked).fixture("the test fixture is created before this assertion reads it"),
        b"old-b",
        "the held original is untouched"
    );
    assert!(!state_directory(&root)
        .join("bootstrap-installs")
        .join("m.json")
        .exists());
    assert!(!state_directory(&root)
        .join("bootstrap-backups")
        .join("m")
        .exists());
    for entry in fs::read_dir(&root).fixture("the test fixture is created before this assertion reads it").flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        assert!(
            !name.contains(".sa-tmp") && !name.contains(".staging-"),
            "staging file left behind: {name}"
        );
    }
    drop(held);
    remove_fixture_tree(&root);
}
