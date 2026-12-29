//! The crashes of a game with what the manager knows about them: the mod whose file
//! one happened in, the run it ended, and what is different since the game last ran well.

use super::compose::{profile_content_index, profile_mods};
use super::game_memory::crash_places::known_crash_places;
use super::steam_play::PlaySession;
use crate::game_launch::{CallPlace, CrashWay, CrashedIn, RecordedCrash, recorded_crashes, way_to_crash};
use crate::capabilities::memory_layout::CrashPlace;
use crate::prelude::{AppError, BTreeMap, Path, log_debug};

/// How long a run goes on in the records after the game is gone, at the most: Windows
/// first writes what it knows of the crash.
const ENDED_WITHIN: u64 = 3 * 60;
/// The clocks of the records are apart by so much at the most.
const LEEWAY: u64 = 10;
/// A game that ran for less than this was not seen to run well.
const LEAST_GOOD: u64 = 5 * 60;

/// A crash, and the mod that brought the file it happened in.
#[derive(Clone, Debug)]
pub struct KnownCrash
{
    pub crash: RecordedCrash,
    pub of_mod: Option<String>,
    /// Who called whom on the way there, when a dump of it is left.
    pub way: Option<CrashWay>,
    /// What the package of the game knows about the place.
    pub known: Option<CrashPlace>,
}

/// The crashes of a game, the newest first.
#[derive(Clone, Debug, Default)]
pub struct CrashHistory
{
    pub crashes: Vec<KnownCrash>,
}

/// The mods that were switched on or off from one run to another, by their ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModsChanged
{
    pub added: Vec<String>,
    pub taken_out: Vec<String>,
}

/// The last time the game ran well before a crash, with the same profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SinceItRanWell
{
    pub ended_unix: u64,
    pub lasted: u64,
    /// `None` where the mods of one of the two runs were not noted at the time.
    pub mods: Option<ModsChanged>,
}

/// The crashes of the game that Windows still has in its log. The mods are those of
/// `profile`: only what a run puts into the game can have crashed in it.
pub fn crash_history(game_root: &Path, profile: &str) -> Result<CrashHistory, AppError>
{
    let crashes = recorded_crashes(game_root);
    let mut ways: Vec<Option<CrashWay>> = crashes.iter().map(|crash| {
        let dump = crash.files.dump.as_ref()?;
        return way_to_crash(dump, game_root).map_err(|why| log_debug!("who called whom in {} cannot be told: {why}", dump.display())).ok();
    }).collect();
    let is_of_game = |within: &CrashedIn| return matches!(within, CrashedIn::GameFile(_));
    let is_in_file = crashes.iter().any(|crash| return is_of_game(&crash.within)) || ways.iter_mut().flatten().any(|way| return places_of(way).any(|place| return is_of_game(&place.within)));
    // To index the files of the mods takes a while, and most crashes are in none of them.
    let index = is_in_file.then(|| return profile_content_index(game_root, profile, &profile_mods(game_root, profile)?)).transpose()?;
    let owner = |within: &CrashedIn| -> Option<String> {
        let CrashedIn::GameFile(path) = within else
        {
            return None;
        };
        let entry = index.as_ref()?.entries.iter().find(|entry| return entry.target.eq_ignore_ascii_case(path))?;
        return entry.deployed_winner().map(str::to_string);
    };
    ways.iter_mut().flatten().flat_map(places_of).for_each(|place| place.of_mod = owner(&place.within));
    let mut places: BTreeMap<String, Vec<CrashPlace>> = BTreeMap::new();
    let mut known_place = |crash: &RecordedCrash| -> Option<CrashPlace> {
        if crash.within != CrashedIn::GameProgram
        {
            return None;
        }
        let of_program = places.entry(crash.program.to_lowercase()).or_insert_with(|| return known_crash_places(game_root, &crash.program));
        return of_program.iter().find(|place| return place.at.contains(&crash.offset)).cloned();
    };
    let known = crashes.into_iter().zip(ways).map(|(crash, way)| return KnownCrash { of_mod: owner(&crash.within), known: known_place(&crash), crash, way });
    return Ok(CrashHistory { crashes: known.collect() });
}

/// Every place on the way to a crash, those of the round that it did not get out of as well.
fn places_of(way: &mut CrashWay) -> impl Iterator<Item = &mut CallPlace>
{
    return way.callers.iter_mut().chain(way.ring.iter_mut().flat_map(|ring| return ring.places.iter_mut()));
}

impl CrashHistory
{
    /// The crash that ended a run which began at `started_unix` and was over some time
    /// from `earliest` to `latest`. A launcher can start a game again after a crash, so
    /// one early in a run did not end it.
    pub fn that_ended(&self, started_unix: u64, earliest: u64, latest: u64) -> Option<&KnownCrash>
    {
        let end = earliest.saturating_sub(ENDED_WITHIN).max(started_unix)..=latest.saturating_add(LEEWAY);
        return self.crashes.iter().find(|known| return end.contains(&known.crash.at_unix));
    }

    /// Every crash at the place of `crash`, itself too, the newest first.
    pub fn at_place_of(&self, crash: &RecordedCrash) -> Vec<&KnownCrash>
    {
        return self.crashes.iter().filter(|known| return known.crash.is_same_place(crash)).collect();
    }

    /// The crashes by their place, the place of the newest crash first, and the newest
    /// crash of each first.
    pub fn by_place(&self) -> Vec<Vec<&KnownCrash>>
    {
        let mut places: Vec<Vec<&KnownCrash>> = Vec::new();
        for known in &self.crashes
        {
            let place = places.iter_mut().find(|place| {
                return place.first().is_some_and(|first| return first.crash.is_same_place(&known.crash));
            });
            match place
            {
                Some(place) => place.push(known),
                None => places.push(vec![known]),
            }
        }
        return places;
    }

    /// The last time the game ran well before the crash, and which mods are different
    /// since. `None` when no record has such a run.
    pub fn since_it_ran_well<'play>(&self, crash: &RecordedCrash, plays: impl Iterator<Item = &'play PlaySession>) -> Option<SinceItRanWell>
    {
        let mut plays: Vec<&PlaySession> = plays.filter(|play| return play.is_play()).collect();
        plays.sort_by_key(|play| return play.started_unix);
        let at = crash.at_unix;
        let crashed = plays.iter().rposition(|play| {
            return play.started_unix <= at.saturating_add(LEEWAY) && at <= play.ended_unix.saturating_add(LEEWAY);
        })?;
        let (before, from) = plays.split_at_checked(crashed)?;
        let crashed = from.first()?;
        let good = before.iter().rfind(|play| {
            let is_same = play.profile == crashed.profile && play.without_mods == crashed.without_mods;
            let is_long = play.seconds() >= LEAST_GOOD;
            return is_same && is_long && play.failed != Some(true) && !self.has_crash_between(play.started_unix, play.ended_unix);
        })?;
        let mods = good.mods.as_ref().zip(crashed.mods.as_ref()).map(|(then, now)| {
            let missing_in = |all: &[String], other: &[String]| return all.iter().filter(|id| return !other.contains(id)).cloned().collect();
            return ModsChanged { added: missing_in(now, then), taken_out: missing_in(then, now) };
        });
        return Some(SinceItRanWell { ended_unix: good.ended_unix, lasted: good.seconds(), mods });
    }

    fn has_crash_between(&self, started_unix: u64, ended_unix: u64) -> bool
    {
        let times = started_unix..=ended_unix.saturating_add(LEEWAY);
        return self.crashes.iter().any(|known| return times.contains(&known.crash.at_unix));
    }
}

#[cfg(test)]
mod tests;
