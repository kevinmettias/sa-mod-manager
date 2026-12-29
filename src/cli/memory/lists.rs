//! `memory rows`: a list of equal records in the running game as a table, such as its people or its vehicles.

use crate::live_memory::listed::{Asked, list_at};
use crate::prelude::AppError;
use crate::workspace::game_memory::Purpose;
use super::super::record_lists::{asked_changes, hand_out, read_as, tell};
use super::{Given, count, open, told, usage_error};

pub(super) fn rows(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let every = given.parsed("--every", count)?;
    if every == Some(0)
    {
        return Err(usage_error("--every says how many bytes a record has"));
    }
    let wanted = given.parsed("--length", count)?.map(|count| return u64::try_from(count).unwrap_or(u64::MAX));
    let which = every.map_or(Asked::Around(None), |length| return Asked::Here { length, count: wanted });
    let asked = given.value("--set");
    let memory = open(&given, if asked.is_some() { Purpose::Change } else { Purpose::Look })?;
    let mut found = list_at(&memory.program, memory.place(&place)?, which).map_err(told)?;
    read_as(&given, &found.copy, &mut found.list)?;
    if let Some(asked) = asked
    {
        let changes = asked_changes(&given, &found.copy, &found.list, asked)?;
        return memory.change(&format!("{asked} in a list"), |program| return changes.iter().try_for_each(|(range, bytes)| return program.write(range.start, bytes)).map_err(told));
    }
    if let Some(format) = given.value("--export")
    {
        return hand_out(&given, &found.copy, &found.list, format);
    }
    return tell(&given, &found.copy, &found.list, &found.lengths);
}
