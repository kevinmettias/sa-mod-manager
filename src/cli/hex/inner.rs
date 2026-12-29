//! `hex files`: the files that stand inside of a file, and taking them out.

use crate::byte_editing::inner_files::{InnerFile, InnerSearch, inner_files};
use crate::prelude::{AppError, Path, human_bytes};
use crate::workspace::byte_files::take_out_files;
use super::{Given, file, limit, print_json_report, stretch};

const USUAL_FILES: usize = 10_000;

/// Whether somebody means this file with `text`: its ending, or what it is.
fn is_meant(file: &InnerFile, text: &str) -> bool
{
    let text = text.to_lowercase();
    let is_inside = file.packed.is_some_and(|packed| return packed.ending == text);
    return file.ending == text || is_inside || file.name.to_lowercase().contains(&text) || file.note.to_lowercase().contains(&text);
}

pub(super) fn files(mut given: Given) -> Result<(), AppError>
{
    let open = file(&mut given)?;
    given.nothing_more()?;
    let search = InnerSearch { range: stretch(&given, &open)?, goes_inside: given.has("--inside"), limit: limit(&given, USUAL_FILES)? };
    let mut found = inner_files(&open.document, &search, &|_| return true);
    if let Some(text) = given.value("--search")
    {
        found.retain(|file| return is_meant(file, text));
    }
    let is_unpacked = !given.has("--packed");
    let mut written = Vec::new();
    if let Some(folder) = given.value("--files")
    {
        let from = open.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
        written = take_out_files(&open.document, &found, &from, is_unpacked, Path::new(folder), &|_| return true)?;
    }
    if given.is_json()
    {
        let rows: Vec<_> = found.iter().enumerate().map(|(index, file)| {
            return serde_json::json!({
                "at": file.at, "length": file.length, "kind": file.ending, "name": file.name, "note": file.note,
                "unpacked_length": file.packed.map(|packed| return packed.length), "unpacked_kind": file.packed.map(|packed| return packed.ending),
                "written": written.get(index),
            });
        }).collect();
        return print_json_report(&rows);
    }
    for file in &found
    {
        let inside = file.packed.map(|packed| return format!("{} when unpacked, {}", human_bytes(packed.length), packed.ending)).unwrap_or_default();
        let note = [file.note.as_str(), &inside].into_iter().filter(|part| return !part.is_empty()).collect::<Vec<_>>().join(", ");
        println!("{:08X}  {:<5} {:>10}  {:<14} {note}", file.at, file.ending, human_bytes(file.length), file.name);
    }
    let words = if found.len() == 1 { "file" } else { "files" };
    match given.value("--files")
    {
        Some(folder) => println!("{} {words} written to {folder}", written.len()),
        None if found.is_empty() => println!("no file of a known kind stands in it"),
        None => println!("{} {words}; --files <folder> takes them out", found.len()),
    }
    return Ok(());
}
