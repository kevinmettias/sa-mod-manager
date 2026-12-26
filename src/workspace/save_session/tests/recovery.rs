//! Recovering interrupted sessions from each durable journal state, and the terminal finalized state.

use crate::prelude::FixtureValue;
use super::super::super::save_sets::{
    NewSaveSetSource, capture_save_set_with_options, create_save_set, manifest_differences, manifest_for_root,
};
use super::*;

#[test]
fn recovery_captures_progress_and_leaves_it_in_place()
{
    // The session's saves stay in the save folder, as an ended session's do:
    // putting the pre-session saves back undid the game's progress there.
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
    // The game writes a new save, then the manager "crashes".
    fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");
    let reports = recover_save_sessions(&root).fixture("recover");
    assert_eq!(reports.len(), 1);
    let report = reports.first().fixture("the recovered session");
    assert!(!report.live_restored);
    assert_eq!(fs::read(live.join("GTASAsf3.b")).fixture("read progress"), b"progress");
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
    let index = read_save_set_index(&root, "main").fixture("index");
    let recorded = index.last_live.clone().fixture("the folder's saves are recorded");
    let live_now = manifest_for_root(&root, &live, "saves").fixture("live manifest");
    assert!(manifest_differences(&recorded, &[live_now]).is_empty(), "the next session sees no outside change");
    assert!(index
        .revisions
        .iter()
        .any(|revision| revision.id == report.recovered_revision.clone().fixture("the test fixture is present")));
    let recovered = read_session(&root, &session.session_id).fixture("session");
    assert_eq!(recovered.state, "finalized");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn recovery_captures_progress_when_the_shared_folder_started_empty()
{
    // A fresh install (or a player who only plays managed) has an empty
    // shared save folder. Its pre-session snapshot holds no files, so no
    // snapshot directory was created and recovery took "no snapshot" to
    // mean "nothing to do": the session's progress never reached the set.
    let SessionFixture { root, live } = fixture();
    fs::remove_file(live.join("GTASAsf1.b")).fixture("empty the shared folder");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Empty(&roots))
        .fixture("create an empty set");
    begin_save_session(BeginSaveSession {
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
    fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");

    let reports = recover_save_sessions(&root).fixture("recover");
    assert_eq!(reports.len(), 1);
    let report = reports.first().fixture("the recovered session");
    assert!(
        report.recovered_revision.is_some(),
        "the session's progress is captured: {:?}",
        report.notes
    );
    // There is nothing to give back: the folder is the set's from now on.
    assert!(!report.live_restored);
    assert_eq!(fs::read(live.join("GTASAsf3.b")).fixture("the save stays"), b"progress");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn recovery_of_an_older_empty_session_without_a_snapshot_directory_still_captures()
{
    // A session an earlier version began over an empty folder has no
    // snapshot directory at all; its recorded manifests say it was empty.
    let SessionFixture { root, live } = fixture();
    fs::remove_file(live.join("GTASAsf1.b")).fixture("empty the shared folder");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Empty(&roots))
        .fixture("create an empty set");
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
    fs::remove_dir_all(session_directory(&root, &session.session_id).join("pre"))
        .fixture("drop the snapshot directory an older version never wrote");
    let mut record = read_session(&root, &session.session_id).fixture("read");
    record.live_owned = false;
    write_session(&root, &record).fixture("nor did it record who holds the folder");
    fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");

    let reports = recover_save_sessions(&root).fixture("recover");
    let report = reports.first().fixture("the recovered session");
    assert!(report.recovered_revision.is_some(), "{:?}", report.notes);
    assert!(report.live_restored, "such a session put the folder back");
    assert!(!live.join("GTASAsf3.b").exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_finalized_session_cannot_transition_again()
{
    let SessionFixture { root, live } = fixture();
    let mut record = session_record(&root, "s", &live, "finalized");
    assert!(record
        .transition(SessionState::Captured)
        .is_err());
    assert!(record.transition(SessionState::Finalized).is_ok());
    assert_eq!(record.state, "finalized");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn recovery_handles_every_durable_session_state()
{
    for (state, expect_capture) in recovery_handles_every_durable_session_state_cases()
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
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.state = state.to_string();
        if matches!(state, "captured" | "restoring" | "restore-failed")
        {
            // These states follow a completed capture; record one so the
            // journal matches what the interruption would have left.
            let captured = capture_save_set_with_options(CaptureRequest {
                game_root: &root,
                name: "main",
                roots: &roots,
                reason: "managed session end",
                source: "session",
                make_active: true,
                options: CaptureOptions {
                    parent_override: Some(&session.revision),
                    revision_id: None,
                },
            })
            .fixture("capture");
            record.revisions.result = Some(captured.id);
        }
        write_session(&root, &record).fixture("write state");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1, "{state}");
        let report = reports.first().fixture("the recovered session");
        // A session that ran the game, or captured exactly what the folder
        // holds, keeps its saves there; a swap or restore cut short leaves a
        // mixture, which the pre-session saves replace.
        let keeps = matches!(state, "materialized" | "captured");
        assert_eq!(report.live_restored, !keeps, "{state}");
        // A `prepared` session never ran the game: what it did not write was
        // saved since. It stays, and the set keeps it too.
        let expected: &[u8] = if keeps || state == "prepared" { b"progress" } else { b"pre" };
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), expected, "{state}");
        let index = read_save_set_index(&root, "main").fixture("index");
        let recovered = index
            .revisions
            .iter()
            .filter(|revision| revision.source == "recovered")
            .count();
        assert_eq!(recovered, usize::from(expect_capture), "{state}");
        assert!(active_session(&root).is_none(), "{state} is finalized");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

/// Cases for `recovery_handles_every_durable_session_state`, declared apart from the logic that reads them.
pub(super) fn recovery_handles_every_durable_session_state_cases() -> Vec<(&'static str, bool)>
{
    return vec![ ("prepared", true), ("materialized", true), ("captured", false), ("restoring", false), ("restore-failed", false),];
}

#[test]
fn recovery_adopts_a_capture_recorded_before_the_crash()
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
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
    let capture_id = format!("session-{}-test", safe_name(&session.session_id));
    let captured = capture_save_set_with_options(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "managed session end",
        source: "session",
        make_active: true,
        options: CaptureOptions {
            parent_override: Some(&session.revision),
            revision_id: Some(&capture_id),
        },
    })
    .fixture("capture");
    assert_eq!(captured.id, capture_id);
    let before = read_save_set_index(&root, "main")
        .fixture("index")
        .revisions
        .len();

    // Crash after the capture was written but before the session journal
    // recorded the result.
    let mut record = read_session(&root, &session.session_id).fixture("read");
    record.state = "materialized".to_string();
    record.pending_capture_id = Some(capture_id.clone());
    write_session(&root, &record).fixture("write interrupted state");

    let reports = recover_save_sessions(&root).fixture("recover");
    let report = reports.first().fixture("the recovered session");
    assert_eq!(
        report.recovered_revision.as_deref(),
        Some(capture_id.as_str())
    );
    assert_eq!(
        fs::read(live.join("GTASAsf1.b")).fixture("read"),
        b"progress",
        "the folder held the set's line: the progress stays"
    );
    let index = read_save_set_index(&root, "main").fixture("index");
    assert_eq!(
        index.revisions.len(),
        before,
        "the interrupted capture is adopted, not duplicated"
    );
    assert_eq!(
        index
            .revisions
            .iter()
            .filter(|revision| revision.id == capture_id)
            .count(),
        1
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn recovery_from_a_prepared_session_restores_without_capturing()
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
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    // A materialize that failed after removing a live file; no game ran.
    fs::remove_file(live.join("GTASAsf1.b")).fixture("partial");
    let mut record = read_session(&root, &session.session_id).fixture("read");
    record.state = "prepared".to_string();
    write_session(&root, &record).fixture("write prepared");
    let reports = recover_save_sessions(&root).fixture("recover");
    let report = reports.first().fixture("the recovered session");
    assert!(report.live_restored);
    assert!(report.recovered_revision.is_none());
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
    let index = read_save_set_index(&root, "main").fixture("index");
    assert!(
        index.revisions.iter().all(|revision| revision.source != "recovered"),
        "a failed materialize is not captured as game progress"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn recovery_finishes_a_restore_without_recapturing_the_mixture()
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
        adapter: Some("gta-sa"),
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
    fs::write(live.join("GTASAsf2.b"), b"second slot").fixture("a new slot");
    let captured = capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "managed session end",
        source: "session",
        make_active: true,
        options: CaptureOptions::default(),
    })
    .fixture("capture");
    let mut record = read_session(&root, &session.session_id).fixture("read");
    record.revisions.result = Some(captured.id.clone());
    record.state = "restoring".to_string();
    write_session(&root, &record).fixture("stage the restore");
    // A crash during restore left a mixture of captured and pre-session files.
    fs::remove_file(live.join("GTASAsf2.b")).fixture("partial restore");
    let reports = recover_save_sessions(&root).fixture("recover");
    let report = reports.first().fixture("the recovered session");
    assert_eq!(
        report.recovered_revision.as_deref(),
        Some(captured.id.as_str())
    );
    assert!(report.live_restored);
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
    let index = read_save_set_index(&root, "main").fixture("index");
    assert!(
        index.revisions.iter().all(|revision| revision.source != "recovered"),
        "the partial restore is not captured as game progress"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_interrupted_vfs_session_recovers_progress_and_keeps_it_in_place()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: Some("gta-sa"),
        backend: "vfs",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    // The game writes progress, then the manager (or the machine) dies
    // before the session can be ended.
    fs::write(live.join("GTASAsf1.b"), b"progress").fixture("write");
    let reports = recover_save_sessions(&root).fixture("recover");
    assert_eq!(reports.len(), 1);
    let report = reports.first().fixture("the recovered session");
    assert!(!report.live_restored);
    let index = read_save_set_index(&root, "main").fixture("index");
    assert!(
        index.revisions.iter().any(|revision| revision.source == "recovered"),
        "recovery captures the progress the game wrote"
    );
    assert_eq!(
        fs::read(live.join("GTASAsf1.b")).fixture("read"),
        b"progress",
        "the folder held the set's line: the progress stays"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
