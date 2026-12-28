//! A made-up Steam folder, a game in it, and what the looks at it add up to.

use super::*;
use sa_mod_manager_steam::online::Question;
use std::cell::RefCell;
use crate::prelude::{FixtureValue, fs, state_directory};
use crate::test_support::{remove_fixture_tree, test_fixture_root};

const APP: &str = "4711";
/// Longer than the number of any account can be, so that it is nobody's.
const ACCOUNT: &str = "99999999999";

struct MadeUp
{
    root: PathBuf,
    files: SteamFiles,
    records: KeptRecords,
}

impl MadeUp
{
    fn new(name: &str) -> Self
    {
        let root = test_fixture_root(name);
        let made_up = Self {
            files: SteamFiles::at(root.join("steam"), ACCOUNT, vec![root.join("steam")]),
            records: KeptRecords::in_folder(root.join("data")),
            root,
        };
        fs::create_dir_all(made_up.game()).fixture("the game's folder");
        made_up.write(
            "steam/steamapps/appmanifest_4711.acf",
            "\"AppState\"\n{\n\"appid\" \"4711\"\n\"name\" \"Made Up\"\n\"StateFlags\" \"4\"\n\"installdir\" \"Made Up\"\n\"buildid\" \"100\"\n}\n",
        );
        made_up.play(60);
        return made_up;
    }

    fn game(&self) -> PathBuf
    {
        return self.root.join("steam").join("steamapps").join("common").join("Made Up");
    }

    fn write(&self, path: &str, text: &str)
    {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().fixture("a folder")).fixture("the folder");
        fs::write(path, text).fixture("the file");
    }

    /// Steam says that the game was played for so many minutes in all.
    fn play(&self, minutes: u64)
    {
        self.write(
            &format!("steam/userdata/{ACCOUNT}/config/localconfig.vdf"),
            &format!("\"UserLocalConfigStore\"{{\"Software\"{{\"Valve\"{{\"Steam\"{{\"apps\"{{\"4711\"{{\"Playtime\" \"{minutes}\"}}}}}}}}}}}}"),
        );
    }

    fn look(&self, played: Option<PlaySession>, ask: Option<&Ask<'_>>) -> SteamGame
    {
        let game = self.game();
        let look = Look { app_id: APP, game_root: Some(&game), files: &self.files, records: Some(&self.records), played };
        return look.at_game(ask);
    }
}

#[test]
fn the_game_of_a_folder_is_the_app_that_steam_installed_there()
{
    let made_up = MadeUp::new("steam-play-app");
    let (app_id, library) = app_of_folder(&made_up.game()).fixture("the app of the folder");
    assert_eq!((app_id.as_str(), library), (APP, made_up.root.join("steam")));
    assert!(app_of_folder(&made_up.root).is_none());
    assert!(steam_game(&made_up.root, false).fixture("no Steam game is no error").is_none());
    remove_fixture_tree(&made_up.root);
}

#[test]
fn the_folder_of_an_app_is_where_its_game_lies_below_the_one_of_steam()
{
    let made_up = MadeUp::new("steam-play-folder");
    assert_eq!(made_up.files.folder_of_game(APP), None, "no package knows a game in an empty folder");
    made_up.write("steam/steamapps/common/Made Up/Inside/gta_sa.exe", "exe");
    assert_eq!(made_up.files.folder_of_game(APP), Some(made_up.game().join("Inside")));
    assert_eq!(made_up.files.folder_of_game("4712"), None);
    remove_fixture_tree(&made_up.root);
}

#[test]
fn each_look_adds_what_changed_and_the_record_stays()
{
    let made_up = MadeUp::new("steam-play-history");
    let first = made_up.look(None, None);
    assert_eq!((first.app.name.as_deref(), first.new_events), (Some("Made Up"), 0));
    assert!(first.problems.is_empty(), "{:?}", first.problems);
    made_up.play(95);
    let second = made_up.look(None, None);
    assert_eq!(second.new_events, 1);
    assert_eq!(second.history.events.first().map(|event| return event.what.clone()), Some(Change::Played { minutes: 35, total: 95 }));
    assert_eq!(second.history.first_look_unix, first.history.first_look_unix);
    assert_eq!(made_up.look(None, None).new_events, 0, "nothing changed since");
    let account_in_a_name = fs::read_dir(made_up.root.join("data")).fixture("the records").flatten().any(|entry| {
        return entry.file_name().to_string_lossy().contains(ACCOUNT);
    });
    assert!(!account_in_a_name, "the records do not name the account");
    remove_fixture_tree(&made_up.root);
}

