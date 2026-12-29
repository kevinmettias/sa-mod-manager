//! What a template asks somebody who sits in front of the 010 Editor. Nobody is asked here:
//! the answer is the one that the template itself suggests, and it is said which that was.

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
    ("InputOpenFileName", no_name),
    ("InputSaveFileName", no_name),
    ("InputDirectory", no_name),
];

const OK: i128 = 1;
const YES: i128 = 2;
const NO: i128 = 4;
const CANCEL: i128 = 8;

pub(super) fn constant(name: &str) -> Option<i128>
{
    return Some(match name
    {
        "idOk" => OK,
        "idYes" => YES,
        "idNo" => NO,
        "idCancel" => CANCEL,
        _ => return None,
    });
}

/// `MessageBox(buttons, title, text, ...)`. Of its buttons the one is taken that does least.
fn message_box(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let buttons = machine.given_whole(given, 0)?;
    let text = if given.len() > 2 { printed(machine, given.get(2..).unwrap_or_default())? } else { String::new() };
    machine.say(Level::Note, text);
    return Ok(Value::Whole([NO, CANCEL, OK, YES].into_iter().find(|button| return buttons & button != 0).unwrap_or(OK)));
}

/// Says what was asked and what was taken for the answer.
fn assume(machine: &mut Machine<'_>, given: &[Value], index: usize, answer: &str) -> Result<(), Stop>
{
    let question = if given.len() > index { machine.given_text(given, index)? } else { Vec::new() };
    machine.say(Level::Warning, format!("the template asks `{}`, and `{answer}` is taken for the answer", String::from_utf8_lossy(&question)));
    return Ok(());
}

/// `InputRadioButtonBox(title, caption, index, first, second, ...)`
fn choice(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    // Without a suggestion the first is as good as any other, and better than to give up.
    let index = machine.given_whole_or(given, 2, 0)?.max(0);
    let answer = usize::try_from(index).unwrap_or_default().saturating_add(3);
    let answer = if given.len() > answer { machine.given_text(given, answer)? } else { Vec::new() };
    assume(machine, given, 0, &String::from_utf8_lossy(&answer))?;
    return Ok(Value::Whole(index));
}

fn suggested(machine: &mut Machine<'_>, given: &[Value]) -> Result<String, Stop>
{
    let answer = if given.len() > 2 { machine.given_text(given, 2)? } else { Vec::new() };
    let answer = String::from_utf8_lossy(&answer).into_owned();
    assume(machine, given, 1, &answer)?;
    return Ok(answer);
}

/// `InputNumber(title, caption, suggestion)`
fn number(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let answer = suggested(machine, given)?;
    return Ok(Value::Whole(parse_whole(answer.trim()).unwrap_or_default()));
}

fn real(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let answer = suggested(machine, given)?;
    return Ok(Value::Real(answer.trim().parse().unwrap_or_default()));
}

fn text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let answer = suggested(machine, given)?;
    return machine.made(answer);
}

fn no_name(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::text(""));
}
