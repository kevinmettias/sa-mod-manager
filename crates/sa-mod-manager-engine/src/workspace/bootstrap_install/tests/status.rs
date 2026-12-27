//! The status report counts unchanged, changed and missing files.

use crate::prelude::FixtureValue;
use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn status_reports_unchanged_changed_and_missing_files()
{
    let BootstrapFixture { root, source } = test_fixture("status");
    fs::write(source.join("loader.asi"), b"loader").fixture("write fixture");
    install_bootstrap(&root, "m", DryRun::Apply).fixture("install");
    let statuses = collect_bootstrap_installs(&root);
    let [status] = statuses.as_slice() else {
        panic!("expected one bootstrap install, got {}", statuses.len());
    };
    assert!(!status.in_progress);
    assert_eq!(status.changed, 0);
    assert_eq!(status.missing, 0);

    fs::write(root.join("loader.asi"), b"tampered").fixture("write fixture");
    let statuses = collect_bootstrap_installs(&root);
    assert_eq!(statuses.first().expect("the bootstrap install").changed, 1);

    fs::remove_file(root.join("loader.asi")).fixture("remove fixture");
    let statuses = collect_bootstrap_installs(&root);
    assert_eq!(statuses.first().expect("the bootstrap install").missing, 1);
    remove_fixture_tree(&root);
}
