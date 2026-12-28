//! Marking what the game's own list counts as one entry each: random events,
//! races, and the activities the game keeps nothing else about.

use super::body_edit::{Outcome, with_bit};
use super::decoded::Change;
use super::edits::SaveEdit;
use super::items::{self, Race};
use super::word_bit;

/// Entries the game's scripts only ever mark in the list, so that marking them
/// here is all the game does itself.
const MARKED_ALONE: [&str; 28] = [
    "SC_MG_GOLF", "SC_MG_DART", "SC_MG_STRP", "SC_MSC_CIN", "SC_MSC_PPY", "SC_MSC_VEH",
    "SC_MSC_CHP", "SC_MSC_BOO", "SC_MSC_HKR", "SC_MSC_HLD", "SC_FR_BAR", "SC_FR_CIN", "SC_FR_DAR",
    "SC_FR_STR", "SC_FR_GOL", "SC_FR_TEN", "OJHU", "SC_MSC_YOG", "SC_MSC_CAB", "SC_MSC_WSH",
    "SC_MSC_FRG", "SC_MSC_CLT", "SC_MSC_MOD", "SC_MSC_BRB", "SC_MSC_TAT", "SC_MSC_GUN",
    "SC_MSC_WTV", "SC_MSC_STK",
];
const TENNIS: &str = "SC_MG_TENN";
const TENNIS_FLAGS: [&str; 2] = ["TENNIS_SAVE_DATA", "TENNIS_iSavedFlags"];
/// Set with the first win; the entry is marked only while it is not.
const TENNIS_WON_BIT: u32 = 5;

/// The parachute jumps, one bit each. The list has an entry for all those that
/// start on foot or on a motorcycle and one for all from a helicopter.
const JUMPS_DONE: [&str; 2] = ["BASEJUMP_SAVED_STRUCT", "BJ_iCompletedFlags"];
const JUMP_ENTRIES: [(&str, u32); 2] = [("SC_MG_BJUM", 0x1178), ("SC_MG_SKYD", 0x0e87)];
const ALL_JUMPS: u32 = 0x1fff;
/// Set with the last of all the jumps: a parachute is always at hand then.
const JUMPS_FINISHED: [&str; 4] =
    ["FLOW_STRUCT", "MF_CONTROLS_STRUCT", "MF_CONTROL_FLAGIDS", "FLAG_EXTREME4_BJUMPS_FINISHED"];

/// The worst place that still counts as a race done.
const LAST_COUNTED_PLACE: i32 = 3;
const LAST_OFF_ROAD_RACE: i32 = 5;
const LAST_TRIATHLON: i32 = 2;
const LAST_STREET_RACE: u32 = 4;
const OFF_ROAD: &str = "OFFROAD_SAVED_STRUCT";
const TRIATHLONS: &str = "TRIATHLON_SAVED_STRUCT";
const STREET_RACES: &str = "STREET_RACE_SAVED_STRUCT";
const SEA_RACES_WON: [&str; 2] = ["SEA_RACE_SAVED_STRUCT", "iSeaRaceWon"];

impl SaveEdit<'_, '_>
{
    /// Entries of one section of the list, by their place in `labels`.
    pub(super) fn activities(&mut self, labels: &[&str], changes: &[Change]) -> Outcome
    {
        let mut races = Vec::new();
        for change in changes
        {
            let label = labels.get(change.item).copied().ok_or_else(unknown_entry)?;
            let done = change.is_done()?;
            if let Some((_, race)) = items::RACES.iter().find(|(name, _)| return *name == label)
            {
                races.push((*race, label, done));
            }
            else if label == TENNIS
            {
                self.body.set_bit(&TENNIS_FLAGS, TENNIS_WON_BIT, done)?;
                self.list.mark(&mut self.body, label, done)?;
            }
            else if let Some((_, jumps)) = JUMP_ENTRIES.iter().find(|(name, _)| return *name == label)
            {
                self.parachute_jumps(*jumps, done)?;
                self.list.mark(&mut self.body, label, done)?;
            }
            else if MARKED_ALONE.contains(&label)
            {
                self.list.mark(&mut self.body, label, done)?;
            }
            else
            {
                return Err(format!(
                    "the game marks `{label}` from records of its own, so the entry cannot be changed alone"
                ));
            }
        }
        // A race opens the next one, so several are carried out in their order.
        races.sort_unstable();
        for (race, label, done) in races
        {
            self.race(race, done)?;
            self.list.mark(&mut self.body, label, done)?;
        }
        return Ok(());
    }

    /// All the jumps of one kind, by their bits.
    fn parachute_jumps(&mut self, jumps: u32, done: bool) -> Outcome
    {
        let held = self.body.int(&JUMPS_DONE)?.cast_unsigned();
        return self.keep_jumps(if done { held | jumps } else { held & !jumps });
    }

