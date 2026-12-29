//! Turning values into bytes and back, and asking what a character is.

use super::Table;
use super::texts::write_at;
use crate::machine::{Machine, Stop, Value, encode, turned};
use crate::syntax::Scalar;

pub(super) const TEMPLATES: Table = &[
    ("ConvertBytesToDouble", |machine, given| return from_bytes(machine, given, 8)),
    ("ConvertBytesToFloat", |machine, given| return from_bytes(machine, given, 4)),
    ("ConvertBytesToHFloat", |machine, given| return from_bytes(machine, given, 2)),
    ("IsCharAlpha", |machine, given| return is_of(machine, given, |character| return character.is_alphabetic())),
    ("IsCharAlphaW", |machine, given| return is_of(machine, given, |character| return character.is_alphabetic())),
    ("IsCharNum", |machine, given| return is_of(machine, given, |character| return character.is_ascii_digit())),
    ("IsCharNumW", |machine, given| return is_of(machine, given, |character| return character.is_ascii_digit())),
    ("IsCharAlphaNum", |machine, given| return is_of(machine, given, |character| return character.is_alphanumeric())),
    ("IsCharAlphaNumW", |machine, given| return is_of(machine, given, |character| return character.is_alphanumeric())),
    ("IsCharWhitespace", |machine, given| return is_of(machine, given, |character| return character.is_whitespace())),
    ("IsCharWhitespaceW", |machine, given| return is_of(machine, given, |character| return character.is_whitespace())),
    ("IsCharSymbol", |machine, given| return is_of(machine, given, |character| return character.is_ascii_punctuation())),
    ("IsCharSymbolW", |machine, given| return is_of(machine, given, |character| return character.is_ascii_punctuation())),
];
/// These ask how wide the variable is that they are given.
pub(super) const WRITERS: Table = &[("ConvertDataToBytes", to_bytes), ("SwapBytes", swap_bytes)];

fn swap_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let scalar = given.first().and_then(|value| return machine.scalar_of_value(value)).unwrap_or(Scalar::unsigned(4));
    let value = machine.given(given, 0)?;
    return Ok(turned(&value, scalar));
}

/// `ConvertDataToBytes(value, bytes)`, in the order of now, as if the value stood in the file.
fn to_bytes(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let Some(first) = given.first() else
    {
        return Err(machine.fault("this function has to be given a value and something to write into"));
    };
    let bytes = match machine.scalar_of_value(first)
    {
        Some(scalar) => {
            let value = machine.given(given, 0)?;
            encode(&value, scalar, machine.endian)
        }
        None => match machine.given(given, 0)?
        {
            value @ Value::Real(_) => encode(&value, Scalar::Real { bytes: 8 }, machine.endian),
            value @ (Value::Whole(_) | Value::Entry(..)) => encode(&value, Scalar::signed(4), machine.endian),
            _ => machine.raw_bytes(first)?,
        },
    };
    write_at(machine, given.get(1..).unwrap_or_default(), 0, &bytes)?;
    return Ok(Value::of_length(u64::try_from(bytes.len()).unwrap_or(u64::MAX)));
}

fn from_bytes(machine: &mut Machine<'_>, given: &[Value], width: u8) -> Result<Value, Stop>
{
    let bytes = given.first().map(|value| return machine.raw_bytes(value)).transpose()?.unwrap_or_default();
    let Some(bytes) = bytes.get(..usize::from(width)) else
    {
        return Err(machine.fault(format!("this function has to be given {width} bytes")));
    };
    return Ok(crate::machine::decode(bytes, Scalar::Real { bytes: width }, machine.endian));
}

fn is_of(machine: &mut Machine<'_>, given: &[Value], fits: fn(char) -> bool) -> Result<Value, Stop>
{
    let value = machine.given(given, 0)?;
    let code = match &value
    {
        Value::Text(text) => text.first().map(|byte| return u32::from(*byte)),
        other => other.whole().and_then(|code| return u32::try_from(code).ok()),
    };
    return Ok(Value::Flag(code.and_then(char::from_u32).is_some_and(fits)));
}

