//! `memory show`, `code`, `structure`, `template`, `copy` and `watch`: what is around a place, and what
//! uses it.

use crate::byte_editing::listing::rows;
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::{hex, parse_place};
use crate::live_memory::space::{Space, SpaceBytes};
use crate::live_memory::structure::{Compared, Likely, compared, members};
use crate::live_memory::system::used_places::used_places;
use crate::live_memory::system::watch::{Use, WatchOptions, watch};
use crate::machine_code::reading::{LONGEST, instructions};
use crate::prelude::AppError;
use crate::workspace::file_templates::find_template;
use crate::workspace::game_memory::kept::{keep_structure, kept_structure};
use crate::workspace::game_memory::{GameMemory, Purpose};
use std::io::Write;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use super::super::hex::run_over;
use super::{Given, count, open, print_json_report, told, usage_error};

pub(super) fn show(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let at = memory.place(&place)?;
    let length = given.parsed("--length", count)?.unwrap_or(256).min(0x1_0000);
    let bytes: Vec<Option<u8>> = (0..length).map(|offset| {
        let mut byte = [0];
        let at = at.checked_add(u64::try_from(offset).ok()?)?;
        return memory.program.read(at, &mut byte).then_some(byte[0]);
    }).collect();
    if given.is_json()
    {
        let bytes: Vec<u8> = bytes.into_iter().map_while(|byte| return byte).collect();
        return print_json_report(&serde_json::json!({ "at": at, "place": memory.program.name_of(at), "bytes": hex(&bytes) }));
    }
    println!("{}", memory.program.name_of(at));
    for row in rows(at, &bytes, 16)
    {
        println!("{row}");
    }
    return Ok(());
}

pub(super) fn code(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let at = memory.place(&place)?;
    let most = given.parsed("--limit", count)?.unwrap_or(24);
    let bytes = SpaceBytes(&memory.program).bytes_up_to(at, most.saturating_mul(LONGEST));
    let code = instructions(&bytes, at, memory.program.width(), most);
    if !given.is_json()
    {
        println!("{}", memory.program.name_of(at));
    }
    let names = memory.named_code(at);
    return crate::cli::hex::print_code(&given, &code, &|one| return names.meaning(one));
}

/// Which code of the game and its mods uses a place. Unlike a watch this needs nobody to play.
pub(super) fn uses(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let found = memory.uses_of(memory.place(&place)?);
    let most = given.parsed("--limit", count)?.unwrap_or(100);
    if given.is_json()
    {
        let rows: Vec<_> = found.iter().take(most).map(|used| {
            return serde_json::json!({ "at": used.at, "place": memory.program.name_of(used.at), "text": used.text, "is_code": used.is_code });
        }).collect();
        return print_json_report(&serde_json::json!({ "count": found.len(), "uses": rows }));
    }
    for used in found.iter().take(most)
    {
        println!("{:<28} {}", memory.program.name_of(used.at), used.text);
    }
    println!("{} uses{}", found.len(), if found.len() > most { format!(", {most} shown") } else { String::new() });
    return Ok(());
}

/// The structure beside another one, or beside itself as it was kept. Only what differs is listed.
fn compare_structures(given: &Given, memory: &GameMemory, at: u64, other: &[u8]) -> Result<(), AppError>
{
    let found = compared(&memory.program, at, other);
    let is_wanted = |one: &&Compared| return given.has("--all") || !one.is_same;
    if given.is_json()
    {
        let rows: Vec<_> = found.iter().filter(is_wanted).map(|one| {
            return serde_json::json!({ "offset": one.member.offset, "length": one.member.length, "value": one.member.text, "other": one.other, "is_same": one.is_same });
        }).collect();
        return print_json_report(&serde_json::json!({ "at": at, "members": rows }));
    }
    println!("{}", memory.program.name_of(at));
    for one in found.iter().filter(is_wanted)
    {
        let mark = if one.is_same { ' ' } else { '*' };
        println!("{mark} +{:04X}  {:<28} {}", one.member.offset, one.member.text, one.other.as_deref().unwrap_or("–"));
    }
    println!("{} of {} members differ", found.iter().filter(|one| return !one.is_same).count(), found.len());
    return Ok(());
}

