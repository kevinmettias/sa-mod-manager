//! A list of equal records on the command line, whether it stands in a file or in the memory of the game: telling it,
//! reading its columns in another way, changing it, and writing it out for a spreadsheet.

use crate::byte_editing::records::{Change, Column, Records, spreadsheet};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::ValueKind;
use crate::prelude::{AppError, Path, write_text_atomic};
use super::given::{Given, count};
use super::hex::told;
use super::{print_json_report, usage_error};

const USUAL_ROWS: usize = 40;
/// A longer cell is cut, so that a line stays a line.
const WIDEST: usize = 24;

/// `--as +8=u16,+C=f32`: read columns as other kinds than they were taken for.
pub(super) fn read_as(given: &Given, source: &dyn ByteSource, list: &mut Records) -> Result<(), AppError>
{
    for asked in given.value("--as").into_iter().flat_map(|asked| return asked.split(','))
    {
        let (column, kind) = asked.split_once('=').ok_or_else(|| return usage_error("--as says how a column is read, such as +8=u16"))?;
        let column = *column_named(list, column)?;
        list.read_as(source, &column, ValueKind::parse(kind).map_err(told)?).map_err(told)?;
    }
    return Ok(());
}

/// Print the list as a table. `others` are the lengths that a record could have as well.
pub(super) fn tell(given: &Given, source: &dyn ByteSource, list: &Records, others: &[usize]) -> Result<(), AppError>
{
    let most = given.parsed("--limit", count)?.unwrap_or(USUAL_ROWS);
    let shown: Vec<&Column> = list.columns.iter().filter(|column| return given.has("--all") || !column.is_same).collect();
    let rows = list.count.min(u64::try_from(most).unwrap_or(u64::MAX));
    if given.is_json()
    {
        let columns: Vec<_> = shown.iter().map(|column| return serde_json::json!({ "offset": column.offset, "name": list.name(column), "length": column.length, "type": column.kind.id(), "is_same": column.is_same })).collect();
        let rows: Vec<_> = (0..rows).map(|row| {
            let cells: Vec<String> = shown.iter().map(|column| return list.cell(source, row, column)).collect();
            return serde_json::json!({ "at": list.from.saturating_add(row.saturating_mul(u64::try_from(list.length).unwrap_or(0))), "cells": cells });
        }).collect();
        return print_json_report(&serde_json::json!({ "from": list.from, "length": list.length, "count": list.count, "has_count": list.has_count, "columns": columns, "rows": rows }));
    }
    let known = if list.has_count { ", and their number stands before them" } else { "" };
    println!("{} records of {} bytes from {:#x} on{known}", list.count, list.length, list.from);
    let cut = |text: String| return if text.chars().count() > WIDEST { format!("{}\u{2026}", text.chars().take(WIDEST).collect::<String>()) } else { text };
    let mut table: Vec<Vec<String>> = vec![std::iter::once("at".to_string()).chain(shown.iter().map(|column| return title(list, column))).collect()];
    table.push(std::iter::once(String::new()).chain(shown.iter().map(|column| return column.kind.id())).collect());
    for row in 0..rows
    {
        let start = list.from.saturating_add(row.saturating_mul(u64::try_from(list.length).unwrap_or(0)));
        table.push(std::iter::once(format!("{start:08X}")).chain(shown.iter().map(|column| return cut(list.cell(source, row, column)))).collect());
    }
    print_table(&table);
    let others: Vec<String> = others.iter().filter(|length| return **length != list.length).map(|length| return length.to_string()).collect();
    if !others.is_empty()
    {
        println!("a record could also have {} bytes; --every takes one, with --at where the first begins", others.join(", "));
    }
    let same = list.columns.len().saturating_sub(shown.len());
    if same > 0
    {
        println!("{same} columns are the same in all of them; --all shows those too");
    }
    if list.count > rows
    {
        println!("{rows} of {} shown; --limit shows more", list.count);
    }
    return Ok(());
}

/// Print rows of cells, with each column as wide as its widest cell.
pub(super) fn print_table(table: &[Vec<String>])
{
    let columns = table.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns).map(|column| return table.iter().filter_map(|row| return row.get(column)).map(|cell| return cell.chars().count()).max().unwrap_or(0)).collect();
    for row in table
    {
        println!("{}", row.iter().zip(&widths).map(|(cell, width)| return format!("{cell:<width$}")).collect::<Vec<_>>().join("  ").trim_end());
    }
}

fn title(list: &Records, column: &Column) -> String
{
    return list.name(column).map_or_else(|| return format!("+{:X}", column.offset), str::to_string);
}

pub(super) fn column_named<'l>(list: &'l Records, name: &str) -> Result<&'l Column, AppError>
{
    return list.column(name).ok_or_else(|| {
        let columns: Vec<String> = list.columns.iter().map(|column| return title(list, column)).collect();
        return told(format!("no column is called `{}`; there are {}", name.trim(), columns.join(", ")));
    });
}

/// `+8=1000`: what has to be written to put a value into a column of the rows that `--row` names, or of all that are in
/// use.
pub(super) fn asked_changes(given: &Given, source: &dyn ByteSource, list: &Records, asked: &str) -> Result<Vec<Change>, AppError>
{
    let (column, value) = asked.split_once('=').ok_or_else(|| return usage_error("--set names a column and its new value, such as +8=1000"))?;
    let column = column_named(list, column)?;
    let rows: Vec<u64> = match given.parsed("--row", rows_named)?
    {
        Some(rows) if *rows.end() > list.count => return Err(told(format!("there are only {} records", list.count))),
        // The first is the first to people, and has the number 0 here.
        Some(rows) => rows.filter_map(|row| return row.checked_sub(1)).collect(),
        None => list.used_rows(source).collect(),
    };
    let changes = list.written(source, column, rows.iter().copied(), value).map_err(told)?;
    let empty = if given.value("--row").is_none() { list.count.saturating_sub(u64::try_from(rows.len()).unwrap_or(0)) } else { 0 };
    println!("{} of {} records change", changes.len(), list.count);
    if empty > 0
    {
        println!("{empty} {} empty and left alone; --row names one that is to be changed as well", if empty == 1 { "is" } else { "are" });
    }
    return Ok(changes);
}

/// `3`, or `2..5` for all from the second to the fifth.
pub(super) fn rows_named(text: &str) -> Result<std::ops::RangeInclusive<u64>, String>
{
    let (from, to) = text.split_once("..").unwrap_or((text, text));
    let number = |text: &str| return text.trim().parse::<u64>().ok().filter(|number| return *number > 0);
    return number(from).zip(number(to)).filter(|(from, to)| return from <= to).map(|(from, to)| return from..=to).ok_or_else(|| return format!("`{text}` names no records; the first is 1, and 2..5 are four of them"));
}

pub(super) fn hand_out(given: &Given, source: &dyn ByteSource, list: &Records, format: &str) -> Result<(), AppError>
{
    if format != "csv"
    {
        return Err(usage_error("a list goes out as csv, which every spreadsheet program opens"));
    }
    let columns: Vec<Column> = list.columns.iter().filter(|column| return given.has("--all") || !column.is_same).copied().collect();
    let text = spreadsheet(list, source, &columns);
    let Some(path) = given.value("--out") else
    {
        print!("{text}");
        return Ok(());
    };
    write_text_atomic(Path::new(path), &text)?;
    println!("{} records written to {path}", list.count);
    return Ok(());
}
