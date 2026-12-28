//! The log of processes, with made-up lines.

use super::sessions_in_process_log;
use crate::sessions::WhatRan;

/// The minutes since midnight of a stamp such as `2026-01-01 10:05:00`, as seconds.
fn unix_of(stamp: &str) -> Option<u64>
{
    let mut parts = stamp.split_once(' ')?.1.split(':').map(|part| return part.parse::<u64>().ok());
    let (hour, minute, second) = (parts.next()??, parts.next()??, parts.next()??);
    return hour.checked_mul(3600)?.checked_add(minute.checked_mul(60)?)?.checked_add(second);
}

fn times(text: &str) -> Vec<(u64, u64)>
{
    let minutes = |unix: u64| return unix / 60;
    return sessions_in_process_log(text, "4711", &unix_of)
        .into_iter()
        .map(|session| return (minutes(session.started_unix), minutes(session.ended_unix)))
        .collect();
}

#[test]
fn a_game_runs_from_its_first_process_to_its_last()
{
    let text = "\n[2026-01-01 10:00:00] Client version: 1\n\
        [2026-01-01 10:05:00] AppID 4711 adding PID 11 as a tracked process \"\"C:\\Games\\Made Up\\launcher.exe\" --a\"\n\
        [2026-01-01 10:05:02] AppID 47110 adding PID 90 as a tracked process \"another game\"\n\
        [2026-01-01 10:06:00] AppID 4711 adding PID 12 as a tracked process \"game\"\n\
        [2026-01-01 10:07:00] AppID 4711 no longer tracking PID 11, exit code 0\n\
        [2026-01-01 11:35:00] AppID 4711 no longer tracking PID 12, exit code -1073741819\n\
        [2026-01-01 11:40:00] AppID 47110 no longer tracking PID 90, exit code 0\n";
    assert_eq!(times(text), [(605, 695)]);
    assert!(sessions_in_process_log(text, "471", &unix_of).is_empty(), "another number is another app");
}

#[test]
fn a_launcher_that_hands_over_to_the_game_is_one_time_and_a_failed_start_is_none()
{
    let text = "[2026-01-01 10:00:00] AppID 4711 adding PID 1 as a tracked process \"a\"\n\
        [2026-01-01 10:01:00] AppID 4711 no longer tracking PID 1, exit code 0\n\
        [2026-01-01 10:01:30] AppID 4711 adding PID 2 as a tracked process \"b\"\n\
        [2026-01-01 10:50:00] Game 4711 going away; no longer tracking PID 2\n\
        [2026-01-01 12:00:00] AppID 4711 adding PID 3 as a tracked process \"a\"\n\
        [2026-01-01 12:00:20] AppID 4711 no longer tracking PID 3, exit code 1\n";
    assert_eq!(times(text), [(600, 650)]);
}

#[test]
fn an_end_that_steam_did_not_see_leaves_no_time()
{
    let text = "[2026-01-01 10:00:00] AppID 4711 adding PID 1 as a tracked process \"a\"\n\
        [2026-01-01 13:00:00] Client version: 2\n\
        [2026-01-01 14:00:00] AppID 4711 no longer tracking PID 1, exit code 0\n\
        [2026-01-01 15:00:00] AppID 4711 adding PID 1 as a tracked process \"a\"\n\
        no line of this log\n\
        [2026-01-01 15:30:00] AppID 4711 no longer tracking PID 1, exit code 0\n\
        [2026-01-01 16:00:00] AppID 4711 adding PID 5 as a tracked process \"still running\"\n";
    assert_eq!(times(text), [(900, 930)]);
}

/// Lines of the log about app 4711, from `10:05 + 7 <command>` for a process that
/// starts and `10:06 - 7` for its end.
fn log_of(steps: &[&str]) -> String
{
    let line = |step: &&str| {
        let mut words = step.splitn(4, ' ');
        let (time, sign, process, command) = (words.next()?, words.next()?, words.next()?, words.next().unwrap_or_default());
        return Some(match sign
        {
            "+" => format!("[2026-01-01 {time}:00] AppID 4711 adding PID {process} as a tracked process \"{command}\"\n"),
            _ => format!("[2026-01-01 {time}:00] AppID 4711 no longer tracking PID {process}, exit code 0\n"),
        });
    };
    return steps.iter().filter_map(line).collect();
}

const PROMPT: &str = "\"C:\\Tools\\sa-mod-manager-shim.exe\" -- \"D:\\Lib\\steamapps\\common\\Made Up\\game.exe\"";
const WINDOW: &str = "\"C:\\Tools\\sa-mod-manager.exe\" ui --game \"D:\\Lib\\steamapps\\common\\Made Up\" --steam-prompt";
const LAUNCH: &str = "\"C:\\Tools\\sa-mod-manager.exe\" launch-active --game \"D:\\Lib\\steamapps\\common\\Made Up\"";
const GAME: &str = "\"D:\\Lib\\steamapps\\common\\Made Up\\game.exe\"";
const BROWSER: &str = "\"C:\\Browser\\browser.exe\" https://example.org";

