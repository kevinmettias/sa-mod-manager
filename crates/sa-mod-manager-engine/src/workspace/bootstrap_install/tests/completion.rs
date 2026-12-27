//! An install puts in what an earlier one of the same mod lacks, and one
//! uninstall still takes out all of it.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;

fn installed_files(root: &Path) -> Vec<(String, Option<String>)>
{
    let record = fs::read_to_string(state_directory(root).join("bootstrap-installs").join("m.json")).fixture("read the record");
    let record: BootstrapManifest = serde_json::from_str(&record).fixture("the record parses");
    let name = |file: &BootstrapManifestFile| return Path::new(&file.destination).file_name().map(|name| return name.to_string_lossy().to_string());
    return record.files.iter().filter_map(|file| return Some((name(file)?, file.backup.clone()))).collect();
}

#[test]
fn a_file_that_the_mod_has_since_is_added_and_goes_with_the_others()
{
    let BootstrapFixture { root, source } = test_fixture("completion");
    fs::write(source.join("a.asi"), b"new-a").fixture("write a loader file");
    fs::write(root.join("a.asi"), b"old-a").fixture("write a file of the game");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    let refused = install_bootstrap(&root, "m", DryRun::Apply).expect_err("nothing is left to install");
    assert!(refused.to_string().contains("already"), "{refused}");

    fs::write(source.join("b.dll"), b"b").fixture("the mod gets another file");
    let changed = |mode: DryRun| {
        let report = install_bootstrap(&root, "m", mode).fixture("complete the install");
        return report.actions.into_iter().map(|action| return (action.destination, action.action)).collect::<Vec<_>>();
    };
    assert_eq!(changed(DryRun::Check), [("b.dll".to_string(), "copied".to_string())]);
    assert!(!root.join("b.dll").exists(), "a dry run writes nothing");
    assert_eq!(changed(DryRun::Apply).len(), 1);
    let files = installed_files(&root);
    assert_eq!(files.iter().map(|(name, _)| return name.as_str()).collect::<Vec<_>>(), ["a.asi", "b.dll"]);

    fs::remove_file(root.join("a.asi")).fixture("somebody deletes a file");
    assert_eq!(changed(DryRun::Apply), [("a.asi".to_string(), "copied".to_string())]);
    assert_eq!(installed_files(&root), files, "the original it replaced is still known");

    uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
    assert_eq!(fs::read(root.join("a.asi")).fixture("read the original"), b"old-a");
    assert!(!root.join("b.dll").exists());
    remove_fixture_tree(&root);
}

#[cfg(windows)]
#[test]
fn an_addition_that_fails_leaves_the_earlier_install_as_it_was()
{
    use std::os::windows::fs::OpenOptionsExt;
    let BootstrapFixture { root, source } = test_fixture("completion-fails");
    fs::write(source.join("a.asi"), b"new-a").fixture("write a loader file");
    fs::write(root.join("a.asi"), b"old-a").fixture("write a file of the game");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    let files = installed_files(&root);
    fs::write(source.join("b.dll"), b"new-b").fixture("the mod gets another file");
    fs::write(root.join("b.dll"), b"old-b").fixture("the game has one of that name");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(rollback::FILE_SHARE_READ)
        .open(root.join("b.dll"))
        .fixture("the game holds it");
    install_bootstrap(&root, "m", DryRun::Apply).expect_err("a held file cannot be replaced");
    drop(held);
    assert_eq!(installed_files(&root), files);
    let status = collect_bootstrap_installs(&root);
    assert!(status.first().is_some_and(|install| return !install.in_progress && install.missing == 0 && install.changed == 0));
    uninstall_bootstrap(&root, "m", DryRun::Apply).fixture("uninstall");
    assert_eq!(fs::read(root.join("a.asi")).fixture("read the original"), b"old-a");
    assert_eq!(fs::read(root.join("b.dll")).fixture("read the game's file"), b"old-b");
    remove_fixture_tree(&root);
}