#[test]
fn a_play_is_told_once_with_all_that_its_records_say()
{
    let made_up = MadeUp::new("steam-play-sessions");
    made_up.write(
        "steam/logs/gameprocess_log.txt",
        "[2026-02-03 20:00:00] AppID 4711 adding PID 7 as a tracked process \"x\"\n[2026-02-03 21:00:00] AppID 4711 no longer tracking PID 7, exit code 0\n",
    );
    let started = sa_mod_manager_foundation::datetime::unix_of_local_stamp("2026-02-03 20:01:00").fixture("a stamp");
    let outcomes = state_directory(&made_up.game()).join("outcomes");
    fs::create_dir_all(&outcomes).fixture("the runs");
    let run = format!("{{\"version\":1,\"txid\":\"a\",\"profile\":\"tidy\",\"result\":\"success\",\"started_unix\":{started},\"finished_unix\":{}}}", started + 3540);
    fs::write(outcomes.join("a.json"), run).fixture("the run");
    let noted = PlaySession {
        started_unix: started + 5,
        ended_unix: started + 3535,
        profile: Some("tidy".to_string()),
        mods: Some(vec!["a-mod".to_string()]),
        ..PlaySession::default()
    };
    let game = made_up.look(Some(noted), None);
    let [play] = game.history.sessions.as_slice() else
    {
        panic!("one play, and not {:?}", game.history.sessions);
    };
    assert_eq!((play.profile.as_deref(), play.failed), (Some("tidy"), Some(false)));
    assert_eq!(play.seconds(), 3600, "the time is that of Steam, which saw the game itself");
    assert_eq!(play.mods.as_deref(), Some(["a-mod".to_string()].as_slice()));
    assert_eq!(game.days.iter().map(|day| return (day.year, day.month, day.day, day.times)).collect::<Vec<_>>(), [(2026, 2, 3, 1)]);
    assert_eq!(made_up.look(None, None).history.sessions, game.history.sessions, "another look adds nothing to it");
    remove_fixture_tree(&made_up.root);
}

/// A game whose files stay in place has no runs, but each launch is a save session.
#[test]
fn a_save_session_says_with_which_profile_a_play_was_and_that_the_game_crashed()
{
    let made_up = MadeUp::new("steam-play-save-sessions");
    made_up.write(
        "steam/logs/gameprocess_log.txt",
        "[2026-02-03 20:00:00] AppID 4711 adding PID 7 as a tracked process \"x\"\n[2026-02-03 21:00:00] AppID 4711 no longer tracking PID 7, exit code 0\n\
         [2026-02-03 21:10:00] AppID 4711 adding PID 8 as a tracked process \"x\"\n[2026-02-03 21:40:00] AppID 4711 no longer tracking PID 8, exit code 0\n",
    );
    let started = sa_mod_manager_foundation::datetime::unix_of_local_stamp("2026-02-03 19:59:00").fixture("a stamp");
    let sessions = state_directory(&made_up.game()).join("sessions");
    fs::create_dir_all(&sessions).fixture("the save sessions");
    let session = serde_json::json!({
        "version": 1, "session_id": "save-1", "state": "finalized", "save_set": "main", "revision": "r", "profile": "tidy",
        "game_exit_code": -1_073_741_819, "backend": "environment", "roots": [], "started_unix": started, "updated_unix": started + 3660,
        "cloud_sync": false, "external_changes": [], "notes": [],
    });
    fs::write(sessions.join("save-1.json"), session.to_string()).fixture("the save session");
    let game = made_up.look(None, None);
    let told: Vec<_> = game.history.plays().map(|play| return (play.profile.as_deref(), play.failed, play.seconds())).collect();
    let by_hand = (None, None, 1800);
    assert_eq!(told, [(Some("tidy"), Some(true), 3600), by_hand], "the crash is that of the first one alone");

    let launch = PlaySession { started_unix: started + 60, ended_unix: started + 3660, failed: Some(false), ..PlaySession::default() };
    let game = made_up.look(Some(launch), None);
    assert_eq!(game.history.plays().next().and_then(|play| return play.failed), Some(true), "the launch ended well, the game did not");
    remove_fixture_tree(&made_up.root);
}

