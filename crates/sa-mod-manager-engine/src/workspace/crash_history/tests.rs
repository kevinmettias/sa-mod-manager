use super::*;
use crate::game_launch::CrashFiles;

const NOON: u64 = 1_700_000_000;
const HOUR: u64 = 60 * 60;

fn crash(at_unix: u64, module: &str, offset: u64) -> RecordedCrash
{
    return RecordedCrash {
        at_unix,
        program: "Skylark.exe".to_string(),
        pid: 7,
        ran_for_seconds: None,
        code: 0xC000_0005,
        module: module.to_string(),
        offset,
        within: CrashedIn::GameFile(module.to_string()),
        files: CrashFiles::default(),
    };
}

fn history(crashes: Vec<RecordedCrash>) -> CrashHistory
{
    return CrashHistory { crashes: crashes.into_iter().map(|crash| return KnownCrash { crash, of_mod: None, way: None, known: None }).collect() };
}

fn play(started_unix: u64, lasted: u64, mods: Option<&[&str]>) -> PlaySession
{
    return PlaySession {
        started_unix,
        ended_unix: started_unix.saturating_add(lasted),
        profile: Some("main".to_string()),
        mods: mods.map(|mods| return mods.iter().map(|id| return (*id).to_string()).collect()),
        failed: Some(false),
        ..PlaySession::default()
    };
}

#[test]
fn a_run_ended_with_the_crash_that_was_at_its_end()
{
    let history = history(vec![crash(NOON, "wings.asi", 5)]);
    let ended = |started: u64, ended: u64| return history.that_ended(started, ended, ended).is_some();
    assert!(ended(NOON.saturating_sub(HOUR), NOON.saturating_add(2)));
    assert!(!ended(NOON.saturating_sub(60), NOON.saturating_add(HOUR)), "the game was played on after it");
    assert!(!ended(NOON.saturating_add(60), NOON.saturating_add(HOUR)), "it was before the run");
    let measured = NOON.saturating_sub(600);
    assert!(history.that_ended(NOON.saturating_sub(HOUR), measured, NOON.saturating_add(60)).is_some(), "it may have ended later than was measured");
}

#[test]
fn crashes_are_told_by_their_place_and_the_place_of_the_last_one_comes_first()
{
    let history = history(vec![crash(NOON, "wings.asi", 5), crash(NOON.saturating_sub(10), "sea.asi", 1), crash(NOON.saturating_sub(20), "wings.asi", 5)]);
    let places = history.by_place();
    let sizes: Vec<usize> = places.iter().map(Vec::len).collect();
    assert_eq!(sizes, [2, 1]);
    assert_eq!(history.at_place_of(&crash(0, "sea.asi", 1)).len(), 1);
}

#[test]
fn what_changed_is_told_from_the_last_run_that_went_well()
{
    let crashed_at = NOON.saturating_add(HOUR);
    let history = history(vec![crash(crashed_at, "wings.asi", 5), crash(NOON.saturating_sub(HOUR), "wings.asi", 5)]);
    let good = play(NOON.saturating_sub(HOUR.saturating_mul(9)), HOUR, Some(&["birds", "trees"]));
    let plays = [
        good.clone(),
        // One that crashed though its program told nothing of it, and one that hardly ran.
        play(NOON.saturating_sub(HOUR.saturating_mul(2)), HOUR, Some(&["wings", "trees"])),
        play(NOON.saturating_sub(600), 30, Some(&["wings", "trees"])),
        play(NOON, HOUR, Some(&["wings", "trees"])),
    ];
    let newest = &history.crashes.first().expect("there is one").crash;
    let since = history.since_it_ran_well(newest, plays.iter()).expect("one run went well");
    let changed = ModsChanged { added: vec!["wings".to_string()], taken_out: vec!["birds".to_string()] };
    assert_eq!(since, SinceItRanWell { ended_unix: good.ended_unix, lasted: HOUR, mods: Some(changed) });
}

#[test]
fn a_run_whose_mods_were_not_noted_says_only_when_it_was()
{
    let history = history(vec![crash(NOON.saturating_add(60), "wings.asi", 5)]);
    let of_other_profile = PlaySession { profile: Some("other".to_string()), ..play(NOON.saturating_sub(HOUR), 1800, None) };
    let newest = &history.crashes.first().expect("there is one").crash;
    let last = play(NOON, 60, Some(&["wings"]));
    assert_eq!(history.since_it_ran_well(newest, [of_other_profile.clone(), last.clone()].iter()), None);
    let good = play(NOON.saturating_sub(HOUR.saturating_mul(3)), HOUR, None);
    let since = history.since_it_ran_well(newest, [good, of_other_profile, last].iter()).expect("one run went well");
    assert_eq!(since.mods, None);
}
