//! `hex find`, `strings` and `compare`: places in files.

use crate::byte_editing::comparison::{Difference, by_place, with_moves};
use crate::byte_editing::search::{Expression, Query, SearchOptions, find_all};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::survey::texts;
use crate::byte_editing::values::{ValueKind, hex, parse_place};
use crate::prelude::AppError;
use super::{Given, count, file, held, limit, print_json_report, stretch, told, usage_error};

const USUAL_MATCHES: usize = 100;
/// Moves are looked for in memory, and in files of this size at most.
const MOST_FOR_MOVES: u64 = 64 * 1024 * 1024;

/// What the words ask for: bytes with `??` for any, or a value of the kind `--type` names.
pub(super) fn query(given: &Given, text: &str) -> Result<Query, AppError>
{
    let kind = given.value("--type").unwrap_or("hex");
    if kind == "regex"
    {
        return Expression::parse(text, given.has("--any-case")).map(Query::Expression).map_err(told);
    }
    let kind = ValueKind::parse(kind).map_err(|why| return usage_error(&format!("--type: {why}")))?;
    let query = match kind
    {
        ValueKind::Text(kind) if given.has("--any-case") => Query::text_in_any_case(kind, text),
        _ => Query::of(kind, text),
    };
    return query.map_err(told);
}

pub(super) fn find(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    let text = given.rest("what to find")?;
    let query = query(&given, &text)?;
    let from = given.parsed("--from", parse_place)?.unwrap_or(0);
    let most = limit(&given, USUAL_MATCHES)?;
    let alignment = given.parsed("--step", parse_place)?.unwrap_or(1).max(1);
    let options = SearchOptions { limit: most, alignment, ..SearchOptions::default() };
    let found = find_all(&file.document, from..file.document.end(), &query, options);
    if given.is_json()
    {
        let found: Vec<_> = found.iter().map(|found| return serde_json::json!({ "at": found.at, "length": found.length })).collect();
        return print_json_report(&found);
    }
    for found in &found
    {
        let around = file.document.bytes_up_to(found.at, found.length.max(16));
        println!("{:08X}  {}  {}", found.at, hex(&around), crate::byte_editing::listing::readable(&around));
    }
    let more = if found.len() == most { ", there may be more: --limit" } else { "" };
    println!("{} found{more}", found.len());
    return Ok(());
}

pub(super) fn strings(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let shortest = given.parsed("--shortest", count)?.unwrap_or(5);
    let search = given.value("--search").map(str::to_lowercase);
    let most = limit(&given, if search.is_some() { usize::MAX } else { 1000 })?;
    let mut found = texts(&file.document, stretch(&given, &file)?, shortest, most);
    if let Some(search) = &search
    {
        found.retain(|found| return found.text.to_lowercase().contains(search));
    }
    if given.is_json()
    {
        let found: Vec<_> = found.iter().map(|found| {
            return serde_json::json!({ "at": found.at, "kind": ValueKind::Text(found.kind).id(), "text": found.text });
        }).collect();
        return print_json_report(&found);
    }
    for found in &found
    {
        println!("{:08X}  {:<7} {}", found.at, ValueKind::Text(found.kind).id(), found.text);
    }
    let more = if found.len() == most { ", there may be more: --limit" } else { "" };
    println!("{} texts{more}", found.len());
    return Ok(());
}

pub(super) fn compare(mut given: Given) -> Result<(), AppError>
{
    let first = file(&mut given)?;
    let second = file(&mut given)?;
    given.nothing_more()?;
    let found = if given.has("--moves")
    {
        if first.document.end().max(second.document.end()) > MOST_FOR_MOVES
        {
            return Err(told("--moves holds both files in memory; these are too large for it".to_string()));
        }
        let whole = |file: &crate::workspace::byte_files::ByteFile| return held(file, &(0..file.document.end()));
        with_moves(&whole(&first)?, &whole(&second)?)
    }
    else
    {
        by_place(&first.document, &second.document)
    };
    if given.is_json()
    {
        let side = |range: &std::ops::Range<u64>| return serde_json::json!({ "at": range.start, "length": range.end.saturating_sub(range.start) });
        let found: Vec<_> = found.iter().map(|found| return serde_json::json!({ "first": side(&found.first), "second": side(&found.second) })).collect();
        return print_json_report(&found);
    }
    let names = first.save_fields();
    let most = limit(&given, USUAL_MATCHES)?;
    for Difference { first: here, second: there } in found.iter().take(most)
    {
        let shown = |file: &crate::workspace::byte_files::ByteFile, range: &std::ops::Range<u64>| {
            let length = range.end.saturating_sub(range.start);
            let bytes = file.document.bytes_up_to(range.start, usize::try_from(length.min(12)).unwrap_or(12));
            return format!("{}{}", hex(&bytes), if length > 12 { format!(" … ({length})") } else { String::new() });
        };
        let place = if here.start == there.start { format!("{:08X}", here.start) } else { format!("{:08X}/{:08X}", here.start, there.start) };
        let field = names.iter().flat_map(|names| return &names.fields).find(|field| {
            let start = u64::try_from(field.offset).unwrap_or(u64::MAX);
            let end = start.saturating_add(u64::try_from(field.length).unwrap_or(0));
            return !field.in_file_name && start < here.end && here.start < end;
        });
        let field = field.map(|field| return format!("  {}", field.path)).unwrap_or_default();
        println!("{place}  {} -> {}{field}", shown(&first, here), shown(&second, there));
    }
    if found.is_empty()
    {
        println!("the files are the same");
        return Ok(());
    }
    let more = if found.len() > most { format!(", {most} shown") } else { String::new() };
    println!("{} differences{more}", found.len());
    return Ok(());
}
