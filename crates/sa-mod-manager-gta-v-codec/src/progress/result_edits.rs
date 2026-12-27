//! Changing the best result of something the save already holds as passed: a
//! gold medal, a better or a worse one, or another place in a race.
//!
//! What was never passed has more to it than a result (the story, what it
//! unlocks), so that is refused.

use super::body_edit::Outcome;
use super::decoded::Change;
use super::edits::SaveEdit;
use super::results::{FLIGHT_SCHOOL_OWNERS, OFF_ROAD_RACES, RANGE_OWNERS, STRANGER_PASSED_BIT, TRIATHLONS};
use super::{items, word_bit};

const GOLDS: [&str; 2] = ["FLOW_CUSTOM_STRUCT", "iMissionGolds"];
/// The result in percent that is a gold medal.
const FULL: i32 = 100;
const GOLD: i32 = 3;
/// The result the game stores with a bronze, a silver and a gold rampage.
const RAMPAGE_RESULTS: [i32; 3] = [50, 75, 100];
const RAMPAGES: &str = "RC_RAMPAGE_";
/// Where the lessons and the range rounds start among the medals.
const FIRST_LESSON: usize = 5;
const FIRST_ROUND: usize = 17;
const LAST_PLACE: i32 = 3;

impl SaveEdit<'_, '_>
{
    pub(super) fn mission_results(&mut self, changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            let mission = items::MISSION_RESULTS.get(change.item).ok_or_else(unknown_result)?;
            let record = format!("MF_MISSION_STRUCT_{}", mission.index);
            let place = |member: &'static str| return ["FLOW_STRUCT", "MF_MISSION_ARRAY", &record, member];
            if self.body.int(&place("completed"))? != 1
            {
                return Err(not_passed(mission.label));
            }
            self.set_result(&place("fStatCompletion"), change.to)?;
        }
        return Ok(());
    }

    pub(super) fn stranger_results(&mut self, changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            let name = items::STRANGER_RESULTS.get(change.item).copied().ok_or_else(unknown_result)?;
            if name.starts_with(RAMPAGES)
            {
                return Err("the result of a rampage follows its medal; change the medal".to_owned());
            }
            let flags = self.body.int(&["SAVED_RANDOM_CHARACTERS", name, "RC_FLAGS"])?.cast_unsigned();
            if word_bit(&[flags], STRANGER_PASSED_BIT) != Some(true)
            {
                return Err(not_passed(name));
            }
            self.set_result(&["SAVED_RANDOM_CHARACTERS", name, "fStatCompletion"], change.to)?;
        }
        return Ok(());
    }

    /// Store a result in percent, and move the game's count of gold medals.
    fn set_result(&mut self, place: &[&str], percent: i32) -> Outcome
    {
        if !(0..=FULL).contains(&percent)
        {
            return Err(format!("{percent} is not between 0 and {FULL}"));
        }
        let was_gold = self.body.float(place)? >= 100.0;
        self.body.set_float(place, f32::from(i16::try_from(percent).unwrap_or_default()))?;
        let moved = i32::from(percent == FULL).saturating_sub(i32::from(was_gold));
        if moved != 0
        {
            let golds = self.body.int(&GOLDS)?.saturating_add(moved);
            self.body.set_int(&GOLDS, golds)?;
        }
        return Ok(());
    }

    pub(super) fn medals(&mut self, changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            if change.from < 1
            {
                return Err("a medal can be changed once the game has given one for it".to_owned());
            }
            if !(1..=GOLD).contains(&change.to)
            {
                return Err("a medal is 1 for bronze, 2 for silver or 3 for gold".to_owned());
            }
            if let Some(round) = change.item.checked_sub(FIRST_ROUND)
            {
                let member = format!("SRANGE_ROUND{round}_MEDAL");
                let places = RANGE_OWNERS.map(|owner| {
                    return ["SHOOTING_RANGE_SAVED_ARRAY", owner, "SRANGE_ROUND_ARRAY", &member];
                });
                self.best_medal(&places, change.to)?;
            }
            else if let Some(lesson) = change.item.checked_sub(FIRST_LESSON)
            {
                let (lesson, _) = items::FLIGHT_LESSONS.get(lesson).ok_or_else(unknown_result)?;
                let places = FLIGHT_SCHOOL_OWNERS
                    .map(|owner| return ["PILOT_SCHOOL_SAVED_ARRAY", owner, *lesson, "eMedal"]);
                self.best_medal(&places, change.to)?;
            }
            else
            {
                self.rampage_medal(change.item.saturating_add(1), change.to)?;
            }
        }
        return Ok(());
    }

    /// A rampage keeps its medal, and the same as a result in percent.
    fn rampage_medal(&mut self, number: usize, medal: i32) -> Outcome
    {
        let rampage = format!("Rampage{number}");
        let place = ["RAMPAGE_SAVED_ARRAY", "structRampagePlayerData", &rampage, "MedalIndex"];
        self.body.set_int(&place, medal)?;
        let percent = medal
            .checked_sub(1)
            .and_then(|medal| return usize::try_from(medal).ok())
            .and_then(|medal| return RAMPAGE_RESULTS.get(medal).copied())
            .ok_or_else(unknown_result)?;
        let stranger = format!("{RAMPAGES}{number}");
        return self.set_result(&["SAVED_RANDOM_CHARACTERS", &stranger, "fStatCompletion"], percent);
    }

    /// Each character has his own medal, and the best of them counts: a better
    /// one goes to the character who already leads, a worse one to all who are
    /// above it.
    fn best_medal(&mut self, places: &[[&str; 4]], wanted: i32) -> Outcome
    {
        let mut held = Vec::with_capacity(places.len());
        for place in places
        {
            held.push(self.body.int(place)?);
        }
        let best = held.iter().copied().max().unwrap_or(0);
        let mut raised = false;
        for (place, medal) in places.iter().zip(held)
        {
            let leads = medal == best && !raised;
            if medal > wanted || (wanted > best && leads)
            {
                self.body.set_int(place, wanted)?;
                raised = raised || wanted > best;
            }
        }
        return Ok(());
    }

    pub(super) fn places(&mut self, changes: &[Change]) -> Outcome
    {
        let triathlons = usize::try_from(TRIATHLONS).unwrap_or(0);
        for change in changes
        {
            if !(1..=LAST_PLACE).contains(&change.to)
            {
                return Err("the game counts the first three places of a race".to_owned());
            }
            let (saved, ranks, member) = match change.item.checked_sub(triathlons)
            {
                None => ("TRIATHLON_SAVED_STRUCT", "TRI_RANKS", format!("TRI_RANKS_BestRank_{}", change.item)),
                Some(race) if race < usize::try_from(OFF_ROAD_RACES).unwrap_or(0) =>
                {
                    ("OFFROAD_SAVED_STRUCT", "OFFROAD_RANKS", format!("OFFROAD_RANKS_BestRank_{race}"))
                }
                Some(_) => return Err(unknown_result()),
            };
            let place = [saved, ranks, &member];
            if self.body.int(&place)? < 1
            {
                return Err("the race has to be done before its place can change".to_owned());
            }
            self.body.set_int(&place, change.to)?;
        }
        return Ok(());
    }
}

fn unknown_result() -> String
{
    return "the game keeps no result of this number".to_owned();
}

fn not_passed(name: &str) -> String
{
    return format!("`{name}` is not passed in this save, so it has no result to change");
}
