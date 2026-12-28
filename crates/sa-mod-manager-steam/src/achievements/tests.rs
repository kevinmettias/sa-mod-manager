//! Tests of reading the achievements of a made-up game.

use super::*;
use crate::test_files::{ACCOUNT, APP, FIRST_UNLOCK, TestSteam};

fn standing(steam: &TestSteam) -> Standing
{
    return read_standing(&steam.client, APP, Some(ACCOUNT)).expect("files that can be read").expect("a list");
}

#[test]
fn an_achievement_has_its_name_its_time_and_its_picture()
{
    let steam = TestSteam::with_game("steam-achievements");
    let standing = standing(&steam);
    let [first, second, third] = standing.achievements.as_slice() else
    {
        panic!("three achievements: {:?}", standing.achievements);
    };
    assert_eq!((first.id.as_str(), first.name.as_str(), first.description.as_str()), ("FIRST", "The First", "Begin."));
    assert_eq!((first.unlocked, first.unlocked_unix), (true, Some(FIRST_UNLOCK)));
    assert!(first.icon.as_ref().is_some_and(|icon| return icon.is_file()), "{first:?}");
    assert_eq!(first.icon_locked, None, "Steam has not fetched it");
    assert_eq!((second.unlocked, second.unlocked_unix), (false, None));
    assert_eq!(second.reported, Some(ReportedProgress { reached: 12.0, needed: 50.0 }));
    assert!(third.hidden && third.unlocked, "{third:?}");
    steam.remove();
}

#[test]
fn a_statistic_is_read_as_the_kind_it_is()
{
    let steam = TestSteam::with_game("steam-stats");
    let stats = standing(&steam).stats;
    let told: Vec<(&str, f64, Option<f64>)> = stats.iter().map(|stat| return (stat.name.as_str(), stat.value, stat.most)).collect();
    assert_eq!(told, [("Jumps", 12.0, Some(50.0)), ("MILES", 12.5, None), ("NEVER", 3.0, None)]);
    steam.remove();
}

#[test]
fn without_a_record_everything_is_locked_and_nothing_is_reported()
{
    let steam = TestSteam::with_game("steam-no-record");
    let standing = read_standing(&steam.client, APP, Some("100")).expect("files").expect("a list");
    assert!(!standing.has_record);
    assert!(standing.achievements.iter().all(|achievement| return !achievement.unlocked && achievement.reported.is_none()));
    assert_eq!(read_standing(&steam.client, "1", None).expect("no file is no error"), None);
    steam.remove();
}
