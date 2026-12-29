//! The files that a script works on: the one it runs over and those it makes. It reads no other file of
//! this computer than the ones that the person named, and writes none. What it saves is handed to whoever runs it.

use super::Table;
use super::printing::printed;
use crate::machine::{Machine, Stop, Value};
use crate::outcome::Level;

pub(super) const TEMPLATES: Table = &[
    ("GetFileName", file_name),
    ("GetFileNameW", file_name),
    ("GetFileNum", |machine, _| return Ok(whole(machine.script.current().0))),
    ("FileCount", |machine, _| return Ok(whole(machine.script.file_count()))),
    ("FindOpenFile", find_open),
    ("FindOpenFileW", find_open),
    ("FileNew", new),
    ("FileOpen", open),
    ("FPrintf", print_into),
    ("RunTemplate", run_template),
    ("GetScriptName", script_name),
    ("GetScriptNameW", script_name),
    ("GetScriptFileName", script_file_name),
    ("GetScriptFileNameW", script_file_name),
    ("FileSelect", select),
    ("FileClose", close),
    ("FileSave", save),
    ("FileSaveRange", save_range),
];

fn whole(number: usize) -> Value
{
    return Value::of_length(u64::try_from(number).unwrap_or(u64::MAX));
}

fn file_name(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let name = machine.script.current().1.to_string();
    return machine.made(name);
}

fn given_name(machine: &mut Machine<'_>, given: &[Value]) -> Result<String, Stop>
{
    let name = machine.given_text(given, 0)?;
    return Ok(String::from_utf8_lossy(&name).into_owned());
}

fn find_open(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let name = given_name(machine, given)?;
    return Ok(machine.script.number_of(&name).map_or(Value::Whole(-1), whole));
}

/// `FileNew(kind, is_active)`
fn new(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    if !machine.may_change()
    {
        return Ok(Value::Whole(-1));
    }
    let is_active = machine.given_whole_or(given, 1, 1)? != 0;
    return machine.new_file(is_active).map(whole);
}

/// Only what the person has named is open to a script.
fn open(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let name = given_name(machine, given)?;
    let opened = machine.open_file(&name)?;
    if opened.is_none()
    {
        machine.say(Level::Warning, format!("it wants to open `{name}`, which it cannot: a script gets only the files that you name in an answer"));
    }
    return Ok(opened.map_or(Value::Whole(-1), whole));
}

/// `FPrintf(file, format, ...)`, where that file is read and written next. Says how many bytes it was.
fn print_into(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    let text = printed(machine, given.get(1..).unwrap_or_default())?;
    if !machine.may_change()
    {
        return Ok(Value::Whole(0));
    }
    let before = machine.script.current().0;
    if !usize::try_from(number).is_ok_and(|number| return machine.select_file(number))
    {
        return Err(machine.fault(format!("there is no open file {number}")));
    }
    let at = machine.position;
    machine.put(at, text.as_bytes())?;
    machine.move_to(at.saturating_add(u64::try_from(text.len()).unwrap_or(u64::MAX)));
    machine.select_file(before);
    return Ok(whole(text.len()));
}

/// `RunTemplate(name)`, or without a name the one that ran first. Says 0, or -1 when there is none.
fn run_template(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let name = if given.is_empty() { String::new() } else { given_name(machine, given)? };
    let index = if name.is_empty() { Some(0).filter(|_| return machine.has_templates()) } else { machine.template_named(&name) };
    let Some(index) = index else
    {
        machine.say(Level::Warning, format!("it wants to run the template `{name}`, which is not on this computer"));
        return Ok(Value::Whole(-1));
    };
    machine.run_template(index)?;
    return Ok(Value::Whole(0));
}

fn script_file_name(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let name = machine.script_name().to_string();
    return machine.made(name);
}

fn script_name(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let name = machine.script_name().rsplit(['/', '\\']).next().unwrap_or_default().to_string();
    return machine.made(name);
}

fn select(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    let is_there = usize::try_from(number).is_ok_and(|number| return machine.select_file(number));
    return if is_there { Ok(Value::Nothing) } else { Err(machine.fault(format!("there is no open file {number}"))) };
}

fn close(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    machine.close_file();
    return Ok(Value::Nothing);
}

/// `FileSave()` keeps what was changed, which happens at the end anyway, and `FileSave(name)` makes a new file.
fn save(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    if !given.is_empty() && machine.may_change()
    {
        let name = given_name(machine, given)?;
        machine.save_file(&name)?;
    }
    return Ok(Value::Whole(0));
}

/// `FileSaveRange(name, start, size)`
fn save_range(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    if machine.may_change()
    {
        let name = given_name(machine, given)?;
        let start = machine.given_place(given, 1)?;
        let size = u64::try_from(machine.given_whole(given, 2)?).unwrap_or_default();
        machine.make_file(&name, start..start.saturating_add(size))?;
    }
    return Ok(Value::Whole(0));
}