    /// Single jumps. The entry of a kind follows when its last jump is marked, and
    /// when one of its jumps is taken back.
    pub(super) fn single_parachute_jumps(&mut self, changes: &[Change]) -> Outcome
    {
        let mut held = self.body.int(&JUMPS_DONE)?.cast_unsigned();
        let mut taken_back = 0;
        for change in changes
        {
            held = with_bit(held, change.number()?, change.is_done()?)?;
            taken_back = with_bit(taken_back, change.number()?, !change.is_done()?)?;
        }
        self.keep_jumps(held)?;
        for (label, jumps) in JUMP_ENTRIES
        {
            if held & jumps == jumps
            {
                self.list.mark(&mut self.body, label, true)?;
            }
            else if taken_back & jumps != 0
            {
                self.list.mark(&mut self.body, label, false)?;
            }
        }
        return Ok(());
    }

    fn keep_jumps(&mut self, jumps: u32) -> Outcome
    {
        self.body.set_int(&JUMPS_DONE, jumps.cast_signed())?;
        return self.body.set_int(&JUMPS_FINISHED, i32::from(jumps & ALL_JUMPS == ALL_JUMPS));
    }

    /// What finishing a race among the first three writes: the place or a won
    /// flag, and the race that opens next. The races it opened stay open when
    /// it is taken back.
    fn race(&mut self, race: Race, done: bool) -> Outcome
    {
        return match race
        {
            Race::OffRoad(number) =>
            {
                let place = format!("OFFROAD_RANKS_BestRank_{number}");
                self.placed_race(
                    &[OFF_ROAD, "OFFROAD_RANKS", &place],
                    &[OFF_ROAD, "OFFROAD_eCurrentRace"],
                    (number, LAST_OFF_ROAD_RACE),
                    done,
                )
            }
            Race::Triathlon(number) =>
            {
                let place = format!("TRI_RANKS_BestRank_{number}");
                self.placed_race(
                    &[TRIATHLONS, "TRI_RANKS", &place],
                    &[TRIATHLONS, "TRIATHLON_eCurrentUnlock"],
                    (number, LAST_TRIATHLON),
                    done,
                )
            }
            Race::Street(number) => self.street_race(number, done),
            Race::Sea(number) => self.body.set_bit(&SEA_RACES_WON, number, done),
        };
    }

    /// A race that keeps its best place. `open` is the number of the last race
    /// that is open.
    fn placed_race(
        &mut self,
        place: &[&str],
        open: &[&str],
        (number, last): (u32, i32),
        done: bool,
    ) -> Outcome
    {
        if !done
        {
            return self.body.set_int(place, 0);
        }
        let number = i32::try_from(number).map_err(|_| return unknown_entry())?;
        let opened = self.body.int(open)?.max(0);
        if number > opened
        {
            return Err(not_open(number));
        }
        if !(1..=LAST_COUNTED_PLACE).contains(&self.body.int(place)?)
        {
            self.body.set_int(place, LAST_COUNTED_PLACE)?;
        }
        if number == opened && number < last
        {
            self.body.set_int(open, number.saturating_add(1))?;
        }
        return Ok(());
    }

    fn street_race(&mut self, number: u32, done: bool) -> Outcome
    {
        let open = [STREET_RACES, "iStreetRaceUnlocked"];
        let won = [STREET_RACES, "iStreetRaceWon"];
        let next = [STREET_RACES, "eStreetRaceToUnlock"];
        if done
        {
            if word_bit(&[self.body.int(&open)?.cast_unsigned()], number) != Some(true)
            {
                return Err(not_open(i32::try_from(number).unwrap_or(0)));
            }
            if number < LAST_STREET_RACE
            {
                let following = number.saturating_add(1);
                self.body.set_bit(&open, following, true)?;
                let following = i32::try_from(following).unwrap_or(0);
                if self.body.int(&next)? < following
                {
                    self.body.set_int(&next, following)?;
                }
            }
        }
        return self.body.set_bit(&won, number, done);
    }

    /// A random event: its entry, and the note that keeps it from happening
    /// again.
    pub(super) fn random_events(&mut self, changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            let event = items::EVENTS.get(change.item).copied().ok_or_else(unknown_entry)?;
            let done = change.is_done()?;
            let name = format!("RAND_EVENT_Var{}", event.kind);
            let place = ["RANDOM_EVENTS_SAVED", "RE_VAR_COMPLETE", &name];
            match event.variation
            {
                Some(variation) => self.body.set_bit(&place, variation, done)?,
                None => self.body.set_int(&place, i32::from(done))?,
            }
            self.list.mark(&mut self.body, event.label, done)?;
        }
        return Ok(());
    }
}

fn unknown_entry() -> String
{
    return "the game's list has no entry of this number".to_owned();
}

fn not_open(number: i32) -> String
{
    return format!(
        "race {} of this series is not open yet: the game opens a race once the one before it is done",
        number.saturating_add(1)
    );
}
