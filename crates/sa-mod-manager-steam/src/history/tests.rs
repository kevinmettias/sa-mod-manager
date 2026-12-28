//! Tests of the record over several looks.

use super::*;
use crate::sessions::WhatRan;
use crate::test_files::{APP, FIRST_UNLOCK, TestSteam, local_config};

const FIRST_LOOK: u64 = 1_700_001_000;
const SECOND_LOOK: u64 = 1_700_009_000;
const THIRD_UNLOCK: u64 = 1_700_005_000;

#[test]
fn a_look_tells_what_is_new_since_the_last_one()
{
    let steam = TestSteam::with_game("steam-history");
    let mut history = SteamHistory::new(APP);
    assert_eq!(history.look(&steam.read(), FIRST_LOOK), 2, "the unlocks Steam has times for");
    assert_eq!(history.look(&steam.read(), FIRST_LOOK + 1), 0, "nothing changed");

    steam.write_record(0b111, &[("0", FIRST_UNLOCK), ("1", THIRD_UNLOCK), ("2", FIRST_UNLOCK + 50)], 50);
    steam.write_account("config/localconfig.vdf", local_config(700, 175).as_bytes());
    history.look(&steam.read(), SECOND_LOOK);
    let new: Vec<&Event> = history.events.iter().skip(2).collect();
    let unlocked = Change::Unlocked { achievement: "SECOND".to_string(), name: "All Jumps".to_string() };
    let jumps = Change::Stat { stat: "JUMPS".to_string(), name: "Jumps".to_string(), from: 12.0, to: 50.0 };
    let after = Some(FIRST_LOOK + 1);
    assert_eq!(new, [
        &Event { unix: THIRD_UNLOCK, after_unix: None, what: unlocked },
        &Event { unix: SECOND_LOOK, after_unix: after, what: Change::Played { minutes: 80, total: 700 } },
        &Event { unix: SECOND_LOOK, after_unix: after, what: jumps },
    ]);
    let text = serde_json::to_string(&history).expect("a record");
    assert_eq!(serde_json::from_str::<SteamHistory>(&text).expect("its own form"), history);
    steam.remove();
}

/// Steam rewrites its files while it runs, and one of them can be away for a
/// moment. That is no news.
#[test]
fn a_part_that_is_missing_for_once_changes_nothing()
{
    let steam = TestSteam::with_game("steam-history-gap");
    let mut history = SteamHistory::new(APP);
    history.look(&steam.read(), FIRST_LOOK);
    let known = history.events.clone();
    let empty = SteamApp { app_id: APP.to_string(), ..SteamApp::default() };
    history.look(&empty, FIRST_LOOK + 10);
    history.look(&steam.read(), FIRST_LOOK + 20);
    assert_eq!(history.events, known);
    steam.remove();
}

#[test]
fn an_achievement_that_was_taken_back_is_told()
{
    let steam = TestSteam::with_game("steam-history-reset");
    let mut history = SteamHistory::new(APP);
    history.look(&steam.read(), FIRST_LOOK);
    steam.write_record(0b001, &[("0", FIRST_UNLOCK)], 12);
    history.look(&steam.read(), SECOND_LOOK);
    let last = history.events.last().map(|event| return &event.what);
    assert_eq!(last, Some(&Change::Locked { achievement: "THIRD".to_string() }));
    assert!(!history.seen.unlocked.contains_key("THIRD"));
    steam.remove();
}

#[test]
fn a_session_has_the_achievements_that_were_unlocked_in_it()
{
    let steam = TestSteam::with_game("steam-history-session");
    let mut history = SteamHistory::new(APP);
    history.look(&steam.read(), FIRST_LOOK);
    let session = PlaySession { started_unix: FIRST_UNLOCK - 600, ended_unix: FIRST_UNLOCK + 10, ..PlaySession::default() };
    assert!(history.add_session(session.clone()));
    let unlocked = history.unlocked_in(&session);
    assert_eq!(unlocked, [("FIRST", "The First", FIRST_UNLOCK), ("THIRD", "The Third", FIRST_UNLOCK + 50)]);
    assert_eq!(history.session_at(FIRST_UNLOCK), Some(&session));
    assert_eq!(history.session_at(FIRST_UNLOCK + 1000), None);
    assert!(!history.add_session(session), "the same record again");
    assert!(!history.add_session(PlaySession::default()), "no time at all");
    assert!(!history.add_session(PlaySession { started_unix: 0, ended_unix: 59, ..PlaySession::default() }), "a start that failed");
    assert_eq!(history.sessions.len(), 1);
    steam.remove();
}

#[test]
fn the_note_of_a_launch_belongs_to_the_game_and_not_to_its_preparation()
{
    let steam = |what: WhatRan, started_unix: u64, ended_unix: u64| {
        return PlaySession { started_unix, ended_unix, what, seen_by_steam: true, through_manager: Some(true), ..PlaySession::default() };
    };
    let (window, preparation, game) = (steam(WhatRan::ManagerWindow, 0, 1200), steam(WhatRan::OnlyPrompt, 1200, 1500), steam(WhatRan::Game, 1500, 5000));
    let noted = PlaySession {
        started_unix: 1200,
        ended_unix: 5000,
        profile: Some("full".to_string()),
        failed: Some(false),
        through_manager: Some(true),
        ..PlaySession::default()
    };
    let everything = vec![window.clone(), preparation.clone(), game.clone(), noted.clone()];
    let expected = [window, preparation, PlaySession { profile: Some("full".to_string()), failed: Some(false), ..game }];
    let mut history = SteamHistory::new(APP);
    // The manager notes it at the end, before Steam's log is read again.
    history.add_session(noted);
    history.add_sessions(everything.clone());
    assert_eq!(history.sessions, expected);
    history.add_sessions(everything);
    assert_eq!(history.sessions, expected, "the next look finds the same");
}
