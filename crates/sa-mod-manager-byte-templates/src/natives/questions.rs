//! What a template asks the person who runs it. Without answers the ones that it suggests itself are
//! taken, and it is said which those were. A script can be given answers, in the order it asks for them.

use super::Table;
use super::printing::printed;
use crate::machine::{Machine, Stop, Value};
use crate::outcome::Level;
use sa_mod_manager_byte_editing::values::parse_whole;

pub(super) const TEMPLATES: Table = &[
    ("MessageBox", message_box),
    ("InputRadioButtonBox", choice),
    ("InputNumber", number),
    ("InputFloat", real),
    ("InputString", text),
    ("InputWString", text),
    ("InputOpenFileName", other_name),
    ("InputSaveFileName", new_name),
    ("InputDirectory", no_name),
];

const OK: i128 = 1;
const YES: i128 = 2;
const NO: i128 = 4;
const CANCEL: i128 = 8;
/// What a number is that was asked for, when the answer is none.
const BAD_VALUE: i128 = i32::MIN as i128;
/// From the one that does least to the one that does most.
const BUTTONS: [(&str, i128); 4] = [("no", NO), ("cancel", CANCEL), ("ok", OK), ("yes", YES)];

pub(super) fn constant(name: &str) -> Option<i128>
{
    return Some(match name
    {
        "idOk" => OK,
        "idYes" => YES,
        "idNo" => NO,
        "idCancel" => CANCEL,
        "BAD_VALUE" => BAD_VALUE,
        _ => return None,
    });
}

/// `MessageBox(buttons, title, text, ...)`. Of several buttons the one is suggested that does least.
fn message_box(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let mask = machine.given_whole(given, 0)?;
    let text = if given.len() > 2 { printed(machine, given.get(2..).unwrap_or_default())? } else { String::new() };
    let buttons: Vec<(&str, i128)> = BUTTONS.into_iter().filter(|(_, button)| return mask & button != 0).collect();
    let usual = buttons.first().copied().unwrap_or(("ok", OK));
    if buttons.len() < 2 || !machine.is_asking()
    {
        machine.say(Level::Note, text);
        return Ok(Value::Whole(usual.1));
    }
    let names: Vec<&str> = buttons.iter().map(|(name, _)| return *name).collect();
    let answer = machine.ask(format!("{text} ({})", names.join(", ")), usual.0.to_string())?;
    let button = buttons.iter().find(|(name, _)| return name.eq_ignore_ascii_case(answer.trim())).unwrap_or(&usual);
    return Ok(Value::Whole(button.1));
}

fn text_of(machine: &mut Machine<'_>, given: &[Value], index: usize) -> Result<String, Stop>
{
    let text = if given.len() > index { machine.given_text(given, index)? } else { Vec::new() };
    return Ok(String::from_utf8_lossy(&text).into_owned());
}

/// `InputRadioButtonBox(title, caption, index, first, second, ...)`. An answer is one of the texts or its number.
fn choice(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    // Without a suggestion the first is as good as any other, and better than to give up.
    let index = machine.given_whole_or(given, 2, 0)?.max(0);
    let mut choices = Vec::new();
    for at in 3..given.len()
    {
        choices.push(text_of(machine, given, at)?);
    }
    let suggested = usize::try_from(index).ok().and_then(|index| return choices.get(index)).cloned().unwrap_or_default();
    let mut question = text_of(machine, given, 0)?;
    if machine.is_asking()
    {
        question = format!("{question} ({})", choices.join(", "));
    }
    let answer = machine.ask(question, suggested)?;
    let answer = answer.trim();
    let named = choices.iter().position(|choice| return choice.trim().eq_ignore_ascii_case(answer));
    let numbered = || return answer.parse::<usize>().ok().filter(|number| return *number < choices.len());
    return Ok(named.or_else(numbered).and_then(|chosen| return i128::try_from(chosen).ok()).map_or(Value::Whole(index), Value::Whole));
}

/// The answer to `(title, caption, suggestion)`.
fn answered(machine: &mut Machine<'_>, given: &[Value]) -> Result<String, Stop>
{
    let suggested = text_of(machine, given, 2)?;
    let question = text_of(machine, given, 1)?;
    return machine.ask(question, suggested);
}

/// `InputNumber(title, caption, suggestion)`
fn number(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let answer = answered(machine, given)?;
    let bad = if machine.is_asking() { BAD_VALUE } else { 0 };
    return Ok(Value::Whole(parse_whole(answer.trim()).unwrap_or(bad)));
}

fn real(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let answer = answered(machine, given)?;
    return Ok(Value::Real(answer.trim().parse().unwrap_or_default()));
}

fn text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let answer = answered(machine, given)?;
    return machine.made(answer);
}

/// `InputOpenFileName(title, ...)`. Nothing is suggested: only the person can say which file a script may open.
fn other_name(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    if !machine.is_asking()
    {
        return Ok(Value::text(""));
    }
    let question = text_of(machine, given, 0)?;
    let answer = machine.ask(format!("{question} (a file that it may open)"), String::new())?;
    return machine.made(answer);
}

/// `InputSaveFileName(title, filter, name, ending)`. The file is made by whoever runs the script.
fn new_name(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    if !machine.is_asking()
    {
        return Ok(Value::text(""));
    }
    let question = text_of(machine, given, 0)?;
    let name = text_of(machine, given, 2)?;
    let ending = text_of(machine, given, 3)?;
    let suggested = if name.is_empty() { format!("new file.{}", if ending.is_empty() { "bin" } else { ending.trim_start_matches(['.', '*']) }) } else { name };
    let answer = machine.ask(question, suggested)?;
    return machine.made(answer);
}

/// No folder is there for a script.
fn no_name(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::text(""));
}
