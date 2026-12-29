//! The table of a game's memory: reading, writing, holding and scripts, the person's own entries, and
//! the tables of other tools.

use crate::live_memory::table::{Entry, Hold, Holding, Reading, Table, from_exchange, to_exchange};
use crate::prelude::{AppError, Path, write_bytes_atomic};
use crate::workspace::byte_tools::{ToolRequest, open_in_tool};
use crate::workspace::game_memory::key_actions::KeyAction;
use crate::workspace::game_memory::kept::{keep_own_table, own_table};
use crate::workspace::game_memory::{GameMemory, Purpose, game_programs};
use std::time::{Duration, Instant};
use super::{Given, count, entry, open, print_json_report, told, usage_error};

/// Often enough that a game does not show the value it had in between.
const HOLD_EVERY: Duration = Duration::from_millis(30);

fn shown(entry: &Entry, reading: &Reading) -> String
{
    let value = reading.text.clone().unwrap_or_else(|| return "–".to_string());
    let value = reading.choice.as_ref().map_or(value.clone(), |choice| return format!("{value} ({choice})"));
    let place = reading.at.map(|at| return format!("  at {at:X}")).unwrap_or_default();
    return format!("{:<26} {value}{place}  {}", entry.id, entry.name);
}

pub(super) fn show(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let search = given.value("--search").unwrap_or_default().to_lowercase();
    let is_sought = |entry: &Entry| return [&entry.id, &entry.name, &entry.group].iter().any(|text| return text.to_lowercase().contains(&search));
    // Without the game the table of the person is all there is: which version of it runs is not known.
    let memory = if game_programs(&given.game_root()).is_empty() { None } else { Some(open(&given, Purpose::Look)?) };
    let table = memory.as_ref().map_or_else(|| return own_table(&given.game_root()).map(|own| return own.table), |memory| return Ok(memory.table()))?;
    let rows: Vec<(&Entry, Option<Reading>, bool)> = table
        .entries
        .iter()
        .filter(|entry| return is_sought(entry))
        .map(|entry| {
            let reading = memory.as_ref().map(|memory| return entry.read(&memory.program, &memory.names()));
            return (entry, reading, memory.as_ref().is_some_and(|memory| return memory.switched_on.contains_key(&entry.id)));
        })
        .collect();
    if given.is_json()
    {
        let rows: Vec<_> = rows.iter().map(|(entry, reading, is_on)| {
            let (at, value) = reading.as_ref().map(|reading| return (reading.at, reading.text.clone())).unwrap_or_default();
            return serde_json::json!({ "entry": entry, "found_at": at, "value": value, "is_on": is_on });
        }).collect();
        return print_json_report(&serde_json::json!({ "version": memory.and_then(|memory| return memory.version), "entries": rows }));
    }
    match &memory
    {
        Some(memory) => println!("version: {}", memory.version.as_deref().unwrap_or("none that a package knows")),
        None => println!("the game does not run; these are your own entries"),
    }
    let mut group = "";
    for (entry, reading, is_on) in &rows
    {
        if entry.group != group
        {
            group = &entry.group;
            println!("{group}:");
        }
        if entry.script.is_some()
        {
            println!("{:<26} {}  {}", entry.id, if *is_on { "[on]" } else { "[off]" }, entry.name);
            continue;
        }
        let nothing = Reading { at: None, text: None, choice: None };
        println!("{}", shown(entry, reading.as_ref().unwrap_or(&nothing)));
    }
    println!("{} entries", rows.len());
    return Ok(());
}

