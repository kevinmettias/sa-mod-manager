//! The file as lines of text, in the templates of the 010 Editor.

use super::Table;
use crate::machine::{Machine, Stop, Value};
use std::rc::Rc;

pub(super) const TEMPLATES: Table = &[
    ("TextGetNumLines", count),
    ("TextGetLineSize", size),
    ("TextAddressToLine", line_of_address),
    ("TextAddressToColumn", column_of_address),
    ("TextLineToAddress", address_of_line),
    ("TextColumnToAddress", address_of_column),
    ("TextWriteLine", write_line),
];
pub(super) const WRITERS: Table = &[("TextReadLine", read_line), ("TextReadLineW", read_line)];

/// Looked through at once for the ends of lines.
const WINDOW: u64 = 1 << 16;

/// Where each line begins. They are looked for once.
fn begins(machine: &mut Machine<'_>) -> Result<Rc<Vec<u64>>, Stop>
{
    if let Some(known) = &machine.line_begins
    {
        return Ok(Rc::clone(known));
    }
    let end = machine.end();
    machine.pay_for_reading(end)?;
    let mut all = vec![0];
    let mut at = 0_u64;
    while at < end
    {
        let length = WINDOW.min(end.saturating_sub(at));
        let bytes = machine.reader.bytes(at, usize::try_from(length).unwrap_or_default()).unwrap_or_default();
        machine.pay_for_reading(length)?;
        let ends = bytes.iter().enumerate().filter(|(_, byte)| return **byte == b'\n');
        let from = at;
        all.extend(ends.map(|(index, _)| return from.saturating_add(u64::try_from(index).unwrap_or(u64::MAX)).saturating_add(1)));
        at = at.saturating_add(length);
    }
    machine.pay_for(all.len().saturating_mul(size_of::<u64>()))?;
    let all = Rc::new(all);
    machine.line_begins = Some(Rc::clone(&all));
    return Ok(all);
}

fn count(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let all = begins(machine)?;
    return Ok(Value::of_length(u64::try_from(all.len()).unwrap_or(u64::MAX)));
}

/// Where a line begins and ends, with or without what ends it.
fn stretch(machine: &mut Machine<'_>, given: &[Value], index: usize, keeps_end: bool) -> Result<(u64, u64), Stop>
{
    let all = begins(machine)?;
    let line = machine.given_whole(given, index)?;
    let number = usize::try_from(line).ok().filter(|number| return *number < all.len());
    let Some(number) = number else
    {
        return Err(machine.fault(format!("there is no line {line}; there are {}", all.len())));
    };
    let from = all.get(number).copied().unwrap_or_default();
    let to = all.get(number.saturating_add(1)).copied().unwrap_or(machine.end());
    if keeps_end
    {
        return Ok((from, to));
    }
    let last = to.saturating_sub(2).max(from);
    let bytes = machine.reader.bytes(last, usize::try_from(to.saturating_sub(last)).unwrap_or_default()).unwrap_or_default();
    let ending = bytes.iter().rev().take_while(|byte| return matches!(**byte, b'\n' | b'\r')).count();
    return Ok((from, to.saturating_sub(u64::try_from(ending).unwrap_or_default())));
}

/// `TextGetLineSize(line, with_end)`
fn size(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let keeps_end = machine.given_whole_or(given, 1, 1)? != 0;
    let (from, to) = stretch(machine, given, 0, keeps_end)?;
    return Ok(Value::of_length(to.saturating_sub(from)));
}

/// The number of the line that an address is in, and where that line begins.
fn line_around(machine: &mut Machine<'_>, given: &[Value]) -> Result<Option<(u64, u64, u64)>, Stop>
{
    let at = machine.given_place(given, 0)?;
    let all = begins(machine)?;
    if at > machine.end()
    {
        return Ok(None);
    }
    let number = all.partition_point(|begin| return *begin <= at).saturating_sub(1);
    return Ok(Some((u64::try_from(number).unwrap_or(u64::MAX), all.get(number).copied().unwrap_or_default(), at)));
}

fn line_of_address(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return Ok(line_around(machine, given)?.map_or(Value::Whole(-1), |(line, _, _)| return Value::of_length(line)));
}

fn column_of_address(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return Ok(line_around(machine, given)?.map_or(Value::Whole(-1), |(_, begin, at)| return Value::of_length(at.saturating_sub(begin))));
}

fn address_of_line(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let (from, _) = stretch(machine, given, 0, true)?;
    return Ok(Value::Whole(machine.address(from)));
}

/// `TextColumnToAddress(line, column)`
fn address_of_column(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let (from, to) = stretch(machine, given, 0, true)?;
    let column = u64::try_from(machine.given_whole(given, 1)?).unwrap_or_default();
    return Ok(Value::Whole(machine.address(from.saturating_add(column).min(to))));
}

/// `TextWriteLine(text, line, with_end)`: puts a text in place of a line. Without its end, that stays.
fn write_line(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let has_end = machine.given_whole_or(given, 2, 1)? != 0;
    let (from, to) = stretch(machine, given, 1, has_end)?;
    machine.replace_places(&[from..to], &text)?;
    return Ok(Value::Nothing);
}

/// `TextReadLine(into, line, most, with_end)`: how many bytes it has.
fn read_line(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let most = u64::try_from(machine.given_whole_or(given, 2, 1 << 16)?).unwrap_or_default().min(1 << 16);
    let keeps_end = machine.given_whole_or(given, 3, 1)? != 0;
    let (from, to) = stretch(machine, given, 1, keeps_end)?;
    let length = to.saturating_sub(from).min(most);
    let bytes = machine.reader.bytes(from, usize::try_from(length).unwrap_or_default()).unwrap_or_default();
    let text = machine.made(bytes)?;
    if let Some(into) = given.first()
    {
        machine.store_given(into, text)?;
    }
    return Ok(Value::of_length(length));
}
