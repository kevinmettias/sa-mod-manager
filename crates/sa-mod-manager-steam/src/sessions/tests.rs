//! Tests of sessions told by several records, and of the launch prompt's log.

use super::*;

fn session(started_unix: u64, ended_unix: u64) -> PlaySession
{
    return PlaySession { started_unix, ended_unix, ..PlaySession::default() };
}

#[test]
fn two_records_of_one_play_become_one()
{
    let launch = PlaySession { mods: Some(vec!["one".to_string()]), profile: Some("full".to_string()), ..session(100, 1000) };
    let game = PlaySession { failed: Some(false), profile: Some("full".to_string()), ..session(400, 990) };
    assert!(launch.is_same_play(&game) && game.is_same_play(&launch));
    let mut known = launch;
    assert!(merge_session(&mut known, game.clone()));
    assert_eq!((known.started_unix, known.ended_unix), (400, 990), "the game and not the launch");
    assert_eq!((known.mods.as_deref(), known.failed), (Some(["one".to_string()].as_slice()), Some(false)));
    assert!(!merge_session(&mut known, game), "nothing new");
    assert!(!session(0, 100).is_same_play(&session(100, 200)));
    assert!(!session(0, 100).is_same_play(&session(90, 500)), "the next launch began while the last one ended");
}

#[test]
fn a_game_that_nobody_saw_gives_way_to_the_window()
{
    let guess = PlaySession { profile: Some("full".to_string()), ..session(0, 1000) };
    let window = PlaySession { what: WhatRan::ManagerWindow, seen_by_steam: true, through_manager: Some(true), ..session(0, 600) };
    let mut known = guess.clone();
    assert!(merge_session(&mut known, window.clone()));
    assert_eq!(known, window, "no game ran, so nothing is said of one");
    assert!(!merge_session(&mut known, guess), "a guess cannot make a game of it");
}

#[test]
fn what_steam_did_not_see_can_have_run_all_the_same()
{
    let prompt = PlaySession { what: WhatRan::OnlyPrompt, seen_by_steam: true, through_manager: Some(true), ..session(0, 1700) };
    let window = PlaySession { what: WhatRan::ManagerWindow, through_manager: Some(true), ..session(30, 1690) };
    let run = PlaySession { failed: Some(false), through_manager: Some(true), ..session(50, 1690) };
    let mut known = prompt.clone();
    assert!(merge_session(&mut known, window.clone()) && known == window);
    assert!(merge_session(&mut known, run.clone()) && known == run);
    for older in [prompt, window]
    {
        assert!(!merge_session(&mut known, older), "the next look changes nothing");
    }
}

#[test]
fn a_game_has_the_time_of_steam_and_the_details_of_the_note()
{
    let noted = PlaySession {
        profile: Some("full".to_string()),
        mods: Some(vec!["one".to_string()]),
        failed: Some(true),
        through_manager: Some(true),
        ..session(0, 1000)
    };
    let game = PlaySession { seen_by_steam: true, ..session(300, 1000) };
    let mut known = noted.clone();
    assert!(merge_session(&mut known, game.clone()));
    assert_eq!(known, PlaySession { seen_by_steam: true, started_unix: 300, ..noted.clone() }, "the time of Steam with what was noted");
    assert!(!merge_session(&mut known, game.clone()) && !merge_session(&mut known, noted));
    let longer = PlaySession { ended_unix: 1500, ..game };
    assert!(merge_session(&mut known, longer) && known.ended_unix == 1500, "Steam saw it go on");
}

#[test]
fn without_steams_log_a_game_goes_before_the_window_it_was_started_from()
{
    let window = PlaySession { what: WhatRan::ManagerWindow, ..session(0, 2000) };
    let game = PlaySession { profile: Some("full".to_string()), failed: Some(false), ..session(100, 1900) };
    let mut known = window.clone();
    assert!(merge_session(&mut known, game.clone()));
    assert_eq!(known, game);
    assert!(!merge_session(&mut known, window));
}

const LOG: &str = "\
[2026-01-01 10:00:00.000] shim 5: started for F:/Games/One with `F:\\Games\\One\\one.exe`
[2026-01-01 10:00:05.000] shim 5: choice: NoMods
[2026-01-01 10:00:06.000] shim 5: game started as process 70
[2026-01-01 10:01:00.000] shim 6: started for F:/Games/Two with `two.exe`
[2026-01-01 10:01:06.000] shim 6: game started as process 71
[2026-01-01 10:30:00.000] shim 5: game exited with 0 after 1794s
[2026-01-01 10:31:00.000] shim 6: game exited with 0 after 1794s
[2026-01-01 11:00:00.000] shim 5: started for F:/Games/One with `one.exe`
[2026-01-01 11:00:01.000] shim 5: launch-active started as process 72
    a second line of a message
