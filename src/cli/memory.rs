//! `memory`: the memory of the game while it runs: its table of values, searching, changing, holding,
//! the code that uses a value, and tables of other memory tools.

use crate::byte_editing::values::ValueKind;
use crate::live_memory::table::Entry;
use crate::prelude::AppError;
use crate::workspace::game_memory::key_actions::KeyAction;
use crate::workspace::game_memory::{GameMemory, Purpose, game_programs};
use super::given::{Given, KnownFlags, count};
use super::hex::told;
use super::{print_json_report, usage_error};

mod changes;
mod following;
mod lists;
mod loaded;
mod looking;
mod remembering;
mod searching;
mod standing;
mod table;

const SUBCOMMANDS: &str = "programs, table, get, set, do, undo, hold, remember, recall, remembered, add, remove, on, off, scan, next, back, group, found, forget, show, code, uses, structure, rows, pointers, template, copy, watch, trace, script, changes, loaded, speed, pause, resume, key, import, export, open";

const FLAGS: KnownFlags = KnownFlags {
    with_value: &[
        super::GAME_FLAG, "--program", "--type", "--name", "--group", "--note", "--at", "--length", "--limit", "--for", "--search", "--min",
        "--max", "--script", "--step", "--depth", "--in", "--from", "--to", "--with", "--out", "--by", "--within", "--against", "--every", "--as", "--set", "--row", "--export",
    ],
    without: &["--json", "--all", "--again", "--reads", "--runs", "--places", "--hex", "--any-case", "--unaligned", "--yes", "--absolute", "--calls", "--first", "--still", "--own", "--keep", "--since", "--delete", "--go"],
    repeated: &[],
};

pub(super) fn handle_memory_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut given = Given::read(arguments, FLAGS)?;
    let subcommand = given.next_word().ok_or_else(|| return usage_error(&format!("memory needs a subcommand: {SUBCOMMANDS}")))?;
    return match subcommand.as_str()
    {
        "programs" => programs(given),
        "table" => table::show(given),
        "get" => table::get(given),
        "set" => table::set(given),
        "do" => do_at_once(given),
        "undo" => undo(given),
        "hold" => table::hold(given),
        "remember" => remembering::remember(given),
        "recall" => remembering::recall(given),
        "remembered" => remembering::list(given),
        "add" => table::add(given),
        "remove" => table::remove(given),
        "on" => table::switch(given, true),
        "off" => table::switch(given, false),
        "import" => table::import(given),
        "export" => table::export(given),
        "open" => table::open_elsewhere(given),
        "scan" => searching::scan(given),
        "next" => searching::next(given),
        "back" => searching::back(given),
        "group" => searching::group(given),
        "found" => searching::found(given),
        "forget" => searching::forget(given),
        "pointers" => searching::pointers(given),
        "show" => looking::show(given),
        "code" => looking::code(given),
        "uses" => looking::uses(given),
        "structure" => looking::structure(given),
        "rows" => lists::rows(given),
        "template" => looking::template(given),
        "copy" => looking::copy(given),
        "watch" => looking::watch_place(given),
        "trace" => following::trace(given),
        "script" => standing::script(given),
        "pause" => standing::stand(given, true),
        "resume" => standing::stand(given, false),
        "changes" => changes::changes(given),
        "loaded" => loaded::loaded(given),
        "speed" => speed(given),
        "key" => table::key(given),
        other => Err(usage_error(&format!("unknown memory subcommand `{other}`; expected {SUBCOMMANDS}"))),
    };
}

fn open(given: &Given, purpose: Purpose) -> Result<GameMemory, AppError>
{
    let process_id = given.parsed("--program", |text| return text.parse::<u32>().map_err(|_| return format!("`{text}` is no number of a program")))?;
    return GameMemory::open(&given.game_root(), process_id, purpose);
}

