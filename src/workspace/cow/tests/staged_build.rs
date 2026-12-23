//! Tests of the staged build: staging cleanup, progress reports and a retry after an interrupted build.

use super::super::staged_build::{StagingCleanup, remove_interrupted_staging};
use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_failed_build_staging_tree_is_removed()
{
    let root = fixture();
    let staging = deployment_directory(&root, "p").join(".building-test");
    fs::create_dir_all(&staging).fixture("staging");
    fs::write(staging.join("partial.bin"), b"partial").fixture("partial");
    {
        let _cleanup = StagingCleanup {
            path: staging.clone(),
            armed: true,
        };
    }
    assert!(!staging.exists(), "an armed guard removes the partial tree");

    fs::create_dir_all(&staging).fixture("staging again");
    {
        let mut cleanup = StagingCleanup {
            path: staging.clone(),
            armed: true,
        };
        cleanup.armed = false;
    }
    assert!(staging.exists(), "a successful build keeps its moved tree");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn build_reports_file_progress_to_the_caller()
{
    let root = fixture();
    // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
    let seen = std::cell::RefCell::new(Vec::new());
    let callback = |progress: CowBuildProgress| {
        seen.borrow_mut().push(progress);
    };
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    let callback_ref: &dyn Fn(CowBuildProgress) = &callback;
    let report = build_environment_with_options_and_progress(
        &root,
        "p",
        CowBuildOptions::default(),
        Some(callback_ref),
    )
    .fixture("build");
    let seen = seen.into_inner();
    assert!(seen.iter().any(|progress| progress.phase == crate::model::CowBuildPhase::Base));
    assert!(seen.iter().any(|progress| progress.phase == crate::model::CowBuildPhase::Overlay));
    let last = seen.last().fixture("progress was reported");
    assert_eq!(last.phase, crate::model::CowBuildPhase::Finalizing);
    assert_eq!(last.files_done, last.files_total);
    assert!(last.files_total >= report.stats.base.files);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_interrupted_build_manifest_does_not_block_a_retry()
{
    let root = fixture();
    let deployments = deployment_directory(&root, "p");
    fs::create_dir_all(&deployments).expect("create deployments");
    // A build writes the manifest before renaming staging into place. A
    // crash in that window leaves a manifest whose root never appeared.
    fs::write(
        deployments.join("environment.json"),
        "{\"version\":1,\"partial\":true}",
    )
    .expect("write interrupted manifest");
    let report = build_environment(&root, "p").expect("build after interruption");
    assert!(Path::new(&report.environment_root).is_dir());
    let manifest = read_manifest(&root, "p")
        .expect("read manifest")
        .expect("manifest exists");
    assert_eq!(manifest.recipe_sha256, report.recipe_sha256);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[cfg(windows)]
#[test]
fn a_stopped_build_staging_tree_is_removed_at_once_and_a_live_one_kept()
{
    // A build stopped part way (Steam's Stop during a minutes-long copy of
    // the game) left its partial tree, many gigabytes, for an hour: only
    // age told a dead build from a live one. The folder names its process.
    let root = fixture();
    let deployments = deployment_directory(&root, "p");
    let mut gone = Command::new(env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string()))
        .args(["/C", "exit", "0"])
        .spawn()
        .fixture("a builder that has gone");
    let gone_pid = gone.id();
    gone.wait().fixture("it has exited");
    // An open handle keeps an exited process openable by its id.
    drop(gone);
    let stopped = deployments.join(format!(".building-p-{gone_pid}-{}", unix_now()));
    let live = deployments.join(format!(".building-p-{}-{}", std::process::id(), unix_now()));
    for folder in [&stopped, &live]
    {
        fs::create_dir_all(folder).fixture("a staging tree");
        fs::write(folder.join("partial.img"), b"part").fixture("a partial copy");
    }

    remove_interrupted_staging(&deployments, "p");

    assert!(!stopped.exists(), "the stopped build's tree is removed");
    assert!(live.exists(), "a live build keeps its tree");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
