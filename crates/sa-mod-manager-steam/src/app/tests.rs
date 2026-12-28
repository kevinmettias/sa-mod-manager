//! Tests of everything about one game together, and of what is missing.

use super::*;
use crate::test_files::{APP, TestSteam};

#[test]
fn everything_steam_keeps_of_a_game_is_told()
{
    let steam = TestSteam::with_game("steam-app");
    let app = steam.read();
    assert_eq!(app.gaps, [], "nothing is missing");
    assert_eq!(app.name.as_deref(), Some("Made-up Game"));
    let install = app.install.as_ref().expect("installed");
    assert!(install.is_complete && !install.is_update_waiting);
    assert_eq!((install.build_id, install.language.as_deref(), install.updates), (Some(10), Some("german"), Some("when it is started")));
    assert!(app.is_outdated(), "the list has build 12");
    let played = app.played.as_ref().expect("played");
    assert_eq!((played.minutes, played.minutes_two_weeks, played.last_played_unix), (Some(620), 95, Some(1_700_000_500)));
    assert_eq!(played.launch_options.as_deref(), Some("\"C:/tools/x.exe\" -- %command%"));
    let cloud = app.cloud.as_ref().expect("a game with Steam Cloud");
    assert_eq!((cloud.files, cloud.bytes, cloud.quota_bytes, cloud.newest_unix), (2, 150, Some(1000), Some(1_700_000_350)));
    assert_eq!(cloud.last_sync.as_deref(), Some("synchronized"));
    let extra: Vec<(&str, Option<&str>, bool, Option<bool>)> =
        app.dlc.iter().map(|dlc| return (dlc.app_id.as_str(), dlc.name.as_deref(), dlc.installed, dlc.owned)).collect();
    assert_eq!(extra, [("4712", Some("More of it"), true, Some(true)), ("4720", None, false, Some(false))]);
    assert_eq!(app.unlocked(), 2);
    let percents: Vec<Option<f64>> = app.achievements.iter().map(|achievement| return achievement.global_percent).collect();
    assert_eq!(percents, [Some(57.5), None, Some(3.25)]);
    let captions: Vec<Option<&str>> = app.screenshots.iter().map(|screenshot| return screenshot.caption.as_deref()).collect();
    assert_eq!(captions, [Some("The bridge"), None], "the oldest first, and none from outside the folder");
    let [header] = app.pictures.as_slice() else
    {
        panic!("one picture of a kind: {:?}", app.pictures);
    };
    assert!(header.file.ends_with("0a/library_header.jpg"), "the newer one: {header:?}");
    steam.remove();
}

/// Whoever reads the report must not learn whose it is.
#[test]
fn the_report_does_not_name_the_account()
{
    let steam = TestSteam::with_game("steam-app-private");
    let mut app = steam.read();
    app.screenshots.clear();
    let report = serde_json::to_string(&app).expect("a report");
    assert!(!report.contains("7656119"), "the owner in the manifest: {report}");
    assert!(!report.contains("userdata"), "{report}");
    steam.remove();
}

#[test]
fn what_is_missing_is_a_gap_and_the_rest_is_told()
{
    let steam = TestSteam::empty("steam-app-empty");
    let about = |app: &SteamApp| return app.gaps.iter().map(|gap| return gap.about).collect::<Vec<_>>();
    assert_eq!(about(&steam.read()), ["install", "catalog", "achievements", "play time"]);
    steam.remove();

    let steam = TestSteam::with_game("steam-app-broken");
    for path in [format!("appcache/stats/UserGameStatsSchema_{APP}.bin"), "appcache/packageinfo.vdf".to_string()]
    {
        steam.write(&path, b"\x00not a file of Steam's");
    }
    steam.write_account("760/screenshots.vdf", b"\"screenshots\" {");
    steam.write_account(&format!("config/librarycache/{APP}.json"), b"{");
    let app = steam.read();
    assert_eq!(about(&app), ["owned dlc", "achievements", "screenshots"]);
    assert_eq!(app.played.as_ref().and_then(|played| return played.minutes), Some(620));
    assert!(app.dlc.iter().all(|dlc| return dlc.owned.is_none()), "{:?}", app.dlc);
    assert!(app.gaps.iter().all(|gap| return !gap.reason.contains("userdata")), "{:?}", app.gaps);
    steam.remove();
}

#[test]
fn a_client_nobody_used_has_a_gap_for_the_account()
{
    let steam = TestSteam::with_game("steam-app-nobody");
    let places = SteamPlaces { client: &steam.client, account: None, libraries: &[] };
    let app = read_app(APP, &places);
    assert!(app.gaps.iter().any(|gap| return gap.about == "account"), "{:?}", app.gaps);
    assert_eq!((app.achievements.len(), app.unlocked()), (3, 0));
    steam.remove();
}
