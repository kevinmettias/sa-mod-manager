//! `hex template` and `templates`: reading a file with a description of its format, and writing one of a
//! save.

use crate::byte_templates::{Field, Level, Outcome, RunOptions};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::parse_place;
use crate::prelude::{AppError, Path, PathBuf};
use crate::workspace::byte_files::ByteFile;
use crate::workspace::byte_tools::exported_template;
use crate::workspace::file_templates::{find_template, fitting_templates, known_templates, own_template_folder, read_template};
use super::{Given, count, file, finish, limit, print_json_report, told, usage_error};

const USUAL_FIELDS: usize = 200;
/// So many names are said when several fields could be meant.
const MOST_NAMED: usize = 8;

fn template_for(given: &Given, file: &ByteFile) -> Result<PathBuf, AppError>
{
    if let Some(asked) = given.value("--with")
    {
        return find_template(asked);
    }
    let mut fitting = fitting_templates(&file.document);
    if fitting.len() > 1
    {
        let names: Vec<&str> = fitting.iter().map(|known| return known.name.as_str()).collect();
        return Err(told(format!("several templates fit this file; say which with --with: {}", names.join(", "))));
    }
    return fitting.pop().map(|known| return known.path).ok_or_else(|| {
        return told("no template on this computer says that it is for a file like this; name one with --with <x.hexpat or x.bt>".to_string());
    });
}

pub(super) fn run(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    if let Some(format) = given.value("--export")
    {
        return export(&given, &file, format);
    }
    let path = template_for(&given, &file)?;
    let start = given.parsed("--at", parse_place)?.unwrap_or(0);
    if let Some(asked) = given.value("--set")
    {
        return set(&given, file, &path, start, asked);
    }
    return run_over(&given, &path, &file.document, start);
}

/// `cars[3].health=1000`: write a new value into a field that the template finds.
fn set(given: &Given, mut file: ByteFile, template: &Path, start: u64, asked: &str) -> Result<(), AppError>
{
    let (name, value) = asked.split_once('=').ok_or_else(|| return usage_error("--set names a field and its new value, such as cars[3].health=1000"))?;
    let outcome = read_template(template)?.run(&file.document, &RunOptions { start, ..RunOptions::default() });
    let found = outcome.named(name);
    let (whole, field) = match found.as_slice()
    {
        [one] => one,
        [] =>
        {
            let why = outcome.fault.as_ref().map(|fault| return format!("; the template stopped at {fault}")).unwrap_or_default();
            return Err(told(format!("{} finds no field called `{name}`{why}", template.display())));
        }
        several =>
        {
            let names: Vec<&str> = several.iter().take(MOST_NAMED).map(|(whole, _)| return whole.as_str()).collect();
            return Err(told(format!("{} fields are called `{name}`; say more of the name: {}", several.len(), names.join(", "))));
        }
    };
    let before = field.shown_value(&file.document);
    let bytes = field.changed(value, &file.document).map_err(told)?;
    file.document.overwrite(field.at, &bytes).map_err(told)?;
    println!("{whole} was {before}");
    return finish(given, file, &format!("hex template {whole}={value}"));
}

/// Run a template over a file, or over the memory of a game, and list what it finds.
pub(in crate::cli) fn run_over(given: &Given, path: &Path, source: &dyn ByteSource, start: u64) -> Result<(), AppError>
{
    let template = read_template(path)?;
    let outcome = template.run(source, &RunOptions { start, ..RunOptions::default() });
    let deepest = given.parsed("--depth", count)?.unwrap_or(usize::MAX);
    let sought = given.value("--search").unwrap_or_default().to_lowercase();
    let is_sought = |field: &Field| return sought.is_empty() || field.name.to_lowercase().contains(&sought) || field.shown_value(source).to_lowercase().contains(&sought);
    // What is found by a search stands alone, so it needs its whole name, which `--set` takes as well.
    let mut names = Vec::new();
    if given.is_json() || !sought.is_empty()
    {
        outcome.walk_named(&mut |whole, _| {
            names.push(whole.to_string());
            return true;
        });
    }
    let wanted: Vec<_> = outcome.walk().enumerate().filter(|(_, walked)| return walked.depth < deepest && !walked.field.is_hidden && is_sought(walked.field)).collect();
    let shown = limit(given, USUAL_FIELDS)?;
    if given.is_json()
    {
        let fields: Vec<_> = wanted.iter().take(shown).map(|(index, walked)| {
            let field = walked.field;
            return serde_json::json!({
                "depth": walked.depth, "name": field.name, "whole_name": names.get(*index), "type": field.type_name, "at": field.at, "length": field.length,
                "value": field.shown_value(source), "comment": field.comment,
            });
        }).collect();
        let messages: Vec<_> = outcome.messages.iter().map(|message| {
            return serde_json::json!({ "level": level(message.level), "text": message.text });
        }).collect();
        return print_json_report(&serde_json::json!({
            "template": path, "count": wanted.len(), "fields": fields, "messages": messages, "outputs": outcome.outputs,
            "fault": outcome.fault.as_ref().map(ToString::to_string),
        }));
    }
    println!("{}{}", path.display(), template.description().map(|words| return format!(": {words}")).unwrap_or_default());
    for (index, walked) in wanted.iter().take(shown)
    {
        let field = walked.field;
        let value = field.shown_value(source);
        let value = if value.is_empty() { value } else { format!(" = {value}") };
        match names.get(*index)
        {
            Some(whole) => println!("{:08X} {:>8}  {} {whole}{value}", field.at, field.length, field.type_name),
            None => println!("{:08X} {:>8}  {}{} {}{value}", field.at, field.length, "  ".repeat(walked.depth), field.type_name, field.name),
        }
    }
    let more = wanted.len().saturating_sub(shown);
    if more > 0
    {
        println!("{more} more; see them with --limit, or fewer with --search and --depth");
    }
    return tell(&outcome);
}

pub(super) fn level(level: Level) -> &'static str
{
    return match level
    {
        Level::Note => "note",
        Level::Warning => "warning",
        Level::Error => "error",
    };
}

/// What the template said, and why it stopped, when it did.
fn tell(outcome: &Outcome) -> Result<(), AppError>
{
    for message in &outcome.messages
    {
        println!("{}: {}", level(message.level), message.text);
    }
    for (name, value) in &outcome.outputs
    {
        println!("{name} = {value}");
    }
    return outcome.fault.as_ref().map_or(Ok(()), |fault| return Err(told(format!("the template stopped at {fault}"))));
}

fn export(given: &Given, file: &ByteFile, format: &str) -> Result<(), AppError>
{
    let fields = file.save_fields().ok_or_else(|| return told(format!("no package has names for the places of {}", file.path().display())))?;
    let text = exported_template(&fields, format, &file.document)?;
    let Some(path) = given.value("--out") else
    {
        print!("{text}");
        return Ok(());
    };
    crate::prelude::write_text_atomic(Path::new(path), &text)?;
    println!("{} fields written to {path}", fields.fields.len());
    return Ok(());
}

pub(super) fn list(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let known = known_templates();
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
