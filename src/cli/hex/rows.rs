//! `hex rows`: a list of equal records as a table, such as the vehicles or the weapons of a save, to be read and
//! changed here or in a spreadsheet.

use crate::byte_editing::records::{KnownList, Records, changes_of_spreadsheet, likely_lengths};
use crate::byte_editing::values::parse_place;
use crate::prelude::{AppError, Path, fs};
use crate::workspace::byte_files::{ByteFile, NotedList, named_lists, noted_lists, put_list};
use super::super::record_lists::{asked_changes, column_named, hand_out, read_as, tell};
use super::{Given, count, file, finish, print_json_report, told, usage_error};

pub(super) fn rows(mut given: Given) -> Result<(), AppError>
{
    let mut file = file(&mut given)?;
    given.nothing_more()?;
    if let Some(from) = given.value("--import")
    {
        return take_in(&given, file, Path::new(from));
    }
    let at = given.parsed("--at", parse_place)?;
    let every = given.parsed("--every", count)?;
    let known = if every.is_none() { known_in(&file)? } else { Vec::new() };
    let named = match (given.value("--search"), at)
    {
        (Some(name), _) => Some(called(&known, name)?),
        (None, Some(at)) => known.iter().find(|list| return list.contains(at)),
        (None, None) if !known.is_empty() => return tell_known(&given, &known),
        (None, None) => return Err(usage_error("--at says where the list is; any place in it will do")),
    };
    let at = named.map(|list| return list.from).or(at).unwrap_or(0);
    // With the length of a record the place is where the first begins.
    let found = match (named, every)
    {
        (Some(list), _) => Some(list.records(&file.document)),
        (None, Some(0)) => return Err(usage_error("--every says how many bytes a record has")),
        (None, Some(length)) => Some(Records::given(&file.document, at, length, given.parsed("--length", parse_place)?)),
        (None, None) => Records::around(&file.document, at, None),
    };
    let mut found = found.ok_or_else(|| return told(format!("no list of equal records is around {at:#x}; with --every the length of a record, --at is where the first begins")))?;
    read_as(&given, &file.document, &mut found)?;
    name_columns(&given, &mut found)?;
    if let Some(name) = given.value("--note")
    {
        put_list(file.path(), NotedList::of(name, &found)?)?;
        println!("`{name}` is noted; `hex rows <file> --search {name}` shows it, and `hex notes <file> --export hexpat` writes it out as a template");
        return Ok(());
    }
    if let Some(asked) = given.value("--set")
    {
        let changes = asked_changes(&given, &file.document, &found, asked)?;
        file.document.replace_all("Column of a list", &changes).map_err(told)?;
        return finish(&given, file, &format!("hex rows {:#x} {asked}", found.from));
    }
    if let Some(format) = given.value("--export")
    {
        hand_out(&given, &file.document, &found, format)?;
        if let Some(path) = given.value("--out")
        {
            println!("after a change there, `hex rows <file> --import {path}` takes it in");
        }
        return Ok(());
    }
    let others = if named.is_some() || every.is_some() { Vec::new() } else { likely_lengths(&file.document, at) };
    return tell(&given, &file.document, &found, &others);
}

/// The lists that a package has names for, and the ones that the person described.
fn known_in(file: &ByteFile) -> Result<Vec<KnownList>, AppError>
{
    let mut known = file.save_fields().map(|layout| return named_lists(&layout)).unwrap_or_default();
    // What the person says of a list goes before what the package says.
    known.splice(..0, noted_lists(file.path())?.iter().map(NotedList::known));
    return Ok(known);
}

/// `--name +0=number,+4=health`: say what stands in the columns.
fn name_columns(given: &Given, list: &mut Records) -> Result<(), AppError>
{
    for asked in given.value("--name").into_iter().flat_map(|asked| return asked.split(','))
    {
        let (column, name) = asked.split_once('=').ok_or_else(|| return usage_error("--name says what a column is called, such as +4=health"))?;
        let column = *column_named(list, column)?;
        list.set_name(&column, name);
    }
    return Ok(());
}

/// The list of that name, or the only one that has the word in its name.
fn called<'k>(known: &'k [KnownList], name: &str) -> Result<&'k KnownList, AppError>
{
    if let Some(list) = known.iter().find(|list| return list.name.eq_ignore_ascii_case(name))
    {
        return Ok(list);
    }
    let found: Vec<&KnownList> = known.iter().filter(|list| return list.name.to_lowercase().contains(&name.to_lowercase())).collect();
    return match found.as_slice()
    {
        [one] => Ok(one),
        [] => Err(told(format!("no list of this file is called `{name}`; `hex rows <file>` alone lists the ones that have a name"))),
        several => Err(told(format!("several lists are called like `{name}`: {}", several.iter().map(|list| return list.name.as_str()).collect::<Vec<_>>().join(", ")))),
    };
}

fn tell_known(given: &Given, known: &[KnownList]) -> Result<(), AppError>
{
    if given.is_json()
    {
        let lists: Vec<_> = known.iter().map(|list| return serde_json::json!({ "name": list.name, "from": list.from, "length": list.length, "count": list.count })).collect();
        return print_json_report(&lists);
    }
    for list in known
    {
        println!("{:08X}  {:<28} {} records of {} bytes", list.from, list.name, list.count, list.length);
    }
    println!("--search shows the one that it names, and --at the one around a place");
    return Ok(());
}

/// Take in what was changed in a spreadsheet.
fn take_in(given: &Given, mut file: ByteFile, from: &Path) -> Result<(), AppError>
{
    let text = fs::read(from).map_err(|err| return told(format!("cannot read {}: {err}", from.display())))?;
    let changes = changes_of_spreadsheet(&text, &file.document).map_err(|why| return told(format!("{}: {why}", from.display())))?;
    file.document.replace_all("From a spreadsheet", &changes).map_err(told)?;
    println!("{} values are different", changes.len());
    return finish(given, file, &format!("hex rows from {}", from.display()));
}