[2026-01-01 11:00:09.000] shim 5: launch-active exited with 1 after 8s
[2026-01-01 12:00:00.000] shim 8: started for F:/Games/One with `one.exe`
[2026-01-01 12:00:01.000] shim 8: game started as process 73
";

/// Hours, minutes and seconds of a stamp, as one number.
fn clock(stamp: &str) -> Option<u64>
{
    let time = stamp.get(11..19)?;
    return time.split(':').map(|part| return part.parse::<u64>().ok()).try_fold(0u64, |sum, part| return sum.checked_mul(60)?.checked_add(part?));
}

#[test]
fn the_log_of_the_prompt_tells_the_runs_of_one_game()
{
    let sessions = sessions_in_prompt_log(LOG, &|folder| return folder == "F:/Games/One", &clock);
    let ten = 10 * 3600;
    assert_eq!(sessions, [
        PlaySession { failed: Some(false), without_mods: true, through_manager: Some(true), ..session(ten + 6, ten + 1800) },
    ], "a launch that failed at once is no play, and the one that has not ended is not told yet");
}

#[test]
fn the_error_of_a_launch_says_whether_the_game_had_run()
{
    let log = "\
[2026-01-01 10:00:00.000] shim 5: started for F:/Games/One with `one.exe`
[2026-01-01 10:00:10.000] shim 5: launch-active started as process 70
[2026-01-01 10:10:10.000] shim 5: launch-active exited with 1 after 600s
[2026-01-01 10:10:10.000] shim 5: error shown: The active profile could not be launched
    usage error: game exited with status: exit code: 0xc0000005
[2026-01-01 10:10:20.000] shim 5: exiting with 1
[2026-01-01 11:00:00.000] shim 6: started for F:/Games/One with `one.exe`
[2026-01-01 11:00:10.000] shim 6: launch-active started as process 71
[2026-01-01 11:05:10.000] shim 6: launch-active exited with 1 after 300s
[2026-01-01 11:05:10.000] shim 6: error shown: The active profile could not be launched
    the environment could not be built
[2026-01-01 11:05:20.000] shim 6: exiting with 1
    game exited with: a line that belongs to no launch
";
    let told: Vec<(WhatRan, u64, Option<bool>)> = sessions_in_prompt_log(log, &|folder| return folder == "F:/Games/One", &clock)
        .iter()
        .map(|session| return (session.what, session.seconds(), session.failed))
        .collect();
    assert_eq!(told, [(WhatRan::Game, 600, Some(true)), (WhatRan::OnlyPrompt, 300, None)]);
}

#[test]
fn a_window_and_a_closed_prompt_are_no_play()
{
    let log = "\
[2026-01-01 10:00:00.000] shim 5: started for F:/Games/One with `one.exe`
[2026-01-01 10:00:10.000] shim 5: choice: Manager
[2026-01-01 10:00:11.000] shim 5: manager window opened as process 70
[2026-01-01 10:09:30.000] shim 5: manager window closed with 0 after 559s
[2026-01-01 10:09:30.000] shim 5: exiting with 0
[2026-01-01 11:00:00.000] shim 6: started for F:/Games/One with `one.exe`
[2026-01-01 11:00:02.000] shim 6: a line of a later manager
[2026-01-01 11:05:00.000] shim 6: the dialog was closed; nothing launched
[2026-01-01 12:00:00.000] shim 7: started for F:/Games/One with `one.exe`
[2026-01-01 12:00:05.000] shim 7: manager window opened as process 71
[2026-01-01 12:10:05.000] shim 7: manager window closed with 21313 after 600s
[2026-01-01 12:10:06.000] shim 7: launch-active started as process 72
[2026-01-01 13:10:06.000] shim 7: launch-active exited with 0 after 3600s
[2026-01-01 14:00:00.000] shim 8: started for F:/Games/One with `one.exe`
[2026-01-01 14:00:04.000] shim 8: the dialog was closed; nothing launched
";
    let sessions = sessions_in_prompt_log(log, &|folder| return folder == "F:/Games/One", &clock);
    let told: Vec<(WhatRan, u64, Option<bool>)> = sessions.iter().map(|session| return (session.what, session.seconds(), session.failed)).collect();
    assert_eq!(told, [
        (WhatRan::ManagerWindow, 559, None),
        (WhatRan::OnlyPrompt, 300, None),
        (WhatRan::ManagerWindow, 600, None),
        (WhatRan::Game, 3600, Some(false)),
    ]);
    assert!(sessions.iter().all(|session| return session.through_manager == Some(true)));
}
