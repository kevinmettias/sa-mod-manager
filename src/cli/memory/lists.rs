//! `memory rows`: a list in the running game as a table, such as its people or its vehicles. A list that a package
//! knows goes by its name, and any other is found around a place.

use crate::live_memory::listed::{Asked, list_at};
use crate::live_memory::table::Entry;
use crate::live_memory::things::{Thing, Things};
use crate::prelude::AppError;
use crate::workspace::game_memory::{GameMemory, Purpose};
use super::super::record_lists::{asked_changes, hand_out, print_table, read_as, rows_named, tell};
use super::{Given, count, open, print_json_report, told, usage_error};

const USUAL_THINGS: usize = 60;

pub(super) fn rows(mut given: Given) -> Result<(), AppError>
{
    let Some(place) = given.next_word() else
    {
        return tell_known(&given);
    };
    given.nothing_more()?;
    let memory = open(&given, if given.value("--set").is_some() || given.has("--go") { Purpose::Change } else { Purpose::Look })?;
    if let Some(things) = memory.lists.iter().find(|things| return things.id.eq_ignore_ascii_case(&place) || things.name.eq_ignore_ascii_case(&place))
    {
        return known(&given, &memory, things);
    }
    let every = given.parsed("--every", count)?;
    if every == Some(0)
    {
        return Err(usage_error("--every says how many bytes a record has"));
    }
    let wanted = given.parsed("--length", count)?.map(|count| return u64::try_from(count).unwrap_or(u64::MAX));
    let which = every.map_or(Asked::Around(None), |length| return Asked::Here { length, count: wanted });
    let asked = given.value("--set");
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

/// The lists that the packages know for this version of the game.
fn tell_known(given: &Given) -> Result<(), AppError>
{
    let memory = open(given, Purpose::Look)?;
    let columns = |things: &Things| return things.columns.iter().map(|column| return column.name.clone()).collect::<Vec<_>>();
    if given.is_json()
    {
        let lists: Vec<_> = memory.lists.iter().map(|things| return serde_json::json!({ "id": things.id, "name": things.name, "note": things.note, "columns": columns(things) })).collect();
        return print_json_report(&lists);
    }
    for things in &memory.lists
    {
        println!("{:<12} {}: {}", things.id, things.name, columns(things).join(", "));
    }
    if memory.lists.is_empty()
    {
        println!("no package knows a list for this game");
    }
    println!("`memory rows <list>` shows one, and `memory rows <place>` finds the list that a value stands in");
    return Ok(());
}

fn shown(thing: &Thing, column: usize) -> String
{
    let Some(cell) = thing.cells.get(column) else
    {
        return String::new();
    };
    return cell.choice.clone().or_else(|| return cell.text.clone()).unwrap_or_else(|| return "\u{2013}".to_string());
}

/// One of the known lists: all that is there, or those that `--search` finds and `--row` names.
fn known(given: &Given, memory: &GameMemory, things: &Things) -> Result<(), AppError>
{
    if given.has("--go")
    {
        return go_there(given, memory, things);
    }
    let sought = given.value("--search").unwrap_or_default().to_lowercase();
    let within = given.parsed("--within", |text| return text.parse::<f64>().map_err(|_| return format!("`{text}` is no distance")))?;
    let numbers = given.parsed("--row", rows_named)?;
    let mut seen = things.look(&memory.program).map_err(told)?;
    let all = seen.len();
    // A thing keeps its number for as long as it is there, whoever comes and goes beside it.
    seen.retain(|thing| return numbers.as_ref().is_none_or(|numbers| return numbers.contains(&thing.slot.saturating_add(1))));
    seen.retain(|thing| return sought.is_empty() || (0..thing.cells.len()).any(|column| return shown(thing, column).to_lowercase().contains(&sought)));
    seen.retain(|thing| return within.is_none_or(|most| return thing.away.is_some_and(|away| return away <= most)));
    // The nearest first, and those of which it is not known at the end.
    seen.sort_by(|one, other| return one.away.unwrap_or(f64::INFINITY).total_cmp(&other.away.unwrap_or(f64::INFINITY)));
    if let Some(asked) = given.value("--set")
    {
        return change(memory, things, &seen, asked);
    }
    if given.is_json()
    {
        let rows: Vec<_> = seen.iter().map(|thing| {
            let values: Vec<_> = things.columns.iter().zip(&thing.cells).map(|(column, cell)| return serde_json::json!({ "id": column.id, "value": cell.text, "choice": cell.choice })).collect();
            return serde_json::json!({ "row": thing.slot.saturating_add(1), "at": thing.at, "away": thing.away, "values": values });
        }).collect();
        return print_json_report(&serde_json::json!({ "list": things.id, "count": all, "rows": rows }));
    }
    let most = given.parsed("--limit", count)?.unwrap_or(USUAL_THINGS);
    let (has_away, away) = (things.near.is_some(), |thing: &Thing| return thing.away.map_or("\u{2013}".to_string(), |away| return format!("{away:.0} m")));
    let head = ["row".to_string(), "at".to_string()].into_iter().chain(has_away.then(|| return "away".to_string())).chain(things.columns.iter().map(|column| return column.name.clone()));
    let mut table: Vec<Vec<String>> = vec![head.collect()];
    table.extend(seen.iter().take(most).map(|thing| {
        let cells = (0..thing.cells.len()).map(|column| return shown(thing, column));
        return [thing.slot.saturating_add(1).to_string(), format!("{:X}", thing.at)].into_iter().chain(has_away.then(|| return away(thing))).chain(cells).collect();
    }));
    print_table(&table);
    let part = if seen.len() == all { String::new() } else { format!(", {} of them shown", seen.len().min(most)) };
    println!("{}: {all} there now{part}", things.name);
    return Ok(());
}

/// Put the person who plays beside the one that `--row` names.
fn go_there(given: &Given, memory: &GameMemory, things: &Things) -> Result<(), AppError>
{
    let row = given.parsed("--row", rows_named)?.filter(|rows| return rows.start() == rows.end());
    let row = *row.ok_or_else(|| return usage_error("--row says to which one, such as --row 12"))?.start();
    memory.go_beside(things, row.saturating_sub(1))?;
    println!("you are beside number {row} of {}; `memory undo` puts you back", things.name);
    return Ok(());
}

/// `health=500`: let a column say so for all of these.
fn change(memory: &GameMemory, things: &Things, seen: &[Thing], asked: &str) -> Result<(), AppError>
{
    let (name, value) = asked.split_once('=').ok_or_else(|| return usage_error("--set names a column and its new value, such as health=500"))?;
    let column: &Entry = things.column(name.trim()).ok_or_else(|| {
        let names: Vec<&str> = things.columns.iter().map(|column| return column.id.as_str()).collect();
        return told(format!("{} have no `{}`; there are {}", things.name, name.trim(), names.join(", ")));
    })?;
    let places: Vec<(u64, u64)> = seen.iter().map(|thing| return (thing.slot, thing.at)).collect();
    let what = format!("{} = {value} for {} of {}", column.name, places.len(), things.name);
    let written = memory.change(&what, |program| return things.write(program, column, &places, value).map_err(told))?;
    println!("{} = {value}: {written} of {}", column.name, things.name);
    return Ok(());
}