/// The owner of a game pressed Play in Steam, looked around in the manager's
/// window and closed it: Steam counted the minutes, and nobody played.
#[test]
fn minutes_with_only_the_manager_open_are_no_play_and_a_wrong_record_corrects_itself()
{
    let made_up = MadeUp::new("steam-play-window");
    let line = |time: &str, what: &str| return format!("[2026-02-03 {time}] AppID 4711 {what}\n");
    let prompt = "adding PID 7 as a tracked process \"\"C:\\Tools\\sa-mod-manager-shim.exe\" --manager x\"";
    let window = "adding PID 8 as a tracked process \"\"C:\\Tools\\sa-mod-manager.exe\" ui --steam-prompt\"";
    let game = "adding PID 9 as a tracked process \"\"D:\\steamapps\\common\\Made Up\\game.exe\"\"";
    let only_window = [line("20:00:00", prompt), line("20:00:05", window), line("20:41:00", "no longer tracking PID 8, exit code 0"), line("20:41:00", "no longer tracking PID 7, exit code 0")].concat();
    let both = [
        line("21:00:00", prompt),
        line("21:00:05", window),
        line("21:10:00", "no longer tracking PID 8, exit code 0"),
        line("21:10:00", game),
        line("22:10:00", "no longer tracking PID 9, exit code 0"),
        line("22:10:01", "no longer tracking PID 7, exit code 0"),
    ]
    .concat();
    made_up.write("steam/logs/gameprocess_log.txt", &format!("{only_window}{both}"));
    let unix = |time: &str| return sa_mod_manager_foundation::datetime::unix_of_local_stamp(&format!("2026-02-03 {time}")).fixture("a stamp");
    // As it was written before the window was told apart, and one start whose
    // launch was noted with its profile.
    let mut wrong = SteamHistory::new(APP);
    wrong.sessions = vec![
        PlaySession { started_unix: unix("20:00:00"), ended_unix: unix("20:41:00"), ..PlaySession::default() },
        PlaySession { started_unix: unix("21:09:50"), ended_unix: unix("22:10:00"), profile: Some("tidy".to_string()), ..PlaySession::default() },
    ];
    made_up.records.write_history(Some(ACCOUNT), &wrong).fixture("the record of before");
    let game = made_up.look(None, None);
    let told: Vec<(WhatRan, u64, Option<&str>)> =
        game.history.sessions.iter().map(|session| return (session.what, session.seconds() / 60, session.profile.as_deref())).collect();
    assert_eq!(told, [(WhatRan::ManagerWindow, 41, None), (WhatRan::ManagerWindow, 10, None), (WhatRan::Game, 60, Some("tidy"))]);
    assert_eq!((game.manager_minutes, game.app.played.and_then(|played| return played.minutes)), (51, Some(60)), "the total stays that of Steam");
    assert_eq!(game.days.iter().map(|day| return (day.day, day.seconds, day.times)).collect::<Vec<_>>(), [(3, 3600, 1)]);
    assert_eq!(made_up.look(None, None).history.sessions, game.history.sessions, "another look adds nothing to it");
    remove_fixture_tree(&made_up.root);
}

#[test]
fn only_an_explicit_question_goes_out_and_it_names_only_the_app()
{
    let made_up = MadeUp::new("steam-play-online");
    assert!(made_up.look(None, None).online.is_none(), "nobody asked");
    let asked = RefCell::new(Vec::new());
    let ask = |address: &str| {
        asked.borrow_mut().push(address.to_string());
        if address.contains("GetNumberOfCurrentPlayers")
        {
            return Ok("{\"response\":{\"player_count\":1234,\"result\":1}}".to_string());
        }
        return Err(AppError::Tool("no connection".to_string()));
    };
    let game = made_up.look(None, Some(&ask));
    assert_eq!(game.online.and_then(|online| return online.players_now), Some(1234));
    assert_eq!(game.problems.len(), 2, "news and store did not answer: {:?}", game.problems);
    let asked = asked.borrow();
    assert_eq!(asked.len(), 3, "a game without achievements has no percentages");
    for address in asked.iter()
    {
        assert!(address.starts_with("https://") && address.contains(APP), "{address}");
        assert!(!address.contains(&format!("={ACCOUNT}")) && !address.contains("7656"), "{address}");
    }
    let later = made_up.look(None, None);
    assert_eq!(later.online.and_then(|online| return online.players_now), Some(1234), "the answer is kept");
    assert!(Question::News.address("4711&steamid=1").is_none(), "only a number is asked about");
    remove_fixture_tree(&made_up.root);
}

#[test]
fn a_record_that_cannot_be_read_is_left_alone()
{
    let made_up = MadeUp::new("steam-play-broken-record");
    made_up.look(None, None);
    let folder = fs::read_dir(made_up.root.join("data")).fixture("the records").flatten().next().fixture("one account").path();
    let record = folder.join("4711.json");
    fs::write(&record, "{ not json").fixture("a broken record");
    let game = made_up.look(None, None);
    assert!(game.problems.iter().any(|problem| return problem.contains("cannot be read")), "{:?}", game.problems);
    assert_eq!(fs::read_to_string(&record).fixture("the record"), "{ not json");
    remove_fixture_tree(&made_up.root);
}

#[test]
fn every_link_names_the_app_and_nobody()
{
    let links = SteamLink::all_of(APP);
    assert!(links.iter().any(|link| return link.id == "steamdb") && links.iter().any(|link| return link.id == "steamhunters"));
    for link in &links
    {
        assert!(link.url.starts_with("https://") && link.url.contains(APP), "{}", link.url);
        assert_eq!(link.is_personal, link.url.contains("/my/"), "{}", link.url);
    }
}