pub(super) fn structure(mut given: Given) -> Result<(), AppError>
{
    if given.has("--since")
    {
        given.nothing_more()?;
        let memory = open(&given, Purpose::Look)?;
        let (at, before) = kept_structure(memory.game_root(), memory.run)?;
        return compare_structures(&given, &memory, at, &before);
    }
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let length = given.parsed("--length", count)?.unwrap_or(0x100).min(0x1_0000);
    let nothing = |at: u64| return told(format!("the game has nothing for some of the {length} bytes from {} on", memory.program.name_of(at)));
    if let Some(other) = given.value("--against")
    {
        let other = memory.place(other)?;
        let bytes = memory.program.bytes(other, length).ok_or_else(|| return nothing(other))?;
        return compare_structures(&given, &memory, memory.place(&place)?, &bytes);
    }
    if given.has("--keep")
    {
        let at = memory.place(&place)?;
        let bytes = memory.program.bytes(at, length).ok_or_else(|| return nothing(at))?;
        keep_structure(memory.game_root(), memory.run, at, &bytes)?;
        println!("kept {length} bytes from {}; `memory structure --since` says what changed in them", memory.program.name_of(at));
        return Ok(());
    }
    let at = memory.place(&place)?;
    let found = members(&memory.program, at, length);
    let kind = |likely: &Likely| return match likely
    {
        Likely::Value(kind) => kind.id(),
        Likely::Pointer(_) => "pointer".to_string(),
    };
    if given.is_json()
    {
        let found: Vec<_> = found.iter().map(|member| {
            return serde_json::json!({ "offset": member.offset, "length": member.length, "type": kind(&member.likely), "value": member.text });
        }).collect();
        return print_json_report(&serde_json::json!({ "at": at, "members": found }));
    }
    println!("{}", memory.program.name_of(at));
    for member in found
    {
        println!("+{:04X}  {:<8} {}", member.offset, kind(&member.likely), member.text);
    }
    return Ok(());
}

/// The bytes from a place on, as if they were a file of their own.
struct FromPlace<'memory>
{
    memory: SpaceBytes<'memory>,
    at: u64,
}

impl ByteSource for FromPlace<'_>
{
    fn end(&self) -> u64
    {
        return self.memory.end().saturating_sub(self.at);
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return self.at.checked_add(at).is_some_and(|at| return self.memory.read(at, into));
    }
}

/// Read what is at a place with a template, as a file is read. Its places count from there, or, with
/// `--absolute`, are addresses, so that it can follow the ones that stand in the memory.
pub(super) fn template(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let path = find_template(given.value("--with").ok_or_else(|| return usage_error("--with names the template"))?)?;
    let memory = open(&given, Purpose::Look)?;
    let at = memory.place(&place)?;
    let whole = SpaceBytes(&memory.program);
    if given.has("--absolute")
    {
        return run_over(&given, &path, &whole, at);
    }
    return run_over(&given, &path, &FromPlace { memory: whole, at }, 0);
}

/// Write a stretch of the memory to a new file.
pub(super) fn copy(mut given: Given) -> Result<(), AppError>
{
    const AT_ONCE: usize = 1 << 20;
    let place = given.word("place")?;
    given.nothing_more()?;
    let length = given.parsed("--length", count)?.ok_or_else(|| return usage_error("--length says how many bytes"))?;
    let out = given.value("--out").ok_or_else(|| return usage_error("--out names the new file"))?;
    let memory = open(&given, Purpose::Look)?;
    let source = FromPlace { memory: SpaceBytes(&memory.program), at: memory.place(&place)? };
    let cannot = |why: &dyn std::fmt::Display| return told(format!("cannot write {out}: {why}"));
    // Read before the file is made, so that a wrong place leaves none behind.
    let missing = || return told(format!("the game has nothing for some of the {length} bytes from {place} on"));
    let first = source.bytes(0, length.min(AT_ONCE)).ok_or_else(missing)?;
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(out).map_err(|err| return cannot(&err))?;
    file.write_all(&first).map_err(|err| return cannot(&err))?;
    let mut done = first.len();
    while done < length
    {
        let at = u64::try_from(done).map_err(|err| return cannot(&err))?;
        let next = source.bytes(at, length.saturating_sub(done).min(AT_ONCE)).ok_or_else(missing)?;
        file.write_all(&next).map_err(|err| return cannot(&err))?;
        done = done.saturating_add(next.len());
    }
    println!("{length} bytes from {} written to {out}", memory.program.name_of(source.at));
    return Ok(());
}

