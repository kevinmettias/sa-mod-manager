//! `hex table`, `split` and `join`: the letters of a game that has its own, and files in parts.

use crate::byte_editing::source::ByteSource;
use crate::byte_editing::text_table::{TextTable, guess_table};
use crate::byte_editing::values::parse_place;
use crate::prelude::{AppError, Path, PathBuf, write_text_atomic};
use crate::workspace::byte_files::{join_files, parts_after, read_text_table, split_file};
use super::{Given, file, limit, print_json_report, told, usage_error};

const USUAL_GUESSES: usize = 10;
/// So much around a guess is shown with its letters.
const AROUND: u64 = 24;

/// The table that `--table` names.
pub(super) fn given_table(given: &Given) -> Result<Option<TextTable>, AppError>
{
    return given.value("--table").map(|path| return read_text_table(Path::new(path))).transpose();
}

/// Find out which bytes stand for which letters, from a text that is known to be in the file.
pub(super) fn table(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    let text = given.rest("a text that is in the file, such as a name that the game shows")?;
    let found = guess_table(&file.document, 0..file.document.end(), &text, limit(&given, USUAL_GUESSES)?).map_err(told)?;
    if given.is_json()
    {
        let rows: Vec<_> = found.iter().map(|guess| return serde_json::json!({ "at": guess.at, "bytes_for_a_letter": guess.width, "table": guess.table.written() })).collect();
        return print_json_report(&rows);
    }
    for guess in &found
    {
        let from = guess.at.saturating_sub(AROUND);
        let length = usize::try_from(guess.at.saturating_sub(from)).unwrap_or(0).saturating_add(text.chars().count().saturating_mul(guess.width)).saturating_add(24);
        println!("{:08X}  {}", guess.at, guess.table.decode(&file.document.bytes_up_to(from, length)).escape_debug());
    }
    let Some(first) = found.first() else
    {
        println!("`{text}` is nowhere, not even with other letters in the usual order");
        return Ok(());
    };
    if let Some(out) = given.value("--out")
    {
        write_text_atomic(Path::new(out), &first.table.written())?;
        println!("the table of the first is written to {out}; `--table {out}` uses it, and more letters can be added to it by hand");
        return Ok(());
    }
    println!("{} places; --out <file.tbl> writes the table of the first", found.len());
    return Ok(());
}

pub(super) fn split(mut given: Given) -> Result<(), AppError>
{
    let path = PathBuf::from(given.word("file")?);
    given.nothing_more()?;
    let size = given.parsed("--every", parse_place)?.ok_or_else(|| return usage_error("--every says how many bytes each part has"))?;
    let folder = given.value("--files").ok_or_else(|| return usage_error("--files names the folder for the parts"))?;
    let parts = split_file(&path, size, Path::new(folder))?;
    println!("{} parts, from {} on", parts.len(), parts.first().map(|part| return part.display().to_string()).unwrap_or_default());
    return Ok(());
}

/// One name stands for all parts that follow it: `x.001` for `x.002` too.
pub(super) fn join(mut given: Given) -> Result<(), AppError>
{
    let into = given.value("--out").map(PathBuf::from).ok_or_else(|| return usage_error("--out names the new file"))?;
    let mut parts = vec![PathBuf::from(given.word("the first part")?)];
    while let Some(part) = given.next_word()
    {
        parts.push(PathBuf::from(part));
    }
    if let [first] = parts.as_slice()
    {
        parts = parts_after(first);
    }
    let length = join_files(&parts, &into)?;
    println!("{} files with {length} bytes together written to {}", parts.len(), into.display());
    return Ok(());
}
