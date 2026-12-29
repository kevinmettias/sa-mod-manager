//! `hex find`, `strings` and `compare`: places in files.

use crate::byte_editing::comparison::{Difference, by_place, with_moves};
use crate::byte_editing::search::{Expression, Query, SearchOptions, find_all};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::survey::texts;
use crate::byte_editing::values::{ValueKind, hex, parse_place};
use crate::byte_templates::{NamedDifference, NamedValue, RunOptions, ValueDifferences, compared};
use crate::prelude::{AppError, Path, PathBuf};
use crate::workspace::byte_files::{ByteFile, files_of_folder, files_of_mods, find_in_files, name_insides};
use crate::workspace::file_templates::{find_template, read_template};
use std::sync::atomic::AtomicBool;
use super::texts::given_table;
use super::{Given, count, file, held, limit, print_json_report, stretch, told, usage_error};

const USUAL_MATCHES: usize = 100;
/// So many places of each file are listed when many files are searched.
const USUAL_IN_EACH: usize = 3;
/// Moves are looked for in memory, and in files of this size at most.
const MOST_FOR_MOVES: u64 = 64 * 1024 * 1024;

/// What the words ask for: bytes with `??` for any, or a value of the kind `--type` names.
pub(super) fn query(given: &Given, text: &str) -> Result<Query, AppError>
{
    if let Some(table) = given_table(given)?
    {
        return table.query(text).map_err(told);
    }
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

/// Search a folder, or with `--mods` the files of every mod of the game. The words are what to find.
fn find_in_many(given: &mut Given, folder: Option<&Path>) -> Result<(), AppError>
{
    let text = given.rest("what to find")?;
    let query = query(given, &text)?;
    let names: Vec<String> = given.value("--name").map(|names| return names.split(';').map(|name| return name.trim().to_string()).collect()).unwrap_or_default();
    let groups = match folder
    {
        Some(folder) => files_of_folder(folder, &names)?,
        None => files_of_mods(&given.game_root(), &names)?,
    };
    let alignment = given.parsed("--step", parse_place)?.unwrap_or(1).max(1);
    let options = SearchOptions { limit: limit(given, USUAL_IN_EACH)?, alignment, ..SearchOptions::default() };
    let mut found = find_in_files(&groups, &query, options, &AtomicBool::new(false));
    let game = (folder.is_none() || given.value("--game").is_some()).then(|| return given.game_root());
    name_insides(&mut found, game.as_deref());
    if given.is_json()
    {
        let files: Vec<_> = found.files.iter().map(|file| {
            let places: Vec<_> = file.places.iter().map(|place| {
                let inside = place.inside.as_ref().map(|(name, at)| return serde_json::json!({ "file": name, "at": at }));
                return serde_json::json!({ "at": place.found.at, "length": place.found.length, "inside": inside });
            }).collect();
            let owner = Some(&file.group).filter(|group| return !group.is_empty());
            return serde_json::json!({ "mod": owner, "file": file.path, "places": places, "has_more": file.is_cut });
        }).collect();
        let not_read: Vec<_> = found.not_read.iter().map(|(path, why)| return serde_json::json!({ "file": path, "why": why })).collect();
        return print_json_report(&serde_json::json!({ "searched": found.searched, "files": files, "not_read": not_read }));
    }
    for file in &found.files
    {
        println!("{}{}", if file.group.is_empty() { String::new() } else { format!("{}: ", file.group) }, file.name);
        for place in &file.places
        {
            let inside = place.inside.as_ref().map(|(name, at)| return format!("  in {name} at {at:X}")).unwrap_or_default();
            println!("  {:08X}  {}  {}{inside}", place.found.at, hex(&place.bytes), crate::byte_editing::listing::readable(&place.bytes));
        }
        if file.is_cut
        {
            println!("  and more: --limit says how many of each file are shown");
        }
    }
    for (path, why) in &found.not_read
    {
        println!("not read: {}: {why}", path.display());
    }
    println!("in {} of {} files", found.files.len(), found.searched);
    return Ok(());
}

pub(super) fn find(mut given: Given) -> Result<(), AppError>
{
    if given.has("--mods")
    {
        return find_in_many(&mut given, None);
    }
    let path = PathBuf::from(given.word("file")?);
    if path.is_dir()
    {
        return find_in_many(&mut given, Some(&path));
    }
    let file = ByteFile::open(&path)?;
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
    if let Some(table) = given_table(&given)?
    {
        let mut found = table.texts(&file.document, stretch(&given, &file)?, shortest, most);
        found.retain(|(_, text)| return search.as_ref().is_none_or(|search| return text.to_lowercase().contains(search)));
        if given.is_json()
        {
            let rows: Vec<_> = found.iter().map(|(at, text)| return serde_json::json!({ "at": at, "kind": "table", "text": text })).collect();
            return print_json_report(&rows);
        }
        for (at, text) in &found
        {
            println!("{at:08X}  {}", text.escape_debug());
        }
        println!("{} texts", found.len());
        return Ok(());
    }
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
    if let Some(template) = given.value("--with")
    {
        let mut found = by_names(&find_template(template)?, &first.document, &second.document, usize::MAX)?;
        if let Some(sought) = given.value("--search")
        {
            found.listed.retain(|one| return one.name.to_lowercase().contains(&sought.to_lowercase()));
        }
        found.count = found.listed.len();
        found.listed.truncate(limit(&given, USUAL_MATCHES)?);
        if given.is_json()
        {
            let side = |value: &Option<NamedValue>| return value.as_ref().map(|value| return serde_json::json!({ "at": value.at, "length": value.length, "value": value.shown }));
            let listed: Vec<_> = found.listed.iter().map(|one| return serde_json::json!({ "name": one.name, "name_there": one.name_there, "first": side(&one.first), "second": side(&one.second) })).collect();
            return print_json_report(&serde_json::json!({ "count": found.count, "differences": listed }));
        }
        print_named(&found);
        return Ok(());
    }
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
    print_differences(&first, &second, &found, limit(&given, USUAL_MATCHES)?);
    return Ok(());
}

/// What is different between two files in the fields that a template finds in them.
pub(super) fn by_names(template: &Path, first: &dyn ByteSource, second: &dyn ByteSource, most: usize) -> Result<ValueDifferences, AppError>
{
    let template = read_template(template)?;
    let run = |source: &dyn ByteSource| {
        let outcome = template.run(source, &RunOptions::default());
        return match &outcome.fault
        {
            Some(fault) if outcome.fields.is_empty() => Err(told(format!("the template stopped at {fault}"))),
            _ => Ok(outcome),
        };
    };
    return Ok(compared((&run(first)?, first), (&run(second)?, second), most));
}

/// Each value that is not the same, by its name.
pub(super) fn print_named(found: &ValueDifferences)
{
    for NamedDifference { name, name_there, first, second } in &found.listed
    {
        // An entry of a list is elsewhere in the other file when something was put in before it.
        let name = name_there.as_ref().map_or_else(|| return name.clone(), |there| return format!("{name}, now {there}"));
        // A structure has no value to be shown, only a place.
        let told = |value: &NamedValue| return if value.shown.is_empty() { format!("{} bytes", value.length) } else { value.shown.clone() };
        match (first, second)
        {
            (Some(first), Some(second)) => println!("{:08X}  {name}  {} -> {}", second.at, told(first), told(second)),
            (Some(first), None) => println!("{:08X}  {name}  {} -> gone", first.at, told(first)),
            (None, Some(second)) => println!("{:08X}  {name}  new -> {}", second.at, told(second)),
            (None, None) => {}
        }
    }
    if found.count == 0
    {
        println!("the values are the same");
        return;
    }
    let more = if found.count > found.listed.len() { format!(", {} shown", found.listed.len()) } else { String::new() };
    println!("{} values differ{more}", found.count);
}

/// Each place with what stands there in both files, and its name in a save that is known.
pub(super) fn print_differences(first: &ByteFile, second: &ByteFile, found: &[Difference], most: usize)
{
    let names = first.save_fields();
    for Difference { first: here, second: there } in found.iter().take(most)
    {
        let shown = |file: &ByteFile, range: &std::ops::Range<u64>| {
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
        println!("{place}  {} -> {}{field}", shown(first, here), shown(second, there));
    }
    if found.is_empty()
    {
        println!("the files are the same");
        return;
    }
    let more = if found.len() > most { format!(", {most} shown") } else { String::new() };
    println!("{} differences{more}", found.len());
}
