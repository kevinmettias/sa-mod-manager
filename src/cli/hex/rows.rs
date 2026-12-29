//! `hex rows`: a list of equal records as a table, such as the vehicles or the weapons of a save, to be read and
//! changed here or in a spreadsheet.

use crate::byte_editing::records::{Column, KnownList, Records, changes_of_spreadsheet, likely_lengths, spreadsheet};
use crate::byte_editing::values::{ValueKind, parse_place};
use crate::prelude::{AppError, Path, fs, write_text_atomic};
use crate::workspace::byte_files::{ByteFile, named_lists};
use super::{Given, count, file, finish, limit, print_json_report, told, usage_error};

const USUAL_ROWS: usize = 40;
/// A longer cell is cut, so that a line stays a line.
const WIDEST: usize = 24;

pub(super) fn rows(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    if let Some(from) = given.value("--import")
    {
        return take_in(&given, file, Path::new(from));
    }
    let at = given.parsed("--at", parse_place)?;
    let most = limit(&given, USUAL_ROWS)?;
    let every = given.parsed("--every", count)?;
    let known = if every.is_none() { file.save_fields().map(|layout| return named_lists(&layout)).unwrap_or_default() } else { Vec::new() };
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
    for asked in given.value("--as").into_iter().flat_map(|asked| return asked.split(','))
    {
        let (column, kind) = asked.split_once('=').ok_or_else(|| return usage_error("--as says how a column is read, such as +8=u16"))?;
        let column = *column_named(&found, column)?;
        found.read_as(&file.document, &column, ValueKind::parse(kind).map_err(told)?).map_err(told)?;
    }
    if let Some(asked) = given.value("--set")
    {
        return set(&given, file, &found, asked);
    }
    if let Some(format) = given.value("--export")
    {
        return hand_out(&given, &file, &found, format);
    }
    let shown: Vec<&Column> = found.columns.iter().filter(|column| return given.has("--all") || !column.is_same).collect();
    let rows = found.count.min(u64::try_from(most).unwrap_or(u64::MAX));
    if given.is_json()
    {
        let columns: Vec<_> = shown.iter().map(|column| return serde_json::json!({ "offset": column.offset, "name": found.name(column), "length": column.length, "type": column.kind.id(), "is_same": column.is_same })).collect();
        let rows: Vec<_> = (0..rows).map(|row| {
            let cells: Vec<String> = shown.iter().map(|column| return found.cell(&file.document, row, column)).collect();
            return serde_json::json!({ "at": found.from.saturating_add(row.saturating_mul(u64::try_from(found.length).unwrap_or(0))), "cells": cells });
        }).collect();
        return print_json_report(&serde_json::json!({ "from": found.from, "length": found.length, "count": found.count, "has_count": found.has_count, "columns": columns, "rows": rows }));
    }
    let known = if found.has_count { ", and their number stands before them" } else { "" };
    println!("{} records of {} bytes from {:#x} on{known}", found.count, found.length, found.from);
    let cut = |text: String| return if text.chars().count() > WIDEST { format!("{}\u{2026}", text.chars().take(WIDEST).collect::<String>()) } else { text };
    let mut table: Vec<Vec<String>> = vec![std::iter::once("at".to_string()).chain(shown.iter().map(|column| return title(&found, column))).collect()];
    table.push(std::iter::once(String::new()).chain(shown.iter().map(|column| return column.kind.id())).collect());
    for row in 0..rows
    {
        let start = found.from.saturating_add(row.saturating_mul(u64::try_from(found.length).unwrap_or(0)));
        table.push(std::iter::once(format!("{start:08X}")).chain(shown.iter().map(|column| return cut(found.cell(&file.document, row, column)))).collect());
    }
    let widths: Vec<usize> = (0..=shown.len()).map(|column| return table.iter().filter_map(|row| return row.get(column)).map(|cell| return cell.chars().count()).max().unwrap_or(0)).collect();
    for row in &table
    {
        println!("{}", row.iter().zip(&widths).map(|(cell, width)| return format!("{cell:<width$}")).collect::<Vec<_>>().join("  ").trim_end());
    }
    let lengths = if named.is_some() { Vec::new() } else { likely_lengths(&file.document, at) };
    let others: Vec<String> = lengths.into_iter().filter(|length| return *length != found.length).map(|length| return length.to_string()).collect();
    if !others.is_empty() && given.value("--every").is_none()
    {
        println!("a record could also have {} bytes; --every takes one, with --at where the first begins", others.join(", "));
    }
    let same = found.columns.len().saturating_sub(shown.len());
    if same > 0
    {
        println!("{same} columns are the same in all of them; --all shows those too");
    }
    if found.count > rows
    {
        println!("{rows} of {} shown; --limit shows more", found.count);
    }
    return Ok(());
}

