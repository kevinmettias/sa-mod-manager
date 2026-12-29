//! `memory changes`: which mods changed the program of the running game, and where.

use crate::byte_editing::values::hex;
use crate::prelude::AppError;
use crate::workspace::game_memory::Purpose;
use crate::workspace::game_memory::changed_code::{Author, ChangedCode, ChangedPlace};
use super::{Given, count, open, print_json_report};

/// So many places are listed without a wish.
const LISTED: usize = 40;
/// So many bytes of a long change are shown.
const SHOWN_BYTES: usize = 8;

pub(super) fn changes(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let code = memory.changed_code(given.value("--in"))?;
    let by = given.value("--by");
    let most = given.parsed("--limit", count)?;
    let is_wanted = |place: &&ChangedPlace| return by.is_none_or(|by| return place.author.is_meant_by(by));
    let places: Vec<&ChangedPlace> = code.places.iter().filter(is_wanted).collect();
    if given.is_json()
    {
        return print_json(&code, &places, most.unwrap_or(usize::MAX));
    }
    if by.is_some() || given.has("--all")
    {
        let most = most.unwrap_or(if given.has("--all") { usize::MAX } else { LISTED });
        for place in places.iter().take(most)
        {
            println!("{}", line(place, by.is_none()));
        }
        println!("{} places{}", places.len(), if places.len() > most { format!(", {most} of them shown") } else { String::new() });
        return Ok(());
    }
    print_summary(&code);
    return Ok(());
}

fn print_summary(code: &ChangedCode)
{
    if code.places.is_empty()
    {
        println!("{} runs as its file says", code.program);
    }
    else
    {
        println!("{} was changed at {} places since it was started:", code.program, code.places.len());
    }
    for (author, count) in code.authors()
    {
        let from = match author
        {
            Author::OfGame { mod_id: Some(id), .. } => format!("  mod {id}"),
            Author::Outside { .. } => "  not a file of the game".to_string(),
            Author::Unknown => "  values, and code that leads nowhere else".to_string(),
            Author::OfGame { mod_id: None, .. } | Author::Memory => String::new(),
        };
        println!("{count:>7}  {}{from}", author.name());
    }
    if !code.packed.is_empty()
    {
        println!("{} is packed in the file, so only the jumps that lead out of it are found there", code.packed.join(", "));
    }
    if !code.neighbours.is_empty()
    {
        println!("two change the same part of the code, which can be a conflict:");
    }
    for both in &code.neighbours
    {
        println!("  {}  {} and {}", both.place, both.first.name(), both.second.name());
    }
    if !code.places.is_empty()
    {
        println!("`memory changes --by <name>` lists the places of one, `--all` those of all");
    }
}

fn line(place: &ChangedPlace, has_author: bool) -> String
{
    let short = |bytes: &[u8]| {
        let shown = hex(bytes.get(..SHOWN_BYTES).unwrap_or(bytes));
        return if bytes.len() > SHOWN_BYTES { format!("{shown} …") } else { shown };
    };
    let before = place.before.clone().or_else(|| return place.change.before.as_deref().map(short)).unwrap_or_else(|| return "?".to_string());
    let now = place.now.clone().unwrap_or_else(|| return short(&place.change.now));
    let author = if has_author { format!("  {}", place.author.name()) } else { String::new() };
    return format!("{:<28} {before}  →  {now}{author}", place.place);
}

fn author_json(author: &Author) -> serde_json::Value
{
    let kind = match author
    {
        Author::OfGame { .. } => "game",
        Author::Outside { .. } => "outside",
        Author::Memory => "memory",
        Author::Unknown => "unknown",
    };
    let file = matches!(author, Author::OfGame { .. } | Author::Outside { .. }).then(|| return author.name());
    return serde_json::json!({ "kind": kind, "file": file, "mod": author.mod_id() });
}

fn print_json(code: &ChangedCode, places: &[&ChangedPlace], most: usize) -> Result<(), AppError>
{
    let authors: Vec<_> = code.authors().into_iter().map(|(author, count)| return serde_json::json!({ "author": author_json(author), "count": count })).collect();
    let neighbours: Vec<_> = code.neighbours.iter().map(|both| {
        return serde_json::json!({ "place": both.place, "first": author_json(&both.first), "second": author_json(&both.second) });
    }).collect();
    let listed: Vec<_> = places.iter().take(most).map(|place| {
        return serde_json::json!({
            "at": place.change.at,
            "place": place.place,
            "is_code": place.change.is_code,
            "before": place.change.before.as_deref().map(hex),
            "now": hex(&place.change.now),
            "text_before": place.before,
            "text_now": place.now,
            "leads_to": place.change.leads_to,
            "author": author_json(&place.author),
        });
    }).collect();
    return print_json_report(&serde_json::json!({
        "program": code.program, "count": places.len(), "authors": authors, "places": listed, "side_by_side": neighbours, "packed": code.packed,
    }));
}
