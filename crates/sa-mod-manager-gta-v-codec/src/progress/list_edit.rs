//! Marking entries of the game's own completion list, and the figures the game
//! works out from the list: `completionpercentage_controller.c` adds them up
//! again at every start, and they are written here the same way.

use super::body_edit::{BodyEdit, Outcome, not_recorded};
use super::{Instance, PACKED_BASE, WIDE_BITS, read_label};
use crate::pso::{Container, KIND_FLOAT, KIND_INT, KIND_STRING, KIND_STRUCTURE};
use crate::read_u32_be;

const LIST: &str = "COMP_PERCENT_SAVED_ARRAY";
/// The packed flag of the first entry; the others follow in list order.
const FIRST_ENTRY_FLAG: u32 = 891;
/// The game asks for this many random events, and counts no more.
const EVENTS_NEEDED: i32 = 14;
const EVENT_SHARE: f32 = 4.0;

/// The groups that count, by the number the entries carry, with the points a
/// complete one is worth: 100 together.
const MISSIONS: Group = Group { number: 1, points: 55.0 };
const HOBBIES: Group = Group { number: 3, points: 10.0 };
const ODD_JOBS: Group = Group { number: 5, points: 0.0 };
const STRANGERS: Group = Group { number: 7, points: 10.0 };
const EVENTS: Group = Group { number: 9, points: 5.0 };
const MISCELLANEOUS: Group = Group { number: 11, points: 15.0 };
const FRIENDS: Group = Group { number: 13, points: 5.0 };

#[derive(Clone, Copy)]
struct Group
{
    number: i32,
    points: f32,
}

struct Entry
{
    label: String,
    group: i32,
    weight: f32,
    done: bool,
    done_at: usize,
    /// Where a finished random event took place.
    place_at: [usize; 2],
}

/// The list as it is being changed.
pub(super) struct ListEdit
{
    entries: Vec<Entry>,
    changed: bool,
}

/// One group's entries: done, all of them, and the points of the done ones.
struct Tally
{
    done: i32,
    available: i32,
    points: f32,
}

