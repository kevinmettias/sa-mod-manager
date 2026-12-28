//! What the reports say of a made-up game, and which arguments they take.

use super::*;
use super::achievement_report::{lines as achievement_lines, rows};
use crate::reporting::local_datetime;
use crate::workspace::steam_play::{
    Achievement, AchievementStanding, Change, DayOfPlay, Event, Install, LeftForAchievement, OnlineFacts, PlaySession, Played, SavedAchievement,
    SavedAchievements, SteamApp, SteamHistory, WhatRan,
};

/// Midday of 14 November 2023 in UTC.
const NOON: u64 = 1_699_963_200;

fn achievement(id: &str, unlocked_unix: Option<u64>) -> Achievement
{
    return Achievement {
        id: id.to_string(),
        name: format!("Name of {id}"),
        description: "Do it. ".to_string(),
        unlocked: unlocked_unix.is_some(),
        unlocked_unix,
        global_percent: Some(12.34),
        ..Achievement::default()
    };
}

fn made_up() -> SteamGame
{
    let play = PlaySession {
        started_unix: NOON - 3600,
        ended_unix: NOON + 720,
        profile: Some("tidy".to_string()),
        mods: Some(vec!["a".to_string(), "b".to_string()]),
        ..PlaySession::default()
    };
    let unlocked = Change::Unlocked { achievement: "JUMPS".to_string(), name: "Name of JUMPS".to_string() };
    let secret = Achievement { hidden: true, ..achievement("SECRET", None) };
    return SteamGame {
        app: SteamApp {
            app_id: "4711".to_string(),
            name: Some("Made Up".to_string()),
            install: Some(Install { build_id: Some(100), is_complete: true, ..Install::default() }),
            played: Some(Played { minutes: Some(2472), minutes_two_weeks: 72, last_played_unix: Some(NOON), ..Played::default() }),
            achievements: vec![achievement("FAR", None), secret, achievement("NEAR", None), achievement("JUMPS", Some(NOON))],
            ..SteamApp::default()
        },
        history: SteamHistory {
            first_look_unix: NOON - 7200,
            events: vec![
                Event { unix: NOON, after_unix: None, what: unlocked },
                Event { unix: NOON + 900, after_unix: Some(NOON - 7200), what: Change::Played { minutes: 72, total: 2472 } },
            ],
            sessions: vec![play],
            ..SteamHistory::default()
        },
        days: vec![DayOfPlay { year: 2023, month: 11, day: 14, seconds: 4320, times: 1, unlocked: 1 }],
        online: Some(OnlineFacts { players_now: Some(12_345), players_now_unix: Some(NOON), ..OnlineFacts::default() }),
        ..SteamGame::default()
    };
}

fn saved() -> SavedAchievements
{
    let standing = |id: &str, done: u64, needed: u64| {
        let left = vec![LeftForAchievement { key: "jumps/one".to_string(), name: "Jump 1".to_string(), steps: None }];
        return AchievementStanding { id: id.to_string(), done, needed, unknown: 0, what: "jumps".to_string(), left, also: None };
    };
    let mut saved = SavedAchievements::default();
    for (id, done, needed) in [("FAR", 1, 50), ("NEAR", 49, 50)]
    {
        let one = SavedAchievement { standing: standing(id, done, needed), save: "a save".to_string(), written_unix: None };
        saved.each.insert(id.to_string(), one);
    }
    return saved;
}

#[test]
fn a_game_is_told_in_one_line_for_each_thing()
{
    let lines = game_report::lines(&made_up());
    let noon = local_datetime(NOON);
    for expected in [
        "Made Up (app 4711)".to_string(),
        "  installed      build 100".to_string(),
        format!("  played         41 h 12 min in all, 1 h 12 min in the last two weeks, last on {noon}"),
        "  last days      2023-11-14 1 h 12 min".to_string(),
        format!("  achievements   1 of 4 unlocked, the last \"Name of JUMPS\" on {noon}; the rarest \"Name of JUMPS\", 12.3% of players"),
        format!("  playing        12,345 players on {noon}"),
    ]
    {
        assert!(lines.contains(&expected), "`{expected}` is not in {lines:#?}");
    }
}

