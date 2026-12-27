//! The game process a session observes: a running game blocks end and recovery, and only the game itself may be launched.

use crate::prelude::FixtureValue;
use super::super::begin::is_direct_game_launcher;
use super::*;

#[test]
fn ending_refuses_while_the_game_process_is_alive()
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
    record_session_game_pid(&root, &session.session_id, std::process::id())
        .fixture("record live pid");
    let error = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore)
        .expect_err("ending must not touch saves while the game runs");
    assert!(
        format!("{error}").contains("still running"),
        "{error}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn recovery_refuses_while_the_game_process_is_alive()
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
    record_session_game_pid(&root, &session.session_id, std::process::id())
        .fixture("record the game process");
    let reports = recover_save_sessions(&root).fixture("recover");
    assert_eq!(reports.len(), 1);
    let report = reports.first().fixture("the recovered session");
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("still running")),
        "{:?}",
        report.notes
    );
    assert!(!report.live_restored);
    // The session is untouched and remains recoverable after the game exits.
    assert!(active_session(&root).is_some());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_configured_launcher_is_refused_for_a_managed_session()
{
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    fs::write(
        profiles.join("p.json"),
        r#"{"version":1,"name":"p","mods":[],"launch_executable":"PlayGTAIV.exe"}"#,
    )
    .fixture("profile");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let error = begin_save_session(BeginSaveSession {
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
    .expect_err("launcher must be refused");
    assert!(format!("{error}").contains("launcher"));
    // No session journal or lock was left behind.
    assert!(active_session(&root).is_none());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn only_a_launcher_that_is_the_game_executable_is_accepted()
{
    let direct = PathBuf::from("C:/games/gta_sa.exe");
    assert!(is_direct_game_launcher("gta_sa.exe", Some(&direct)));
    assert!(is_direct_game_launcher("GTA_SA.EXE", Some(&direct)));
    assert!(!is_direct_game_launcher("PlayGTAIV.exe", Some(&direct)));
    assert!(!is_direct_game_launcher("gta_sa.exe", None));
}

#[cfg(windows)]
#[test]
fn a_managed_session_ends_after_the_game_a_launcher_handed_off_to()
{
    // A session ended as soon as the process it started exited. GTA V's
    // executable started directly, or a game Steam restarts, exits at once
    // while the game runs on: the session captured and put the player's own
    // saves back, and the game then saved its progress over them.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let save = live.join("GTASAsf1.b");
    let mut game = None;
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
            game = Some(handed_off_game(
                &root,
                &format!("ping -n 3 127.0.0.1 >nul & echo progress> {}", save.display()),
            ));
            return Ok(());
        },
    )
    .fixture("the session runs");
    game.take().fixture("the game started").wait().fixture("the game closes");

    let ended = outcome.ended.fixture("the session ends");
    // The folder held the set's line, so the progress stays in it.
    assert!(!ended.live_restored);
    assert_eq!(fs::read(&save).fixture("read the live save"), b"progress\r\n", "the game's progress stays in place");
    let progress = root.join("progress.b");
    fs::write(&progress, b"progress\r\n").fixture("the progress the game wrote");
    let progress_hash = sha256_file(&progress).fixture("hash the progress");
    let index = read_save_set_index(&root, "main").fixture("index");
    assert!(
        index.revisions.iter().any(|revision| {
            revision.source == "session"
                && revision
                    .roots
                    .iter()
                    .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b" && file.sha256 == progress_hash))
        }),
        "the game's progress is captured into the set"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[cfg(windows)]
#[test]
fn a_session_is_not_ended_while_a_game_of_its_install_runs()
{
    // Ending or recovering a session checked only the process it started,
    // so a game that process handed off to could still be writing saves.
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
        backend: "native",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    let mut game = handed_off_game(&root, "ping -n 4 127.0.0.1 >nul");

    let refused = end_save_session(&root, None, LiveSaves::Restore);
    game.wait().fixture("the game closes");

    assert!(refused.is_err(), "the session waits for the game: {refused:?}");
    end_save_session(&root, None, LiveSaves::Restore).fixture("end once the game has closed");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// A stand-in game under the install: a copy of the shell named like the
/// game, running `script`, as a launcher that handed off would leave it.
#[cfg(windows)]
pub(super) fn handed_off_game(root: &Path, script: &str) -> std::process::Child
{
    use std::os::windows::process::CommandExt;
    let game = root.join("gta_sa.exe");
    if !game.is_file()
    {
        let shell = std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(&shell, &game).fixture("the stand-in game");
    }
    return std::process::Command::new(&game)
        .raw_arg(format!("/C \"{script}\""))
        .stdout(std::process::Stdio::null())
        .spawn()
        .fixture("start the stand-in game");
}

/// How far past the quick-exit window the stand-in game session runs.
const PAST_THE_WINDOW: std::time::Duration = std::time::Duration::from_millis(200);

#[test]
fn a_session_ends_as_soon_as_a_long_game_closes()
{
    // The hand-off wait was told how long the game ran by a clock started
    // after it had closed. Every session read as a launcher that exited at
    // once, and waited the whole grace period (45 seconds) for a handed-off
    // game that was never coming before it captured and restored.
    let SessionFixture { root, live } = fixture();
    make_set(&root, &live);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let closed = std::cell::Cell::new(None);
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
            // A game session longer than any launcher hand-off, then closed.
            std::thread::sleep(crate::game_launch::quick_exit_window() + PAST_THE_WINDOW); // flakiness: allow: the sleep is the game session whose length is under judgment
            closed.set(Some(std::time::Instant::now()));
            return Ok(());
        },
    )
    .fixture("session");

    let after_close = closed.get().fixture("the game closed").elapsed();
    assert!(outcome.ended.is_ok(), "the session ends");
    assert!(
        after_close < crate::game_launch::handoff_grace(),
        "the session ended {after_close:?} after the game closed"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
