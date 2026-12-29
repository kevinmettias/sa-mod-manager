//! Reading the file from a pattern without placing anything.

use super::Table;
use super::core::{endian_of, scalar_of};
use crate::machine::{Machine, Stop, Value};
use sa_mod_manager_byte_editing::search::{BytePattern, Query, SearchOptions, find_all};
use std::ops::Range;

pub(super) const PATTERNS: Table = &[
    ("std::mem::size", size),
    ("std::mem::base_address", base_address),
    ("std::mem::eof", eof),
    ("std::mem::read_unsigned", read_unsigned),
    ("std::mem::read_signed", read_signed),
    ("std::mem::read_string", read_string),
    ("std::mem::read_bits", read_bits),
    ("std::mem::find_sequence", find_sequence),
    ("std::mem::find_sequence_in_range", find_sequence_in_range),
    ("std::mem::find_string", find_string),
    ("std::mem::find_string_in_range", find_string_in_range),
    ("std::mem::align_to", align_to),
    ("std::mem::current_bit_offset", current_bit_offset),
    ("std::mem::create_section", section),
    ("std::mem::copy_to_section", section),
    ("std::mem::copy_value_to_section", section),
];

fn size(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::of_length(machine.end()));
}

fn base_address(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::of_length(machine.base));
}

fn eof(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::Flag(machine.here() >= machine.end()));
}

fn read_number(machine: &mut Machine<'_>, given: &[Value], is_signed: bool) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let bytes = machine.given_whole(given, 1)?;
    let scalar = scalar_of(machine, bytes, is_signed)?;
    let order = machine.given_whole_or(given, 2, 0)?;
    let endian = if order == 0 { machine.endian } else { endian_of(machine, order)? };
    if machine.is_detached()
    {
        return Ok(Value::Whole(0));
    }
    let value = machine.reader.scalar(at, scalar, endian);
    return value.ok_or_else(|| return machine.fault(format!("{bytes} bytes cannot be read at {:#X}", machine.address(at))));
}

fn read_unsigned(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return read_number(machine, given, false);
}

fn read_signed(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return read_number(machine, given, true);
}

fn read_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let length = machine.given_whole(given, 1)?;
    let length = usize::try_from(length).map_err(|_| return machine.fault(format!("a text cannot have {length} characters")))?;
    if machine.is_detached()
    {
        return Ok(Value::text(""));
    }
    machine.pay_for(length)?;
    let bytes = machine.reader.bytes(at, length);
    return bytes.map(Value::text).ok_or_else(|| return machine.fault(format!("{length} bytes cannot be read at {:#X}", machine.address(at))));
}

/// The address of match number `occurrence`, or -1.
fn find(machine: &mut Machine<'_>, occurrence: i128, range: Range<u64>, bytes: &[u8]) -> Result<Value, Stop>
{
    let Ok(occurrence) = usize::try_from(occurrence) else
    {
        return Ok(Value::Whole(-1));
    };
    machine.pay_for_reading(range.end.min(machine.end()).saturating_sub(range.start))?;
    let query = Query::Pattern(BytePattern::exact(bytes));
    let options = SearchOptions { limit: occurrence.saturating_add(1), ..SearchOptions::default() };
    let found = find_all(machine.reader.source(), range, &query, options);
    machine.pay_for(found.len())?;
    return Ok(Value::Whole(found.get(occurrence).map_or(-1, |found| return machine.address(found.at))));
}

fn bytes_from(machine: &mut Machine<'_>, given: &[Value], from: usize) -> Result<Vec<u8>, Stop>
{
    let mut bytes = Vec::new();
    for index in from..given.len()
    {
        let byte = machine.given_whole(given, index)?;
        bytes.push(u8::try_from(byte).map_err(|_| return machine.fault(format!("{byte} is no byte")))?);
    }
    return Ok(bytes);
}

fn find_sequence(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let occurrence = machine.given_whole(given, 0)?;
    let bytes = bytes_from(machine, given, 1)?;
    return find(machine, occurrence, 0..machine.end(), &bytes);
}

fn find_sequence_in_range(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let occurrence = machine.given_whole(given, 0)?;
    let [from, to] = [machine.given_place(given, 1)?, machine.given_place(given, 2)?];
    let bytes = bytes_from(machine, given, 3)?;
    return find(machine, occurrence, from..to, &bytes);
}

fn find_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let occurrence = machine.given_whole(given, 0)?;
    let text = machine.given_text(given, 1)?;
    return find(machine, occurrence, 0..machine.end(), &text);
}

fn find_string_in_range(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let occurrence = machine.given_whole(given, 0)?;
    let [from, to] = [machine.given_place(given, 1)?, machine.given_place(given, 2)?];
    let text = machine.given_text(given, 3)?;
    return find(machine, occurrence, from..to, &text);
}

/// The next multiple of the first number from the second on.
fn align_to(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [alignment, value] = [machine.given_whole(given, 0)?, machine.given_whole(given, 1)?];
    let over = value.checked_rem_euclid(alignment).unwrap_or_default();
    return Ok(Value::Whole(if over == 0 { value } else { value.saturating_add(alignment.saturating_sub(over)) }));
}

fn current_bit_offset(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::of_length(machine.bit_offset()));
}

fn section(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Err(machine.fault("this template unpacks something into a section of its own, which is not known here"));
}

/// `read_bits(place, first_bit, count)`, where bit 0 is the lowest of the first byte.
fn read_bits(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let at = machine.given_place(given, 0)?;
    let [first, count] = [machine.given_whole(given, 1)?, machine.given_whole(given, 2)?];
    let bits = usize::try_from(first).ok().zip(usize::try_from(count).ok()).filter(|(first, count)| return *first < 1 << 40 && *count <= 128);
    let Some((first, count)) = bits else
    {
        return Err(machine.fault("from 0 to 128 bits can be read at once"));
    };
    if machine.is_detached()
    {
        return Ok(Value::Whole(0));
    }
    let start = at.saturating_add(u64::try_from(first / 8).unwrap_or(u64::MAX));
    let skipped = first % 8;
    let taken = skipped.saturating_add(count).div_ceil(8);
    let bytes = machine.reader.bytes(start, taken).ok_or_else(|| return machine.fault(format!("nothing can be read at {:#X}", machine.address(start))))?;
    let bit = |index: usize| return bytes.get(index / 8).is_some_and(|byte| return byte >> (index % 8) & 1 == 1);
    let value = (skipped..skipped.saturating_add(count)).rev().fold(0_i128, |value, index| return value << 1 | i128::from(bit(index)));
    return Ok(Value::Whole(value));
}
