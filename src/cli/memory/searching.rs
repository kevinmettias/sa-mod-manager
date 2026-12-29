//! `memory scan`, `next`, `found`, `forget` and `pointers`: finding where a value is, and the way to it
//! that still leads there after a restart.

use crate::byte_editing::search::BytePattern;
use crate::byte_editing::values::{TextKind, ValueKind, hex, parse_place};
use crate::live_memory::place::Place;
use crate::live_memory::pointer_search::{PointerMap, PointerOptions, still_leading};
use crate::live_memory::scan::{Area, Condition, Progress, Scan, Sought};
use crate::live_memory::space::Space;
use crate::prelude::AppError;
use crate::workspace::game_memory::kept::{forget_scan, keep_scan, keep_ways, kept_scan, kept_ways};
use crate::workspace::game_memory::{GameMemory, Purpose};
use super::{Given, count, open, print_json_report, told, usage_error};

const USUAL_SHOWN: usize = 20;

/// What to look for in all steps of the search, and the condition for the first.
fn sought(given: &Given, text: &str) -> Result<(Sought, Condition), AppError>
{
    let kind = ValueKind::parse(given.value("--type").unwrap_or("i32")).map_err(|why| return usage_error(&format!("--type: {why}")))?;
    let pattern = |pattern: BytePattern| return (Sought::Pattern(pattern), Condition::Unknown);
    return match kind
    {
        ValueKind::Number(kind, _) => Condition::parse(kind, text).map(|condition| return (Sought::Number(kind), condition)),
        ValueKind::Bytes => BytePattern::parse(text).map(pattern),
        ValueKind::Text(TextKind::Utf8 | TextKind::Latin) if given.has("--any-case") => Ok(pattern(BytePattern::in_any_case(text.as_bytes()))),
        ValueKind::Text(_) => kind.encode(text).map(|bytes| return pattern(BytePattern::exact(&bytes))),
    }.map_err(told);
}

pub(super) fn scan(mut given: Given) -> Result<(), AppError>
{
    let text = given.rest("what to look for, such as 100, 10..20 or unknown")?;
    let (sought, condition) = sought(&given, &text)?;
    let memory = open(&given, Purpose::Look)?;
    let place = |flag: &str| return given.value(flag).map(|text| return memory.place(text)).transpose();
    let is_everywhere = given.has("--all");
    let area = Area {
        range: place("--from")?.unwrap_or(0)..place("--to")?.unwrap_or(u64::MAX),
        // Code and fixed texts lie where the program does not write.
        is_only_writable: !is_everywhere,
        has_mapped: is_everywhere,
        alignment: given.has("--unaligned").then_some(1),
    };
    let scan = Scan::first(&memory.program, sought, &condition, &area, &Progress::default()).map_err(told)?;
    keep_scan(memory.game_root(), memory.run, &scan)?;
    return print_found(&given, &memory, &scan);
}

pub(super) fn next(mut given: Given) -> Result<(), AppError>
{
    let text = given.next_word().unwrap_or_default();
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let mut scan = kept_scan(memory.game_root(), memory.run)?;
    let condition = match scan.sought()
    {
        Sought::Number(_) if text.is_empty() => return Err(usage_error("memory next needs the value now, or changed, same, up or down")),
        Sought::Number(kind) => Condition::parse(*kind, &text).map_err(told)?,
        Sought::Pattern(_) => Condition::Unchanged,
    };
    scan.again(&memory.program, &condition, &Progress::default()).map_err(told)?;
    keep_scan(memory.game_root(), memory.run, &scan)?;
    return print_found(&given, &memory, &scan);
}

pub(super) fn found(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let scan = kept_scan(memory.game_root(), memory.run)?;
    return print_found(&given, &memory, &scan);
}

pub(super) fn forget(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    forget_scan(&given.game_root());
    println!("the search is forgotten");
    return Ok(());
}

fn print_found(given: &Given, memory: &GameMemory, scan: &Scan) -> Result<(), AppError>
{
    let most = given.parsed("--limit", count)?.unwrap_or(USUAL_SHOWN);
    let rows: Vec<(u64, String, String)> = scan.places(most).iter().map(|found| {
        let value = match scan.sought()
        {
            Sought::Number(kind) => {
                let bytes = memory.program.bytes(found.at, kind.length());
                bytes.and_then(|bytes| return kind.decode(&bytes, crate::byte_editing::values::Endian::Little)).map(|number| return number.to_string())
            }
            Sought::Pattern(pattern) => memory.program.bytes(found.at, pattern.length().min(24)).map(|bytes| return hex(&bytes)),
        };
        return (found.at, Place::of(&memory.program, found.at).to_string(), value.unwrap_or_else(|| return "–".to_string()));
    }).collect();
    if given.is_json()
    {
        let rows: Vec<_> = rows.iter().map(|(at, place, value)| return serde_json::json!({ "at": at, "place": place, "value": value })).collect();
        return print_json_report(&serde_json::json!({ "count": scan.count(), "places": rows }));
    }
    for (_, place, value) in &rows
    {
        println!("{place:<28} {value}");
    }
    if scan.is_everything()
    {
        println!("{} places remembered; change the value in the game, then `memory next changed`, `up`, `down` or its value", scan.count());
        return Ok(());
    }
    let more = if scan.count() > u64::try_from(rows.len()).unwrap_or(u64::MAX) { format!(", {} shown", rows.len()) } else { String::new() };
    println!("{} places{more}", scan.count());
    return Ok(());
}

/// Ways over pointers from a module to a place. With `--again` those that were found before are tried
/// against where the value is now, after the game was started anew.
pub(super) fn pointers(mut given: Given) -> Result<(), AppError>
{
    let target = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let target = memory.place(&target)?;
    let ways = if given.has("--again")
    {
        still_leading(&memory.program, &kept_ways(memory.game_root())?, target)
    }
    else
    {
        let usual = PointerOptions::default();
        let options = PointerOptions {
            farthest_step: given.parsed("--step", parse_place)?.unwrap_or(usual.farthest_step),
            depth: given.parsed("--depth", count)?.unwrap_or(usual.depth).clamp(1, 8),
            limit: given.parsed("--limit", count)?.unwrap_or(usual.limit),
            ..usual
        };
        let map = PointerMap::of(&memory.program);
        map.ways_to(&memory.program, target, options)
    };
    keep_ways(memory.game_root(), &ways)?;
    let ways: Vec<String> = ways.iter().map(ToString::to_string).collect();
    if given.is_json()
    {
        return print_json_report(&ways);
    }
    for way in ways.iter().take(USUAL_SHOWN)
    {
        println!("{way}");
    }
    println!("{} ways, all kept; start the game anew, find the value again, and `memory pointers <place> --again` keeps those that still lead there", ways.len());
    return Ok(());
}