pub(super) fn get(mut given: Given) -> Result<(), AppError>
{
    let name = given.word("entry or place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let entry = entry(&given, &memory, &name)?;
    let reading = entry.read(&memory.program, &memory.names());
    if given.is_json()
    {
        return print_json_report(&serde_json::json!({ "id": entry.id, "at": reading.at, "value": reading.text, "choice": reading.choice }));
    }
    if reading.text.is_none()
    {
        // The message of the place says what is missing.
        memory.place(&name)?;
        return Err(told(format!("`{name}` cannot be read now")));
    }
    println!("{}", shown(&entry, &reading));
    return Ok(());
}

pub(super) fn set(mut given: Given) -> Result<(), AppError>
{
    let name = given.word("entry or place")?;
    let value = given.rest("value")?;
    let memory = open(&given, Purpose::Change)?;
    let entry = entry(&given, &memory, &name)?;
    let names = memory.names();
    let before = entry.read(&memory.program, &names);
    memory.change(&format!("{} = {value}", entry.name), |program| return entry.write(program, &names, &value).map_err(told))?;
    let after = entry.read(&memory.program, &names);
    println!("{}  (was {})", shown(&entry, &after), before.text.unwrap_or_else(|| return "–".to_string()));
    return Ok(());
}

fn seconds(given: &Given) -> Result<Option<Duration>, AppError>
{
    return given.parsed("--for", |text| {
        let seconds = text.parse::<f64>().ok().and_then(|seconds| return Duration::try_from_secs_f64(seconds).ok());
        return seconds.ok_or_else(|| return format!("`{text}` is no number of seconds"));
    });
}

/// Hold values for as long as this runs: `<entry>=<value>`, `<entry>` for what it is now, and with a `+`
/// or a `-` behind the entry it may still rise or fall.
pub(super) fn hold(mut given: Given) -> Result<(), AppError>
{
    let mut asked = vec![given.word("entry or place to hold")?];
    asked.extend(std::iter::from_fn(|| return given.next_word()));
    let most = seconds(&given)?;
    let memory = open(&given, Purpose::Change)?;
    let names = memory.names();
    let mut held = Table::default();
    let mut holding = Holding::default();
    for asked in asked
    {
        let (name, value) = asked.split_once('=').map_or((asked.as_str(), None), |(name, value)| return (name, Some(value)));
        let (name, hold) = match name.strip_suffix('+').map(|name| return (name, Hold::MayRise)).or_else(|| return name.strip_suffix('-').map(|name| return (name, Hold::MayFall)))
        {
            Some(way) => way,
            None => (name, Hold::Still),
        };
        let entry = entry(&given, &memory, name)?;
        let now = entry.read(&memory.program, &names).text;
        let value = value.map(str::to_string).or(now).ok_or_else(|| return told(format!("`{name}` cannot be read now; say what to hold it at")))?;
        memory.change(&format!("{name} held at {value}"), |program| return entry.write(program, &names, &value).map_err(told))?;
        println!("held: {name} at {value}");
        holding.hold(&entry.id, hold, &value);
        held.entries.push(entry);
    }
    println!("{}", if most.is_some() { "until the time is over or the game ends" } else { "until this is stopped with Ctrl+C or the game ends" });
    let began = Instant::now();
    let mut told_of: Vec<String> = Vec::new();
    while most.is_none_or(|most| return began.elapsed() < most) && crate::game_launch::is_program_running_as(memory.run.process_id, Some(memory.run.started))
    {
        for (id, problem) in holding.keep(&held, &memory.program, &names)
        {
            if !told_of.contains(&id)
            {
                println!("{id}: {problem}");
                told_of.push(id);
            }
        }
        std::thread::sleep(HOLD_EVERY);
    }
    return Ok(());
}

/// Give an entry a key that switches it while the game is played, `none` takes it away.
pub(super) fn key(mut given: Given) -> Result<(), AppError>
{
    let Some(id) = given.next_word() else
    {
        return tell_keys(&given);
    };
    let key = given.word("key")?;
    given.nothing_more()?;
    let root = given.game_root();
    let mut own = own_table(&root)?;
    own.set_key(&id, Some(key.as_str()).filter(|key| return !key.eq_ignore_ascii_case("none")))?;
    keep_own_table(&root, &own)?;
    let line = KeyAction::parse(&id)?.line();
    match own.keys.get(&line)
    {
        Some(key) => println!("{key}: {line}. It works while the game is played and the window of the manager is open"),
        None => println!("`{line}` has no key"),
    }
    return Ok(());
}

/// Every key, and what it does.
fn tell_keys(given: &Given) -> Result<(), AppError>
{
    let own = own_table(&given.game_root())?;
    if given.is_json()
    {
        let keys: Vec<_> = own.keys.iter().map(|(line, key)| return serde_json::json!({ "key": key, "does": line })).collect();
        return print_json_report(&keys);
    }
    for (line, key) in &own.keys
    {
        println!("{key:<8} {line}");
    }
    println!("{} keys; `memory key money+=1000 F7` gives one", own.keys.len());
    return Ok(());
}

pub(super) fn add(mut given: Given) -> Result<(), AppError>
{
    let at = given.next_word();
    given.nothing_more()?;
    let root = given.game_root();
    let script = given.value("--script").map(|path| {
        return std::fs::read_to_string(path).map_err(|err| return told(format!("read {path}: {err}")));
    }).transpose()?;
    if at.is_some() == script.is_some()
    {
        return Err(usage_error("memory add needs a place or a --script file"));
    }
    let number = |text: &str| return text.parse::<f64>().map_err(|_| return format!("`{text}` is no number"));
    let entry = Entry {
        id: String::new(),
        name: given.value("--name").ok_or_else(|| return usage_error("--name says what it is"))?.to_string(),
        group: given.value("--group").unwrap_or_default().to_string(),
        note: given.value("--note").map(str::to_string),
        kind: at.is_some().then(|| return given.value("--type").unwrap_or("i32").to_string()),
        at,
        length: given.parsed("--length", count)?,
        min: given.parsed("--min", number)?,
        max: given.parsed("--max", number)?,
        hex: given.has("--hex"),
        script,
        ..Entry::default()
    };
    let mut own = own_table(&root)?;
    let id = own.put(entry)?;
    keep_own_table(&root, &own)?;
    println!("added as `{id}`");
    return Ok(());
}

pub(super) fn remove(mut given: Given) -> Result<(), AppError>
{
    let id = given.word("entry")?;
    given.nothing_more()?;
    let root = given.game_root();
    let mut own = own_table(&root)?;
    let removed = own.remove(&id)?;
    keep_own_table(&root, &own)?;
    println!("removed: {}", removed.name);
    return Ok(());
}

pub(super) fn switch(mut given: Given, is_on: bool) -> Result<(), AppError>
{
    let id = given.word("script")?;
    given.nothing_more()?;
    let mut memory = open(&given, Purpose::Change)?;
    if is_on { memory.switch_on(&id)? } else { memory.switch_off(&id)? }
    println!("{id} is {}", if is_on { "on" } else { "off" });
    return Ok(());
}

/// The name that a table of another tool has for the program itself.
fn program_name(given: &Given) -> String
{
    return crate::workspace::game_memory::program_name(&given.game_root());
}

pub(super) fn import(mut given: Given) -> Result<(), AppError>
{
    let path = given.word("the table to import")?;
    given.nothing_more()?;
    let text = std::fs::read(&path).map_err(|err| return told(format!("read {path}: {err}")))?;
    let imported = from_exchange(&String::from_utf8_lossy(&text), &program_name(&given)).map_err(|why| return told(format!("{path}: {why}")))?;
    let root = given.game_root();
    let mut own = own_table(&root)?;
    let count = own.take_in(imported.table, imported.names)?;
    keep_own_table(&root, &own)?;
    for note in imported.notes
    {
        println!("{note}");
    }
    println!("{count} entries taken over from {path}");
    return Ok(());
}

/// What is known without the game running: the person's own entries; with it, also those of its version.
fn whole_table(given: &Given) -> Result<Table, AppError>
{
    if game_programs(&given.game_root()).is_empty()
    {
        return Ok(own_table(&given.game_root())?.table);
    }
    return open(given, Purpose::Look).map(|memory: GameMemory| return memory.table());
}

pub(super) fn export(mut given: Given) -> Result<(), AppError>
{
    let path = given.word("the file to write")?;
    given.nothing_more()?;
    let table = whole_table(&given)?;
    if Path::new(&path).exists() && !given.has("--yes")
    {
        return Err(told(format!("{path} is there already; --yes replaces it")));
    }
    let text = to_exchange(&table, &program_name(&given)).map_err(told)?;
    write_bytes_atomic(Path::new(&path), text.as_bytes())?;
    println!("{} entries written to {path}", table.entries.len());
    return Ok(());
}

/// Hand the table to another memory tool.
pub(super) fn open_elsewhere(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let root = given.game_root();
    // What applies to opening the memory here applies to handing it over too.
    if let Some(why) = crate::workspace::game_memory::why_not(&root, Purpose::Change)
    {
        return Err(told(why));
    }
    let table = whole_table(&given)?;
    let text = to_exchange(&table, &program_name(&given)).map_err(told)?;
    let path = crate::prelude::state_directory(&root).join("memory").join("handed-over.CT");
    write_bytes_atomic(&path, text.as_bytes())?;
    let started = open_in_tool(&ToolRequest { tool: given.value("--in"), table: Some(&path), ..ToolRequest::default() })?;
    crate::cli::hex::print_started(&started);
    return Ok(());
}
