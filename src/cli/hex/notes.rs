//! `hex note` and `hex notes`: what a person found out about the places of a file.

use crate::byte_editing::values::parse_place;
use crate::prelude::{AppError, Path};
use crate::workspace::byte_files::{ByteNote, noted_lists, notes_of, put_note, remove_note};
use crate::workspace::byte_tools::exported_notes;
use super::{Given, file, print_json_report, usage_error};

pub(super) fn note(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    let name = given.word("name")?;
    given.nothing_more()?;
    if given.has("--delete")
    {
        let (notes, lists) = remove_note(file.path(), &name)?;
        println!("the note `{name}` is gone; {} are left", notes.len().saturating_add(lists.len()));
        return Ok(());
    }
    let at = given.parsed("--at", parse_place)?.ok_or_else(|| return usage_error("--at says where that is"))?;
    let mut note = ByteNote::new(&name, at, given.value("--type").unwrap_or("hex"), given.parsed("--length", parse_place)?)?;
    note.words = given.value("--note").unwrap_or_default().to_string();
    let value = note.value(&file.document).ok_or_else(|| return usage_error(&format!("there are no {} bytes at {at:#x}", note.length)))?;
    put_note(file.path(), note)?;
    println!("{name} = {value}");
    return Ok(());
}

pub(super) fn notes(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let (notes, lists) = (notes_of(file.path())?, noted_lists(file.path())?);
    if let Some(format) = given.value("--export")
    {
        let text = exported_notes(&notes, &lists, format, &file.document)?;
        let Some(path) = given.value("--out") else
        {
            print!("{text}");
            return Ok(());
        };
        crate::prelude::write_text_atomic(Path::new(path), &text)?;
        println!("{} notes written to {path}", notes.len().saturating_add(lists.len()));
        return Ok(());
    }
    if given.is_json()
    {
        let notes: Vec<_> = notes.iter().map(|note| {
            return serde_json::json!({
                "name": note.name, "at": note.at, "length": note.length, "type": note.kind, "value": note.value(&file.document), "note": note.words,
            });
        }).chain(lists.iter().map(|list| {
            let columns: Vec<_> = list.columns.iter().map(|column| return serde_json::json!({ "offset": column.offset, "length": column.length, "type": column.kind, "name": column.name })).collect();
            return serde_json::json!({ "name": list.name, "at": list.at, "length": list.length, "count": list.count, "columns": columns });
        })).collect();
        return print_json_report(&notes);
    }
    for note in &notes
    {
        let words = if note.words.is_empty() { String::new() } else { format!("  {}", note.words) };
        println!("{:08X} {:>6}  {:<8} {} = {}{words}", note.at, note.length, note.kind, note.name, note.value(&file.document).unwrap_or_else(|| return "not there".to_string()));
    }
    for list in &lists
    {
        let names: Vec<&str> = list.columns.iter().map(|column| return column.name.as_str()).filter(|name| return !name.is_empty()).collect();
        println!("{:08X} {:>6}  a list   {}: {} records  {}", list.at, list.length, list.name, list.count, names.join(", "));
    }
    println!("{} notes", notes.len().saturating_add(lists.len()));
    return Ok(());
}
