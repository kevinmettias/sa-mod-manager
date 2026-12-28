//! A session whose launch was killed before it could end it (Steam's Stop, a closed prompt) is recovered by the next launch; one its launch still owns is not.

use crate::prelude::FixtureValue;
use super::*;

/// A process id no running program has: `OpenProcess` refuses it.
const GONE_PROCESS: u32 = u32::MAX;

fn begin(root: &Path, live: &Path) -> Result<SaveSession, AppError>
{
    let roots = [SaveRootSource {
        label: "saves",
        path: live,
    }];
    return begin_save_session(BeginSaveSession {
        game_root: root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    });
}

/// Make a session look like its launch was killed: the manager that began it
/// and the game it ran are both gone.
fn abandon(root: &Path, session_id: &str)
{
    let mut session = read_session(root, session_id).fixture("read session");
    session.owner_pid = Some(GONE_PROCESS);
    session.owner_pid_start = None;
    session.game.pid = Some(GONE_PROCESS);
    session.game.exit_code = Some(0);
    write_session(root, &session).fixture("write session");
}

#[test]
fn the_next_launch_recovers_a_session_its_killed_launch_left_open()
{
    // A 30-second Saints Row 2 session was stopped from Steam while the run
    // waited after the game closed; the session stayed `materialized` and
    // every later launch was refused as "another managed save session is
    // active" until it was recovered by hand.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let first = begin(&root, &live).fixture("first launch");
    fs::write(live.join("GTASAsf3.b"), b"progress").fixture("the game saved");
    abandon(&root, &first.session_id);

    let second = begin(&root, &live).fixture("the next launch begins");

    let recovered = read_session(&root, &first.session_id).fixture("first session");
    assert_eq!(recovered.state, "finalized");
    let kept = recovered.revisions.result.clone().fixture("the progress was kept");
    let index = read_save_set_index(&root, "main").fixture("index");
    assert!(index.revisions.iter().any(|revision| revision.id == kept));
    end_save_session(&root, Some(&second.session_id), LiveSaves::Restore).fixture("end second");
    // The recovery left the first session's progress in the save folder, so
    // it is also what the second session began from and put back.
    assert_eq!(fs::read(live.join("GTASAsf3.b")).fixture("read progress"), b"progress");
    assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_its_launch_still_owns_is_left_alone()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let first = begin(&root, &live).fixture("first launch");
    assert!(!is_session_abandoned(&first), "this process began it and still runs");

    let error = begin(&root, &live).expect_err("the second launch waits for the first");

    let message = format!("{error}");
    assert!(message.contains("another managed save session is active"), "{message}");
    assert!(message.contains(&format!("manager process {}", std::process::id())), "{message}");
    assert_eq!(read_session(&root, &first.session_id).fixture("first").state, "materialized");
    end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("end first");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_journal_from_before_owners_were_recorded_is_judged_by_its_id()
{
    let SessionFixture { root, live } = fixture();
    let gone = session_record(&root, &format!("save-1-{GONE_PROCESS}-0-0"), &live, "materialized");
    let running = session_record(
        &root,
        &format!("save-1-{}-0-0", std::process::id()),
        &live,
        "materialized",
    );
    let finished = session_record(&root, &format!("save-1-{GONE_PROCESS}-0-1"), &live, "finalized");

    assert!(is_session_abandoned(&gone));
    assert!(!is_session_abandoned(&running));
    assert!(!is_session_abandoned(&finished));
    for session in [&gone, &running, &finished]
    {
        write_session(&root, session).fixture("write session");
    }
    let id_of = |session: Option<SaveSession>| return session.map(|session| return session.session_id);
    assert_eq!(id_of(session_in_play(&root)), Some(running.session_id));
    assert_eq!(id_of(cut_off_session(&root)), Some(gone.session_id));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn the_next_launch_continues_from_the_progress_it_recovered()
{
    // A GTA IV session froze and the player signed out of Windows. The next
    // launch recovered it and kept the autosave as a revision, but began its
    // own session from the revision before it: the autosave vanished from
    // the game, and the launch after that played on from the older save.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let first = begin(&root, &live).fixture("first launch");
    fs::write(live.join("GTASAsf3.b"), b"autosave").fixture("the game autosaves");
    abandon(&root, &first.session_id);

    let second = begin(&root, &live).fixture("the next launch begins");

    let kept = read_session(&root, &first.session_id)
        .fixture("first session")
        .revisions
        .result
        .fixture("the progress was kept");
    assert_eq!(second.revision, kept, "the next session starts from the recovered progress");
    assert_eq!(fs::read(live.join("GTASAsf3.b")).fixture("the autosave is in play"), b"autosave");
    end_save_session(&root, Some(&second.session_id), LiveSaves::Restore).fixture("end second");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_play_that_was_cut_off_is_ended_without_another_launch()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let first = begin(&root, &live).fixture("the launch");
    fs::write(live.join("GTASAsf3.b"), b"progress").fixture("the game saved");
    assert!(matches!(finish_cut_off_play(&root).fixture("look while it is played"), CutOffPlay::None));
    abandon(&root, &first.session_id);

    let lock = crate::planning::acquire_run_lock(&root).fixture("a launch holds the lock");
    assert!(matches!(finish_cut_off_play(&root).fixture("look beside a launch"), CutOffPlay::StillBusy));
    drop(lock);

    let CutOffPlay::Ended { profile, report } = finish_cut_off_play(&root).fixture("end it") else
    {
        panic!("the play that was cut off was not found");
    };
    assert!(profile == "p" && report.finished, "{profile}: {:?}", report.notes);
    assert_eq!(read_session(&root, &first.session_id).fixture("the session").state, "finalized");
    let kept = report.recovered_revision.fixture("the progress was kept");
    assert!(read_save_set_index(&root, "main").fixture("index").revisions.iter().any(|revision| return revision.id == kept));
    assert!(matches!(finish_cut_off_play(&root).fixture("look again"), CutOffPlay::None));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_begun_by_hand_is_left_to_whoever_began_it()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let begun = begin(&root, &live).fixture("begin");
    abandon(&root, &begun.session_id);
    let mut session = read_session(&root, &begun.session_id).fixture("read session");
    session.game.pid = None;
    write_session(&root, &session).fixture("write session");
    assert!(matches!(finish_cut_off_play(&root).fixture("look"), CutOffPlay::None));
    assert!(!read_session(&root, &begun.session_id).fixture("read session again").is_finalized());
    fs::remove_dir_all(&root).fixture("remove fixture");
}
