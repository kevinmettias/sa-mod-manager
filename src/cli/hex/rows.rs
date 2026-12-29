//! `hex rows`: a list of equal records as a table, such as the vehicles or the weapons of a save.

use crate::byte_editing::records::{Column, Records, likely_lengths};
use crate::byte_editing::values::parse_place;
use crate::prelude::AppError;
use super::{Given, count, file, limit, print_json_report, told, usage_error};

const USUAL_ROWS: usize = 40;
/// A longer cell is cut, so that a line stays a line.
const WIDEST: usize = 24;

pub(super) fn rows(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let at = given.parsed("--at", parse_place)?.ok_or_else(|| return usage_error("--at says where the list is; any place in it will do"))?;
    let most = limit(&given, USUAL_ROWS)?;
    // With the length of a record the place is where the first begins.
    let found = match given.parsed("--every", count)?
    {
        Some(0) => return Err(usage_error("--every says how many bytes a record has")),
        Some(length) => Some(Records::given(&file.document, at, length, given.parsed("--length", parse_place)?)),
        None => Records::around(&file.document, at, None),
    };
    let found = found.ok_or_else(|| return told(format!("no list of equal records is around {at:#x}; with --every the length of a record, --at is where the first begins")))?;
    let shown: Vec<&Column> = found.columns.iter().filter(|column| return given.has("--all") || !column.is_same).collect();
    let rows = found.count.min(u64::try_from(most).unwrap_or(u64::MAX));
    if given.is_json()
    {
        let columns: Vec<_> = shown.iter().map(|column| return serde_json::json!({ "offset": column.offset, "length": column.length, "type": column.kind.id(), "is_same": column.is_same })).collect();
        let rows: Vec<_> = (0..rows).map(|row| {
            let cells: Vec<String> = shown.iter().map(|column| return found.cell(&file.document, row, column)).collect();
            return serde_json::json!({ "at": found.from.saturating_add(row.saturating_mul(u64::try_from(found.length).unwrap_or(0))), "cells": cells });
        }).collect();
        return print_json_report(&serde_json::json!({ "from": found.from, "length": found.length, "count": found.count, "has_count": found.has_count, "columns": columns, "rows": rows }));
    }
    let known = if found.has_count { ", and their number stands before them" } else { "" };
    println!("{} records of {} bytes from {:#x} on{known}", found.count, found.length, found.from);
    let cut = |text: String| return if text.chars().count() > WIDEST { format!("{}\u{2026}", text.chars().take(WIDEST).collect::<String>()) } else { text };
    let mut table: Vec<Vec<String>> = vec![std::iter::once("at".to_string()).chain(shown.iter().map(|column| return format!("+{:X}", column.offset))).collect()];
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
    let others: Vec<String> = likely_lengths(&file.document, at).into_iter().filter(|length| return *length != found.length).map(|length| return length.to_string()).collect();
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