/// Which instructions write to a place, or read it, or that it is run at all. The game stops for a
/// moment at each.
pub(super) fn watch_place(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Change)?;
    let at = memory.place(&place)?;
    let purpose = if given.has("--runs") { Use::Run } else if given.has("--reads") { Use::Access } else { Use::Write };
    let length = given.parsed("--length", |text| return parse_place(text).and_then(|length| return u32::try_from(length).map_err(|err| return err.to_string())))?;
    let seconds = given.parsed("--for", |text| return text.parse::<u64>().map_err(|_| return format!("`{text}` is no number of seconds")))?.unwrap_or(10);
    if given.has("--places")
    {
        return places_of_instruction(&given, &memory, at, seconds);
    }
    let options = WatchOptions { place: at, length: length.unwrap_or(4), purpose, most_time: Duration::from_secs(seconds) };
    if !given.is_json()
    {
        println!("watching {} for {seconds} seconds", memory.program.name_of(at));
    }
    let enough = given.parsed("--limit", count)?.unwrap_or(usize::MAX);
    let hits = watch(&memory.program, &options, &AtomicBool::new(false), &|hits| return hits.len() >= enough).map_err(told)?;
    if given.is_json()
    {
        let hits: Vec<_> = hits.iter().map(|hit| {
            let registers: serde_json::Map<String, serde_json::Value> = hit.registers.iter().map(|(name, value)| return (name.clone(), (*value).into())).collect();
            return serde_json::json!({ "at": hit.at, "place": hit.place, "text": hit.text, "count": hit.count, "registers": registers });
        }).collect();
        return print_json_report(&hits);
    }
    for hit in &hits
    {
        println!("{:<28} {}  ×{}", hit.place, hit.text, hit.count);
        println!("    {}", hit.registers.iter().map(|(name, value)| return format!("{name}={value:X}")).collect::<Vec<_>>().join(" "));
    }
    println!("{} instructions", hits.len());
    return Ok(());
}

/// What an instruction works on: the healths of everybody whom it hurts, and where each of them begins.
fn places_of_instruction(given: &Given, memory: &GameMemory, at: u64, seconds: u64) -> Result<(), AppError>
{
    if !given.is_json()
    {
        println!("watching {} for {seconds} seconds", memory.program.name_of(at));
    }
    let enough = given.parsed("--limit", count)?.unwrap_or(usize::MAX);
    let used = used_places(&memory.program, at, Duration::from_secs(seconds), &AtomicBool::new(false), &|count| return count >= enough).map_err(told)?;
    if given.is_json()
    {
        let places: Vec<_> = used.places.iter().map(|one| {
            let registers: serde_json::Map<String, serde_json::Value> = one.registers.iter().map(|(name, value)| return (name.clone(), (*value).into())).collect();
            return serde_json::json!({
                "at": one.at, "place": memory.program.name_of(one.at), "count": one.count, "value": one.value, "begins": one.begins, "registers": registers,
            });
        }).collect();
        return print_json_report(&serde_json::json!({ "instruction": used.instruction, "offset": used.offset, "places": places }));
    }
    println!("{}", used.instruction);
    for one in &used.places
    {
        let part_of = one.begins.map(|begins| return format!("  of the thing at {begins:X}")).unwrap_or_default();
        println!("{:<20} {:<16}  ×{}{part_of}", memory.program.name_of(one.at), one.value, one.count);
    }
    println!("{} {}", used.places.len(), if used.places.len() == 1 { "place" } else { "places" });
    let mut things = used.places.iter().filter_map(|one| return one.begins);
    if let (Some(first), Some(second)) = (things.next(), things.next())
    {
        println!("`memory structure {first:X} --against {second:X}` shows how two of them differ");
    }
    return Ok(());
}
