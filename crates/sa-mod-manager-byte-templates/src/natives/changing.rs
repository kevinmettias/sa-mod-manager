//! Functions of the 010 Editor that write into the file. A template may not, unless whoever runs it lets it.

use super::Table;
use super::searching::places_of;
use crate::machine::{Machine, Stop, Value, encode};
use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::values::Endian;
use std::rc::Rc;

pub(super) const TEMPLATES: Table = &[
    ("WriteByte", |machine, given| return write(machine, given, Scalar::signed(1))),
    ("WriteUByte", |machine, given| return write(machine, given, Scalar::unsigned(1))),
    ("WriteShort", |machine, given| return write(machine, given, Scalar::signed(2))),
    ("WriteUShort", |machine, given| return write(machine, given, Scalar::unsigned(2))),
    ("WriteInt", |machine, given| return write(machine, given, Scalar::signed(4))),
    ("WriteUInt", |machine, given| return write(machine, given, Scalar::unsigned(4))),
    ("WriteInt64", |machine, given| return write(machine, given, Scalar::signed(8))),
    ("WriteQuad", |machine, given| return write(machine, given, Scalar::signed(8))),
    ("WriteUInt64", |machine, given| return write(machine, given, Scalar::unsigned(8))),
    ("WriteUQuad", |machine, given| return write(machine, given, Scalar::unsigned(8))),
    ("WriteHFloat", |machine, given| return write(machine, given, Scalar::Real { bytes: 2 })),
    ("WriteFloat", |machine, given| return write(machine, given, Scalar::Real { bytes: 4 })),
    ("WriteDouble", |machine, given| return write(machine, given, Scalar::Real { bytes: 8 })),
    ("WriteString", write_string),
    ("WriteWString", write_wide_string),
    ("InsertBytes", insert_bytes),
    ("OverwriteBytes", overwrite_bytes),
    ("DeleteBytes", delete_bytes),
];

pub(super) const WRITERS: Table = &[("WriteBytes", write_bytes), ("ReplaceAll", replace_all), ("Histogram", histogram)];

fn write(machine: &mut Machine<'_>, given: &[Value], scalar: Scalar) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let value = machine.given(given, 1)?;
    let value = machine.cast(value, scalar)?;
    machine.put(at, &encode(&value, scalar, machine.endian))?;
    return Ok(Value::Nothing);
}

/// `WriteString(at, text)`, up to the zero of the text and without it.
fn write_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let text = machine.given_text(given, 1)?;
    machine.put(at, &text)?;
    return Ok(Value::Nothing);
}

fn write_wide_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let text = machine.given_text(given, 1)?;
    let is_big = machine.endian == Endian::Big;
    let bytes: Vec<u8> = String::from_utf8_lossy(&text).encode_utf16().flat_map(|unit| return if is_big { unit.to_be_bytes() } else { unit.to_le_bytes() }).collect();
    machine.put(at, &bytes)?;
    return Ok(Value::Nothing);
}

/// How many bytes the value at `index` asks for.
fn given_count(machine: &mut Machine<'_>, given: &[Value], index: usize) -> Result<usize, Stop>
{
    let count = machine.given_whole(given, index)?;
    let count = usize::try_from(count).map_err(|_| return machine.fault(format!("{count} is no number of bytes")))?;
    machine.pay_for(count)?;
    return Ok(count);
}

/// `count` bytes that are all the value at `index`, or 0.
fn filling(machine: &mut Machine<'_>, given: &[Value], index: usize, count: usize) -> Result<Vec<u8>, Stop>
{
    let byte = machine.given_whole_or(given, index, 0)?;
    return Ok(vec![u8::try_from(byte & 0xFF).unwrap_or_default(); count]);
}

/// `InsertBytes(at, count, value)`
fn insert_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    if at > machine.end()
    {
        return Err(machine.fault(format!("{:#X} is behind the end of the file", machine.address(at))));
    }
    let count = given_count(machine, given, 1)?;
    let bytes = filling(machine, given, 2, count)?;
    machine.replace_places(&[at..at], &bytes)?;
    return Ok(Value::Nothing);
}

/// `OverwriteBytes(at, count, value)`
fn overwrite_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let count = given_count(machine, given, 1)?;
    let bytes = filling(machine, given, 2, count)?;
    machine.put(at, &bytes)?;
    return Ok(Value::Nothing);
}

/// `DeleteBytes(at, count)`, as far as the file goes.
fn delete_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let count = u64::try_from(machine.given_whole(given, 1)?).unwrap_or(0);
    let end = at.saturating_add(count).min(machine.end());
    if at < end
    {
        machine.replace_places(&[at..end], &[])?;
    }
    return Ok(Value::Nothing);
}

/// `WriteBytes(list, at, count)`
fn write_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 1)?;
    let count = given_count(machine, given, 2)?;
    let bytes = given.first().map(|list| return machine.raw_bytes(list)).transpose()?.unwrap_or_default();
    let Some(bytes) = bytes.get(..count) else
    {
        return Err(machine.fault(format!("{count} bytes are asked for of a list that has {}", bytes.len())));
    };
    machine.put(at, bytes)?;
    return Ok(Value::Nothing);
}

/// `ReplaceAll(what, by, matches_case, whole_word, method, tolerance, forward, start, size, with_zeros, wildcard)`.
/// Says how often it was there.
fn replace_all(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let by = machine.given_bytes(given, 1)?;
    let has_zeros = machine.given_whole_or(given, 9, 0)? != 0;
    // The rest of them is what `FindAll` is given.
    let sought: Vec<Value> = given.iter().enumerate().filter(|(index, _)| return !matches!(index, 1 | 9)).map(|(_, value)| return value.clone()).collect();
    let mut places = places_of(machine, &sought)?;
    let mut from = 0;
    places.retain(|place| {
        let is_free = place.start >= from;
        from = if is_free { place.end } else { from };
        return is_free;
    });
    if !has_zeros
    {
        machine.replace_places(&places, &by)?;
        return Ok(Value::of_length(u64::try_from(places.len()).unwrap_or(u64::MAX)));
    }
    // A shorter text is filled up with zeros, so that nothing moves.
    for place in &places
    {
        let length = usize::try_from(place.end.saturating_sub(place.start)).unwrap_or_default();
        let mut filled = by.clone();
        filled.resize(length.max(by.len()), 0);
        machine.put(place.start, &filled)?;
    }
    return Ok(Value::of_length(u64::try_from(places.len()).unwrap_or(u64::MAX)));
}

/// `Histogram(start, size, counts)`: how often each of the 256 bytes is there. Says how many bytes were read.
fn histogram(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let start = machine.given_place(given, 0)?;
    let size = u64::try_from(machine.given_whole(given, 1)?).unwrap_or_default();
    let left = machine.end().saturating_sub(start);
    let size = if size == 0 { left } else { size.min(left) };
    machine.pay_for_reading(size)?;
    let bytes = machine.reader.bytes(start, usize::try_from(size).unwrap_or(usize::MAX)).unwrap_or_default();
    let mut counts = [0_i128; 256];
    for byte in &bytes
    {
        if let Some(count) = counts.get_mut(usize::from(*byte))
        {
            *count = count.saturating_add(1);
        }
    }
    if let Some(into) = given.get(2)
    {
        machine.store_given(into, Value::Row(Rc::new(counts.into_iter().map(Value::Whole).collect())))?;
    }
    return Ok(Value::of_length(size));
}
