//! A crashed game, a failed launch, a failed restore and a session that never ran the game: each ends without losing saves.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_game_crash_still_captures_and_keeps_the_saves_in_place()
{
    // What the game saved before it crashed is the set's progress: captured,
    // and left in the save folder rather than undone there.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let outcome = run_managed_save_session(
        BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "native",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        },
        |_session_id| -> Result<(), AppError> {
            fs::write(live.join("GTASAsf1.b"), b"crash-progress").fixture("write");
            Err(AppError::Tool("the game crashed".to_string()))
        },
    )
    .fixture("the session still finalizes");
    assert!(outcome.run.is_err());
    let ended = outcome.ended.fixture("ended");
    assert!(!ended.live_restored);
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"crash-progress");
    let index = read_save_set_index(&root, "main").fixture("index");
    assert!(
        index.revisions.iter().any(|revision| {
            revision.source == "session"
                && revision
                    .roots
                    .iter()
                    .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b"))
        }),
        "progress written before the crash is captured"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn ending_a_session_that_never_ran_the_game_does_not_capture_its_live_saves()
{
    // Recovery captures only a `materialized` session: in `prepared` the
    // set's saves never reached the live folder (or reached it partly),
    // and mid-restore the live folder is a mixture. `end` accepted every
    // unfinalized state and made those live files the set's new active
    // revision, overwriting the profile's progression with shared saves.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    let active_before = read_save_set_index(&root, "main").fixture("index").active;
    fs::write(live.join("GTASAsf1.b"), b"shared player's save").fixture("partial");
    let mut record = read_session(&root, &session.session_id).fixture("read");
    record.state = "prepared".to_string();
    write_session(&root, &record).fixture("write prepared");

    let refused = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore);
    assert!(
        refused.as_ref().is_err_and(|err| err.to_string().contains("recover")),
        "end refuses and names recover: {:?}",
        refused.map(|end| end.captured_revision)
    );
    assert_eq!(
        read_save_set_index(&root, "main").fixture("index").active,
        active_before,
        "the set's active revision is untouched"
    );
    let reports = recover_save_sessions(&root).fixture("recover finishes it");
    let report = reports.first().fixture("the recovered session");
    assert!(report.recovered_revision.is_none());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_restore_failure_leaves_the_session_recoverable()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    // Simulate a lost pre-session snapshot file.
    let pre = pre_root_directory(&root, &session.session_id, 0);
    fs::remove_file(pre.join("GTASAsf1.b")).fixture("remove pre snapshot");
    let error = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore)
        .expect_err("restore failure");
    assert!(format!("{error}").contains("restored"));
    let stored = read_session(&root, &session.session_id).fixture("session");
    assert_eq!(stored.state, "restore-failed");
    assert!(stored.revisions.result.is_some());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_failed_launch_still_finalizes_and_leaves_the_saves_as_they_were()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let outcome = run_managed_save_session(
        BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        },
        |_session_id| -> Result<(), AppError> {
            Err(AppError::Tool("the environment is missing".to_string()))
        },
    )
    .expect("session started");
    assert!(outcome.run.is_err());
    let ended = outcome.ended.expect("session finalized");
    assert!(!ended.live_restored);
    assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"pre", "the set's saves, unchanged");
    fs::remove_dir_all(&root).expect("remove fixture");
}