/// What ran, from which minute to which, and whether through the manager.
fn told(steps: &[&str]) -> Vec<(WhatRan, u64, u64, Option<bool>)>
{
    return sessions_in_process_log(&log_of(steps), "4711", &unix_of)
        .into_iter()
        .map(|session| {
            assert!(session.seen_by_steam);
            return (session.what, session.started_unix / 60, session.ended_unix / 60, session.through_manager);
        })
        .collect();
}

#[test]
fn a_time_with_only_the_managers_window_is_no_play()
{
    let started = |time: &str, process: &str, command: &str| return format!("{time} + {process} {command}");
    let steps = [started("10:00", "1", PROMPT), started("10:01", "2", WINDOW), started("10:05", "3", BROWSER)];
    let mut steps: Vec<&str> = steps.iter().map(String::as_str).collect();
    steps.extend(["10:30 - 2", "10:30 - 1", "10:40 - 3"]);
    assert_eq!(told(&steps), [(WhatRan::ManagerWindow, 600, 640, Some(true))], "a browser is no game");

    let prompt = started("10:00", "1", PROMPT);
    assert_eq!(told(&[&prompt, "10:07 - 1"]), [(WhatRan::OnlyPrompt, 600, 607, Some(true))]);

    let launch = started("10:00", "2", LAUNCH);
    assert_eq!(told(&[&prompt, &launch, "10:04 - 2", "10:04 - 1"]), [(WhatRan::OnlyPrompt, 600, 604, Some(true))], "a launch that failed");
}

/// Steam counts it as play and dates the last play by it, so it has to be known
/// that it was none.
#[test]
fn a_window_closed_at_once_is_told_of_and_a_prompt_is_not()
{
    let what_ran = |steps: &[&str]| {
        let log = log_of(steps).replace(":00] AppID 4711 no longer", ":39] AppID 4711 no longer");
        let sessions = sessions_in_process_log(&log, "4711", &unix_of);
        return sessions.into_iter().map(|session| return (session.what, session.seconds())).collect::<Vec<_>>();
    };
    let (prompt, window) = (format!("10:00 + 1 {PROMPT}"), format!("10:00 + 2 {WINDOW}"));
    assert_eq!(what_ran(&[&prompt, &window, "10:00 - 2", "10:00 - 1"]), [(WhatRan::ManagerWindow, 39)]);
    assert_eq!(what_ran(&[&prompt, "10:00 - 1"]), []);
}

#[test]
fn a_game_that_was_started_from_the_window_is_a_part_of_its_own()
{
    let started = |time: &str, process: &str, command: &str| return format!("{time} + {process} {command}");
    let steps = [
        started("10:00", "1", PROMPT),
        started("10:00", "2", WINDOW),
        started("10:20", "3", LAUNCH),
        started("10:25", "4", GAME),
        // Steam cannot read the command line of a protected game.
        "10:26 + 5 ".to_string(),
        started("10:27", "6", BROWSER),
    ];
    let mut steps: Vec<&str> = steps.iter().map(String::as_str).collect();
    steps.extend(["10:20 - 2", "10:27 - 4", "10:50 - 6", "11:25 - 5", "11:25 - 3", "11:25 - 1"]);
    assert_eq!(told(&steps), [
        (WhatRan::ManagerWindow, 600, 620, Some(true)),
        (WhatRan::OnlyPrompt, 620, 625, Some(true)),
        (WhatRan::Game, 625, 685, Some(true)),
    ]);
}

#[test]
fn a_launch_of_which_steam_saw_no_game_is_apart_from_the_window_before_it()
{
    let started = |time: &str, process: &str, command: &str| return format!("{time} + {process} {command}");
    let steps = [started("10:00", "1", PROMPT), started("10:00", "2", WINDOW), started("10:20", "3", LAUNCH), started("10:20", "4", LAUNCH)];
    let mut steps: Vec<&str> = steps.iter().map(String::as_str).collect();
    steps.extend(["10:20 - 2", "11:00 - 4", "11:00 - 3", "11:00 - 1"]);
    assert_eq!(told(&steps), [(WhatRan::ManagerWindow, 600, 620, Some(true)), (WhatRan::OnlyPrompt, 620, 660, Some(true))]);
}

#[test]
fn only_a_first_program_that_can_be_read_says_that_the_manager_had_no_part()
{
    let game = format!("10:00 + 1 {GAME}");
    assert_eq!(told(&[&game, "10:01 + 2 ", "10:02 - 1", "11:00 - 2"]), [(WhatRan::Game, 600, 660, Some(false))]);
    assert_eq!(told(&["10:00 + 1 ", "11:00 - 1"]), [(WhatRan::Game, 600, 660, None)]);
}
