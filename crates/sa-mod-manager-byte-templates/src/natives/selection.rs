//! What is marked in the file, and the clipboard. The clipboard is the script's own while it runs, and
//! what is in it at the end goes to whoever runs it.

use super::Table;
use super::texts::write_at;
use crate::machine::{Machine, Stop, Value};
use std::ops::Range;

pub(super) const TEMPLATES: Table = &[
    ("GetCursorPos", start),
    ("GetSelStart", start),
    ("GetSelSize", size),
    ("SetCursorPos", |machine, given| return select(machine, given, false)),
    ("SetSelection", |machine, given| return select(machine, given, true)),
    ("CopyToClipboard", copy),
    ("CutToClipboard", cut),
    ("PasteFromClipboard", paste),
    ("ClearClipboard", clear),
    ("CopyStringToClipboard", copy_text),
    ("GetClipboardString", clipboard_text),
    ("GetClipboardIndex", |_, _| return Ok(Value::Whole(0))),
    ("SetClipboardIndex", |_, _| return Ok(Value::Whole(0))),
];
pub(super) const WRITERS: Table = &[("CopyBytesToClipboard", copy_bytes), ("GetClipboardBytes", clipboard_bytes)];

fn start(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let start = machine.script.selection().start;
    return Ok(Value::Whole(machine.address(start)));
}

fn size(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let selection = machine.script.selection();
    return Ok(Value::of_length(selection.end.saturating_sub(selection.start)));
}

fn select(machine: &mut Machine<'_>, given: &[Value], has_size: bool) -> Result<Value, Stop>
{
    let start = machine.given_place(given, 0)?;
    let size = if has_size { u64::try_from(machine.given_whole(given, 1)?).unwrap_or_default() } else { 0 };
    machine.script.select(start..start.saturating_add(size));
    return Ok(Value::Nothing);
}

/// What is marked, as far as the file goes.
fn marked(machine: &mut Machine<'_>) -> Result<(Range<u64>, Vec<u8>), Stop>
{
    let Range { start, end } = machine.script.selection();
    let end = end.min(machine.end());
    let length = usize::try_from(end.saturating_sub(start)).unwrap_or(usize::MAX);
    machine.pay_for(length)?;
    return Ok((start..end.max(start), machine.reader.bytes(start, length).unwrap_or_default()));
}

fn copy(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let (_, bytes) = marked(machine)?;
    machine.script.clipboard = Some(bytes);
    return Ok(Value::Nothing);
}

fn cut(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let (range, bytes) = marked(machine)?;
    let start = range.start;
    machine.replace_places(&[range], &[])?;
    machine.script.clipboard = Some(bytes);
    machine.script.select(start..start);
    return Ok(Value::Nothing);
}

fn paste(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let bytes = machine.script.clipboard.clone().unwrap_or_default();
    machine.pay_for(bytes.len())?;
    let (range, _) = marked(machine)?;
    let end = range.start.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    machine.replace_places(&[range], &bytes)?;
    machine.script.select(end..end);
    return Ok(Value::Nothing);
}

fn clear(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    machine.script.clipboard = None;
    return Ok(Value::Nothing);
}

fn copy_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    machine.script.clipboard = Some(machine.given_text(given, 0)?);
    return Ok(Value::Nothing);
}

/// `CopyBytesToClipboard(list, count)`
fn copy_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let mut bytes = given.first().map(|list| return machine.raw_bytes(list)).transpose()?.unwrap_or_default();
    bytes.truncate(usize::try_from(machine.given_whole(given, 1)?).unwrap_or_default());
    machine.script.clipboard = Some(bytes);
    return Ok(Value::Nothing);
}

fn clipboard_text(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return machine.made(machine.script.clipboard.clone().unwrap_or_default());
}

/// `GetClipboardBytes(list, most)`. Says how many there were.
fn clipboard_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let mut bytes = machine.script.clipboard.clone().unwrap_or_default();
    bytes.truncate(usize::try_from(machine.given_whole(given, 1)?).unwrap_or_default());
    write_at(machine, given, 0, &bytes)?;
    return Ok(Value::of_length(u64::try_from(bytes.len()).unwrap_or(u64::MAX)));
}