fn programs(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let root = given.game_root();
    let running = game_programs(&root);
    let refusal = crate::workspace::game_memory::why_not(&root, Purpose::Change);
    if given.is_json()
    {
        let running: Vec<_> = running.iter().map(|program| return serde_json::json!({ "id": program.run.process_id, "name": program.name })).collect();
        return print_json_report(&serde_json::json!({ "programs": running, "not_changed_because": refusal }));
    }
    if running.is_empty()
    {
        println!("the game in {} does not run", root.display());
    }
    for program in &running
    {
        let version = GameMemory::open(&root, Some(program.run.process_id), Purpose::Look).map(|memory| return memory.version);
        let version = match version
        {
            Ok(Some(version)) => version,
            Ok(None) => "a version that no package knows".to_string(),
            Err(why) => why.to_string(),
        };
        println!("{:>7}  {}  {version}", program.run.process_id, program.name);
    }
    if let Some(refusal) = refusal
    {
        println!("not changed: {refusal}");
    }
    return Ok(());
}

/// Do once what a key can do: `money+=1000`, or `vehicles within 5: doors=1`.
fn do_at_once(mut given: Given) -> Result<(), AppError>
{
    let action = KeyAction::parse(&given.rest("what to do, such as money+=1000")?)?;
    let mut memory = open(&given, Purpose::Change)?;
    match action
    {
        KeyAction::Change { entry, how, value } => println!("{entry} is {}", memory.change_value(&entry, how, &value)?),
        KeyAction::ChangeList { list, within, column, value } => println!("{column} = {value}: {} of {list}", memory.change_list(&list, within, &column, &value)?),
        KeyAction::Recall(name) =>
        {
            let own = memory.own.clone();
            println!("{} values put back", memory.put_back(own.remembered_as(&name)?.1)?);
        }
        KeyAction::TakeBack => return undo(given),
        KeyAction::Turn(id) =>
        {
            if memory.entry(&id)?.script.is_none()
            {
                return Err(told(format!("say what to do with `{id}`, such as {id}+=100; `memory hold {id}` holds it")));
            }
            let is_on = memory.switched_on.contains_key(&id);
            if is_on { memory.switch_off(&id)? } else { memory.switch_on(&id)? }
            println!("{id} is {}", if is_on { "off" } else { "on" });
        }
    }
    return Ok(());
}

/// Take the last change of the game's memory back.
fn undo(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let memory = open(&given, Purpose::Change)?;
    let (what, taken) = memory.take_back(given.has("--all"))?;
    if given.is_json()
    {
        return print_json_report(&serde_json::json!({ "what": what, "restored": taken.restored, "left": taken.left }));
    }
    if taken.restored == 0
    {
        return Err(told(format!("the game has written there itself since `{what}`, so nothing was put back; --all puts the old values there anyway")));
    }
    println!("taken back: {what}");
    if taken.left > 0
    {
        println!("{} of {} places were left alone, as the game has written there itself since", taken.left, taken.left.saturating_add(taken.restored));
    }
    return Ok(());
}

/// Tell how fast time goes for the game, or change it.
fn speed(mut given: Given) -> Result<(), AppError>
{
    let factor = given.next_word();
    given.nothing_more()?;
    let factor = factor.map(|text| {
        let factor = text.trim_end_matches(['x', '×']).parse::<f64>();
        return factor.map_err(|_| return usage_error(&format!("`{text}` is no speed; 2 is twice as fast and 0.5 half as fast")));
    });
    let factor = factor.transpose()?;
    let mut memory = open(&given, if factor.is_some() { Purpose::Change } else { Purpose::Look })?;
    if let Some(factor) = factor
    {
        memory.set_speed(factor)?;
    }
    // What is there now, and not only what was asked for.
    let speed = (memory.speed() * 1000.0).round() / 1000.0;
    if given.is_json()
    {
        return print_json_report(&serde_json::json!({ "speed": speed }));
    }
    println!("{speed}×");
    return Ok(());
}

/// The entry that the words name: one of the table, or a place with the kind that `--type` says.
fn entry(given: &Given, memory: &GameMemory, text: &str) -> Result<Entry, AppError>
{
    if let Ok(entry) = memory.entry(text)
    {
        return Ok(entry);
    }
    let kind = given.value("--type").unwrap_or("i32");
    ValueKind::parse(kind).map_err(|why| return usage_error(&format!("--type: {why}")))?;
    let entry = Entry {
        id: text.to_string(),
        name: text.to_string(),
        at: Some(text.to_string()),
        kind: Some(kind.to_string()),
        length: given.parsed("--length", count)?,
        hex: given.has("--hex"),
        ..Entry::default()
    };
    entry.check().map_err(told)?;
    return Ok(entry);
}
