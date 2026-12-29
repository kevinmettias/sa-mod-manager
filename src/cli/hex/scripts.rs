//! `hex script` and `scripts`: changing a file with a script of the 010 Editor.

use crate::byte_templates::Outcome;
use crate::byte_editing::values::hex;
use crate::prelude::{AppError, Path};
use crate::workspace::byte_files::{ByteFile, keep_made_files, name_of_made, script_options};
use crate::workspace::file_templates::{find_script, find_template, known_scripts, own_template_folder, read_script};
use std::ops::Range;
use super::templates::level;
use super::{Given, file, finish, print_json_report, stretch, told};

/// So much of the clipboard is shown.
const MOST_SHOWN: usize = 4000;

/// What `--at` and `--length` mark. Without them nothing is marked, which most scripts take for the whole file.
fn marked(given: &Given, file: &ByteFile) -> Result<Range<u64>, AppError>
{
    if given.value("--at").is_none() && given.value("--length").is_none()
    {
        return Ok(0..0);
    }
    let marked = stretch(given, file)?;
    // A place alone is only where the cursor is.
    return Ok(if given.value("--length").is_none() { marked.start..marked.start } else { marked });
}

pub(super) fn run(mut given: Given) -> Result<(), AppError>
{
    let mut file = file(&mut given)?;
    let asked = given.word("the script: a .1sc file, or a name out of `hex scripts`")?;
    given.nothing_more()?;
    let path = find_script(&asked)?;
    let options = script_options(&path, file.path(), marked(&given, &file)?, given.all_of("--answer").to_vec());
    let first = given.value("--with").map(find_template).transpose()?;
    let outcome = read_script(&path, first.as_deref())?.run(&file.document, &options);
    tell(&outcome);
    if let Some(fault) = &outcome.fault
    {
        return Err(told(format!("the script stopped at {fault}; nothing was changed")));
    }
    if !outcome.made.is_empty()
    {
        keep(&given, &outcome)?;
    }
    let Some(written) = outcome.written else
    {
        println!("the script does not change the file");
        return Ok(());
    };
    file.document.replace_content("Script", &written).map_err(told)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    return finish(&given, file, &format!("hex script {name}"));
}

/// What the script printed and asked, and what it left on the clipboard.
fn tell(outcome: &Outcome)
{
    for message in &outcome.messages
    {
        println!("{}: {}", level(message.level), message.text);
    }
    for question in &outcome.questions
    {
        let taken = if question.is_given { "" } else { "  (suggested by the script; --answer gives another)" };
        println!("asked: {} -> {}{taken}", question.text, question.answer);
    }
    if let Some(clipboard) = &outcome.clipboard
    {
        let shown = clipboard.get(..MOST_SHOWN).unwrap_or(clipboard);
        let more = if clipboard.len() > MOST_SHOWN { " …" } else { "" };
        println!("clipboard: {}{more}", std::str::from_utf8(shown).map_or_else(|_| return hex(shown), str::to_string));
    }
}

fn keep(given: &Given, outcome: &Outcome) -> Result<(), AppError>
{
    if let Some(folder) = given.value("--files").filter(|_| return !given.has("--dry-run"))
    {
        for path in keep_made_files(Path::new(folder), &outcome.made)?
        {
            println!("written to {}", path.display());
        }
        return Ok(());
    }
    for (index, made) in outcome.made.iter().enumerate()
    {
        println!("the script makes a file: {} with {} bytes", name_of_made(made, index), made.bytes.len());
    }
    println!("--files <folder> writes what it makes");
    return Ok(());
}

pub(super) fn list(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let known = known_scripts();
    if given.is_json()
    {
        let known: Vec<_> = known.iter().map(|known| return serde_json::json!({ "name": known.name, "path": known.path })).collect();
        return print_json_report(&known);
    }
    for known in &known
    {
        println!("{:<32} {}", known.name, known.path.display());
    }
    if let Some(own) = own_template_folder()
    {
        println!("{} here; your own go in {}", known.len(), own.display());
    }
    return Ok(());
}