#[test]
fn the_nearest_achievement_comes_first_and_a_hidden_one_stays_hidden()
{
    let game = made_up();
    let lines = achievement_lines(&game, &rows(&game, saved(), Listed::All), false);
    assert_eq!(
        lines,
        [
            "Made Up: 1 of 4 achievements unlocked".to_string(),
            "unlocked:".to_string(),
            format!("  {}  Name of JUMPS: Do it., 12.3% of players, after 1 h 0 min at the game with the profile `tidy`", local_datetime(NOON)),
            "to unlock:".to_string(),
            "  Name of NEAR: Do it. (12.3% of players)".to_string(),
            "      49 of 50 jumps".to_string(),
            "      left: Jump 1".to_string(),
            "  Name of FAR: Do it. (12.3% of players)".to_string(),
            "      1 of 50 jumps".to_string(),
            "      left: Jump 1".to_string(),
            "and 1 hidden ones, which `--hidden` tells".to_string(),
        ]
    );
    let shown = achievement_lines(&game, &rows(&game, saved(), Listed::Missing), true);
    assert!(shown.iter().any(|line| return line.contains("SECRET")));
    assert!(!shown.iter().any(|line| return line.contains("JUMPS")), "only the missing ones were asked for");
    assert_eq!(rows(&game, SavedAchievements::default(), Listed::Unlocked).len(), 1);
}

#[test]
fn the_history_says_when_with_what_and_what_came_of_it()
{
    let lines = history_report::lines(&made_up(), false);
    let start = local_datetime(NOON - 3600);
    assert!(lines.contains(&format!("  {start}  1 h 12 min, profile `tidy` with 2 mods; unlocked Name of JUMPS")), "{lines:#?}");
    assert!(lines.contains(&format!("  {}  unlocked \"Name of JUMPS\"", local_datetime(NOON))), "{lines:#?}");
    assert!(lines.iter().any(|line| return line.contains("1 h 12 min more by Steam's count, 41 h 12 min in all (seen then;")), "{lines:#?}");
}

#[test]
fn time_with_only_the_manager_open_is_told_apart()
{
    let mut game = made_up();
    let window = PlaySession { started_unix: NOON - 7200, ended_unix: NOON - 4740, what: WhatRan::ManagerWindow, ..PlaySession::default() };
    let elsewhere = PlaySession { started_unix: NOON + 7200, ended_unix: NOON + 7800, through_manager: Some(false), ..PlaySession::default() };
    game.history.sessions = vec![window, elsewhere];
    game.manager_minutes = game.history.manager_minutes();
    let lines = history_report::lines(&game, false);
    for expected in [
        "1 known times at the game:".to_string(),
        format!("  {}  10 min, started outside the manager", local_datetime(NOON + 7200)),
        "41 min without the game, which Steam counts as play:".to_string(),
        format!("  {}  41 min, only the manager's window was open", local_datetime(NOON - 7200)),
    ]
    {
        assert!(lines.contains(&expected), "`{expected}` is not in {lines:#?}");
    }
    let told = "                 41 min of it with only the manager open, which Steam counts too";
    assert!(game_report::lines(&game).iter().any(|line| return line == told), "{:#?}", game_report::lines(&game));
}

#[test]
fn each_command_takes_its_own_flags()
{
    let read = |subcommand: &str, arguments: &[&str]| {
        return read_options(subcommand, arguments.iter().map(|argument| return (*argument).to_string()).collect());
    };
    let options = read("achievements", &["4711", "--missing", "--json"]).expect("they are its flags");
    assert_eq!((options.listed, options.json, options.online), (Listed::Missing, true, false));
    assert_eq!(options.words, ["4711"]);
    assert!(read("history", &["--online"]).is_err(), "the history asks nobody");
    assert!(read("open", &["store", "--json"]).is_err());
    assert!(read("game", &["--game"]).is_err());
    assert_eq!(grouped(1_234_567), "1,234,567");
    assert_eq!(grouped(12), "12");
}