fn title(list: &Records, column: &Column) -> String
{
    return list.name(column).map_or_else(|| return format!("+{:X}", column.offset), str::to_string);
}

fn column_named<'l>(list: &'l Records, name: &str) -> Result<&'l Column, AppError>
{
    return list.column(name).ok_or_else(|| {
        let columns: Vec<String> = list.columns.iter().map(|column| return title(list, column)).collect();
        return told(format!("no column is called `{}`; there are {}", name.trim(), columns.join(", ")));
    });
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

/// `+8=1000`: write a value into a column of the rows that `--row` names, or of all that are in use.
fn set(given: &Given, mut file: ByteFile, list: &Records, asked: &str) -> Result<(), AppError>
{
    let (column, value) = asked.split_once('=').ok_or_else(|| return usage_error("--set names a column and its new value, such as +8=1000"))?;
    let column = column_named(list, column)?;
    let rows: Vec<u64> = match given.parsed("--row", rows_named)?
    {
        Some(rows) if *rows.end() > list.count => return Err(told(format!("there are only {} records", list.count))),
        // The first is the first to people, and has the number 0 here.
        Some(rows) => rows.filter_map(|row| return row.checked_sub(1)).collect(),
        None => list.used_rows(&file.document).collect(),
    };
    let changes = list.written(&file.document, column, rows.iter().copied(), value).map_err(told)?;
    file.document.replace_all("Column of a list", &changes).map_err(told)?;
    let empty = if given.value("--row").is_none() { list.count.saturating_sub(u64::try_from(rows.len()).unwrap_or(0)) } else { 0 };
    println!("{} of {} records change", changes.len(), list.count);
    if empty > 0
    {
        println!("{empty} are empty and left alone; --row names one that is to be changed as well");
    }
    return finish(given, file, &format!("hex rows {:#x} {asked}", list.from));
}

/// `3`, or `2..5` for all from the second to the fifth.
fn rows_named(text: &str) -> Result<std::ops::RangeInclusive<u64>, String>
{
    let (from, to) = text.split_once("..").unwrap_or((text, text));
    let number = |text: &str| return text.trim().parse::<u64>().ok().filter(|number| return *number > 0);
    return number(from).zip(number(to)).filter(|(from, to)| return from <= to).map(|(from, to)| return from..=to).ok_or_else(|| return format!("`{text}` names no records; the first is 1, and 2..5 are four of them"));
}

fn hand_out(given: &Given, file: &ByteFile, list: &Records, format: &str) -> Result<(), AppError>
{
    if format != "csv"
    {
        return Err(usage_error("a list goes out as csv, which every spreadsheet program opens"));
    }
    let columns: Vec<Column> = list.columns.iter().filter(|column| return given.has("--all") || !column.is_same).copied().collect();
    let text = spreadsheet(list, &file.document, &columns);
    let Some(path) = given.value("--out") else
    {
        print!("{text}");
        return Ok(());
    };
    write_text_atomic(Path::new(path), &text)?;
    println!("{} records written to {path}; after a change there, `hex rows <file> --import {path}` takes it in", list.count);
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