impl ListEdit
{
    /// `None` when the save holds no complete list.
    pub(super) fn read(container: &Container<'_>) -> Option<Self>
    {
        let script = super::ScriptBlock::find(container)?;
        let array = script.structure(LIST)?.structure("struct_g_CompletionPercentage")?;
        let entries: Option<Vec<Entry>> = array
            .members
            .iter()
            .filter(|member| return member.kind == KIND_STRUCTURE)
            .map(|member| {
                let base = array.base.checked_add(member.offset)?;
                return read_entry(&Instance::new(container, member.reference, base)?);
            })
            .collect();
        return Some(Self { entries: entries?, changed: false });
    }

    pub(super) fn is_done(&self, label: &str) -> bool
    {
        return self.entries.iter().any(|entry| return entry.label == label && entry.done);
    }

    /// Mark one entry, the way the script that finishes it does: its done flag
    /// and a packed flag of its own.
    pub(super) fn mark(&mut self, body: &mut BodyEdit<'_, '_>, label: &str, done: bool) -> Outcome
    {
        let place = self.entries.iter().position(|entry| return entry.label == label);
        let place = place.ok_or_else(|| return not_recorded(label))?;
        let entry = self.entries.get_mut(place).ok_or_else(|| return not_recorded(label))?;
        if entry.done == done
        {
            return Ok(());
        }
        entry.done = done;
        body.write(entry.done_at, u32::from(done));
        if !done
        {
            for at in entry.place_at
            {
                body.write(at, 0.0f32.to_bits());
            }
        }
        let number = u32::try_from(place).map_err(|_| return not_recorded(label))?;
        set_packed_flag(body, FIRST_ENTRY_FLAG.saturating_add(number), done)?;
        self.changed = true;
        return Ok(());
    }

    /// Write the percentage and the counters that follow from the list.
    pub(super) fn settle(&self, body: &mut BodyEdit<'_, '_>) -> Outcome
    {
        if !self.changed
        {
            return Ok(());
        }
        let missions = self.tally(MISSIONS);
        let hobbies = self.tally(HOBBIES);
        let odd_jobs = self.tally(ODD_JOBS);
        let strangers = self.tally(STRANGERS);
        let events = self.tally(EVENTS);
        let miscellaneous = self.tally(MISCELLANEOUS);
        let friends = self.tally(FRIENDS);
        let mut percentage = 0.0;
        for tally in [&missions, &hobbies, &odd_jobs, &strangers, &events, &miscellaneous, &friends]
        {
            percentage += tally.points;
        }
        body.set_float(&[LIST, "Game_Complete_Percentage"], percentage)?;
        body.show_float_stat("TOTAL_PROGRESS_MADE", percentage);
        let counted_events = events.done.min(EVENTS_NEEDED);
        let extras = miscellaneous.done.saturating_add(friends.done);
        for (name, value) in [
            ("NUM_MISSIONS_COMPLETED", missions.done),
            ("NUM_MINIGAMES_COMPLETED", hobbies.done),
            ("NUM_ODDJOBS_COMPLETED", odd_jobs.done),
            ("NUM_RNDPEOPLE_COMPLETED", strangers.done),
            ("NUM_RNDEVENTS_COMPLETED", counted_events),
            ("NUM_MISC_COMPLETED", extras),
        ]
        {
            body.show_stat(name, value);
        }
        for (name, done, available) in [
            ("PERCENT_STORY_MISSIONS", missions.done, missions.available),
            (
                "PERCENT_AMBIENT_MISSIONS",
                strangers.done.saturating_add(counted_events),
                strangers.available.saturating_add(EVENTS_NEEDED),
            ),
            (
                "PERCENT_ODDJOBS",
                odd_jobs.done.saturating_add(hobbies.done),
                odd_jobs.available.saturating_add(hobbies.available),
            ),
        ]
        {
            if let Some(share) = percent(done, available)
            {
                body.show_stat(name, share);
            }
        }
        return Ok(());
    }

    fn tally(&self, group: Group) -> Tally
    {
        let mut tally = Tally { done: 0, available: 0, points: 0.0 };
        let share = if group.number == EVENTS.number { EVENT_SHARE } else { 1.0 };
        for entry in self.entries.iter().filter(|entry| return entry.group == group.number)
        {
            tally.available = tally.available.saturating_add(1);
            if entry.done
            {
                tally.done = tally.done.saturating_add(1);
                tally.points += entry.weight * share;
            }
        }
        let enough = group.number == EVENTS.number && tally.done >= EVENTS_NEEDED;
        if enough || (tally.available > 0 && tally.done == tally.available)
        {
            tally.points = group.points;
        }
        return tally;
    }
}

fn read_entry(entry: &Instance<'_, '_>) -> Option<Entry>
{
    let body = entry.container.body();
    let at = |name: &str, kind: u8| return entry.member(name, kind).map(|(_, at)| return at);
    let done_at = at("Marked_as_Completed", KIND_INT)?;
    return Some(Entry {
        label: read_label(body, at("CompPercentage_Label", KIND_STRING)?)?,
        group: entry.int("CompPercentage_Grouping")?,
        weight: entry.float("CompPercentage_Weighting")?,
        done: read_u32_be(body, done_at)? == 1,
        done_at,
        place_at: [
            at("Runtime_defined_location_X", KIND_FLOAT)?,
            at("Runtime_defined_location_Y", KIND_FLOAT)?,
        ],
    });
}

/// Set a flag the scripts address by one running number.
pub(super) fn set_packed_flag(body: &mut BodyEdit<'_, '_>, index: u32, on: bool) -> Outcome
{
    let (name, bit) = packed_place(index)?;
    return body.set_wide_bit(&name, bit, on);
}

pub(super) fn packed_flag(body: &BodyEdit<'_, '_>, index: u32) -> Outcome<bool>
{
    let (name, bit) = packed_place(index)?;
    return Ok(super::wide_bit(body.wide_bits(&name)?, bit).unwrap_or(false));
}

fn packed_place(index: u32) -> Outcome<(String, u32)>
{
    let missing = || return not_recorded("SP_PSTAT_BOOL");
    let place = index.checked_sub(PACKED_BASE).ok_or_else(missing)?;
    let word = place.checked_div(WIDE_BITS).ok_or_else(missing)?;
    let bit = place.checked_rem(WIDE_BITS).ok_or_else(missing)?;
    return Ok((format!("SP_PSTAT_BOOL{word}"), bit));
}

/// `part` of `whole` in percent, rounded down as the scripts do.
pub(super) fn percent(part: i32, whole: i32) -> Option<i32>
{
    return part.checked_mul(100)?.checked_div(whole);
}
