//! What can be done with texts, in either language.

use super::Table;
use crate::machine::{Machine, Stop, Value};
use sa_mod_manager_byte_editing::values::parse_whole;
use std::cmp::Ordering;

pub(super) const PATTERNS: Table = &[
    ("std::string::length", length),
    ("std::string::at", at),
    ("std::string::substr", substr),
    ("std::string::contains", contains),
    ("std::string::starts_with", starts_with),
    ("std::string::ends_with", ends_with),
    ("std::string::to_upper", to_upper),
    ("std::string::to_lower", to_lower),
    ("std::string::parse_int", parse_int),
    ("std::string::parse_float", parse_float),
    ("std::string::to_string", to_string),
    ("std::string::replace", replace),
    ("std::string::reverse", reverse),
    ("std::ctype::isdigit", is_digit),
    ("std::ctype::isalpha", is_alpha),
    ("std::ctype::isalnum", is_alphanumeric),
    ("std::ctype::isspace", is_space),
    ("std::ctype::isprint", is_print),
    ("std::ctype::isgraph", |machine, given| return is_of(machine, given, |code| return (0x21..0x7F).contains(code))),
    ("std::ctype::isupper", is_upper),
    ("type::escape_bytes", escaped),
    ("std::ctype::islower", is_lower),
];

pub(super) const TEMPLATES: Table = &[
    ("Strlen", length),
    ("WStrlen", length),
    ("Strcmp", strcmp),
    ("WStrcmp", strcmp),
    ("Stricmp", stricmp),
    ("WStricmp", stricmp),
    ("Strncmp", strncmp),
    ("WStrncmp", strncmp),
    ("Strnicmp", strnicmp),
    ("WStrnicmp", strnicmp),
    ("Strstr", strstr),
    ("WStrstr", strstr),
    ("Strchr", strchr),
    ("WStrchr", strchr),
    ("SubStr", substr),
    ("WSubStr", substr),
    ("StrDel", str_del),
    ("WStrDel", str_del),
    ("ToUpper", to_upper),
    ("ToLower", to_lower),
    ("Atoi", atoi),
    ("Atof", parse_float),
    ("BinaryStrToInt", binary_to_int),
    ("IntToBinaryStr", int_to_binary),
    ("EnumToString", enum_to_string),
    ("StringToWString", to_string),
    ("WStringToString", to_string),
    ("StringToUTF8", to_string),
    ("Memcmp", memcmp),
];

/// Those that write into what they are given first.
pub(super) const WRITERS: Table = &[
    ("Strcat", strcat),
    ("WStrcat", strcat),
    ("Strcpy", strcpy),
    ("WStrcpy", strcpy),
    ("Strncpy", strcpy),
    ("WStrncpy", strcpy),
    ("Memcpy", memcpy),
    ("Memset", memset),
];

fn count(length: usize) -> Value
{
    return Value::Whole(i128::try_from(length).unwrap_or(i128::MAX));
}

fn position_of(text: &[u8], part: &[u8]) -> Option<usize>
{
    return if part.is_empty() { Some(0) } else { text.windows(part.len()).position(|window| return window == part) };
}

/// -1, 0 or 1, as C tells which of two texts comes first.
fn order(left: &[u8], right: &[u8]) -> Value
{
    return Value::Whole(match left.cmp(right)
    {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    });
}

fn length(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    // A text that a pattern writes has the zeros at its end too, as in `"NES\x1A\x00"`.
    if let (Value::Text(text), false) = (machine.given(given, 0)?, machine.is_template())
    {
        return Ok(count(text.len()));
    }
    return Ok(count(machine.given_text(given, 0)?.len()));
}

fn at(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    // A field of characters has as many as it takes room, with the zeros at its end.
    let text = match given.first()
    {
        Some(value) if matches!(machine.plain(value.clone())?, Value::Text(_)) => machine.raw_bytes(value)?,
        _ => machine.given_text(given, 0)?,
    };
    let index = machine.given_whole(given, 1)?;
    // A negative place counts from the end.
    let place = if index < 0 { i128::try_from(text.len()).unwrap_or_default().saturating_add(index) } else { index };
    let byte = usize::try_from(place).ok().and_then(|place| return text.get(place));
    return byte.map(|byte| return Value::Character(u32::from(*byte))).ok_or_else(|| return machine.fault(format!("the text has no character {index}; it has {}", text.len())));
}

fn substr(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let from = usize::try_from(machine.given_whole(given, 1)?).unwrap_or_default().min(text.len());
    let rest = text.get(from..).unwrap_or_default();
    let wanted = usize::try_from(machine.given_whole_or(given, 2, -1)?).unwrap_or(rest.len()).min(rest.len());
    return machine.made(rest.get(..wanted).unwrap_or_default());
}

fn str_del(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let from = usize::try_from(machine.given_whole(given, 1)?).unwrap_or_default().min(text.len());
    let length = usize::try_from(machine.given_whole(given, 2)?).unwrap_or_default();
    let behind = text.get(from.saturating_add(length)..).unwrap_or_default();
    return machine.made([text.get(..from).unwrap_or_default(), behind].concat());
}

fn contains(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, part] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    machine.pay_for(text.len())?;
    return Ok(Value::Flag(position_of(&text, &part).is_some()));
}

fn starts_with(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, part] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    return Ok(Value::Flag(text.starts_with(&part)));
}

fn ends_with(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, part] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    return Ok(Value::Flag(text.ends_with(&part)));
}

fn to_upper(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    return machine.made(text.to_ascii_uppercase());
}

fn to_lower(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    return machine.made(text.to_ascii_lowercase());
}

fn to_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    return machine.made(text);
}

fn parse_int(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let text = String::from_utf8_lossy(&text).trim().to_string();
    let base = machine.given_whole_or(given, 1, 10)?;
    let radix = u32::try_from(base).ok().filter(|radix| return (2..=36).contains(radix)).unwrap_or(10);
    let parsed = if base == 10 { parse_whole(&text).ok() } else { i128::from_str_radix(text.trim_start_matches("0x"), radix).ok() };
    return parsed.map(Value::Whole).ok_or_else(|| return machine.fault(format!("\"{text}\" is no whole number")));
}

fn parse_float(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    return Ok(Value::Real(String::from_utf8_lossy(&text).trim().parse().unwrap_or_default()));
}

/// The number that a text begins with, as C reads it: 0 when it is none.
fn atoi(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let text = String::from_utf8_lossy(&text).trim().to_string();
    let sign = usize::from(text.starts_with(['-', '+']));
    let end = text.char_indices().skip(sign).find(|(_, character)| return !character.is_ascii_digit()).map_or(text.len(), |(index, _)| return index);
    return Ok(Value::Whole(text.get(..end).and_then(|digits| return digits.trim_start_matches('+').parse().ok()).unwrap_or_default()));
}

fn binary_to_int(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    return Ok(Value::Whole(i128::from_str_radix(String::from_utf8_lossy(&text).trim(), 2).unwrap_or_default()));
}

fn int_to_binary(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_whole(given, 0)?;
    let digits = usize::try_from(machine.given_whole_or(given, 1, 0)?).unwrap_or_default().min(128);
    return machine.made(format!("{number:0>digits$b}"));
}

fn replace(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, from, to] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?, machine.given_text(given, 2)?];
    let mut made = Vec::with_capacity(text.len());
    let mut rest = text.as_slice();
    while let Some(index) = position_of(rest, &from).filter(|_| return !from.is_empty())
    {
        made.extend_from_slice(rest.get(..index).unwrap_or_default());
        made.extend_from_slice(&to);
        machine.pay_for(index.saturating_add(to.len()))?;
        if made.len() > crate::machine::MOST_LENGTH
        {
            return Err(machine.limit("the text that this makes is too long"));
        }
        rest = rest.get(index.saturating_add(from.len())..).unwrap_or_default();
    }
    made.extend_from_slice(rest);
    return machine.made(made);
}

fn reverse(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let mut text = machine.given_text(given, 0)?;
    text.reverse();
    return machine.made(text);
}

fn is_of(machine: &mut Machine<'_>, given: &[Value], fits: fn(&u8) -> bool) -> Result<Value, Stop>
{
    let code = machine.given(given, 0)?.whole().and_then(|code| return u8::try_from(code).ok());
    return Ok(Value::Flag(code.is_some_and(|code| return fits(&code))));
}

fn is_digit(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return is_of(machine, given, u8::is_ascii_digit);
}

fn is_alpha(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return is_of(machine, given, u8::is_ascii_alphabetic);
}

fn is_alphanumeric(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return is_of(machine, given, u8::is_ascii_alphanumeric);
}

fn is_space(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return is_of(machine, given, u8::is_ascii_whitespace);
}

fn is_print(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return is_of(machine, given, |code| return (0x20..0x7F).contains(code));
}

fn is_upper(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return is_of(machine, given, u8::is_ascii_uppercase);
}

fn is_lower(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return is_of(machine, given, u8::is_ascii_lowercase);
}

fn strcmp(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [left, right] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    return Ok(order(&left, &right));
}

fn stricmp(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [left, right] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    return Ok(order(&left.to_ascii_lowercase(), &right.to_ascii_lowercase()));
}

/// The beginnings of the first two texts, as long as the third value says.
fn beginnings(machine: &mut Machine<'_>, given: &[Value]) -> Result<[Vec<u8>; 2], Stop>
{
    let [mut left, mut right] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    let length = usize::try_from(machine.given_whole(given, 2)?).unwrap_or_default();
    left.truncate(length);
    right.truncate(length);
    return Ok([left, right]);
}

fn strncmp(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [left, right] = beginnings(machine, given)?;
    return Ok(order(&left, &right));
}

fn strnicmp(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [left, right] = beginnings(machine, given)?;
    return Ok(order(&left.to_ascii_lowercase(), &right.to_ascii_lowercase()));
}

fn strstr(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, part] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    machine.pay_for(text.len())?;
    return Ok(position_of(&text, &part).map_or(Value::Whole(-1), count));
}

fn strchr(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let wanted = machine.given(given, 1)?;
    let wanted = wanted.bytes().and_then(|bytes| return bytes.first().copied()).or_else(|| return wanted.whole().and_then(|code| return u8::try_from(code).ok()));
    return Ok(text.iter().position(|byte| return Some(*byte) == wanted).map_or(Value::Whole(-1), count));
}

fn enum_to_string(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let value = machine.given(given, 0)?;
    let is_named = match value
    {
        Value::Entry(id, number) => machine.enumeration(crate::syntax::TypeId(id))?.name_of(number).is_some(),
        _ => false,
    };
    let text = if is_named { machine.shown_plainly(&value) } else { String::new() };
    return machine.made(text);
}

fn memcmp(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let (Some(left), Some(right)) = (given.first(), given.get(1)) else
    {
        return Err(machine.fault("this function needs two rows of bytes and how many of them count"));
    };
    let [mut left, mut right] = [machine.raw_bytes(left)?, machine.raw_bytes(right)?];
    let length = usize::try_from(machine.given_whole(given, 2)?).unwrap_or_default();
    left.truncate(length);
    right.truncate(length);
    return Ok(order(&left, &right));
}

fn strcat(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, more] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    let length = text.len().saturating_add(more.len());
    machine.pay_for(length)?;
    return store_first(machine, given, [text, more].concat());
}

/// `Strcpy(to, from)`, and `Strncpy` with how much of it.
fn strcpy(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let mut text = machine.given_text(given, 1)?;
    text.truncate(usize::try_from(machine.given_whole_or(given, 2, -1)?).unwrap_or(usize::MAX));
    return store_first(machine, given, text);
}

fn store_first(machine: &mut Machine<'_>, given: &[Value], text: Vec<u8>) -> Result<Value, Stop>
{
    let made = machine.made(text)?;
    if let Some(into) = given.first()
    {
        machine.store_behind(into, made)?;
    }
    return Ok(Value::Nothing);
}

/// `Memcpy(to, from, count, to_at, from_at)`
fn memcpy(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let Some(from) = given.get(1) else
    {
        return Err(machine.fault("this function needs something to write into and something to read"));
    };
    let from = machine.raw_bytes(from)?;
    let start = usize::try_from(machine.given_whole_or(given, 4, 0)?).unwrap_or_default();
    let length = usize::try_from(machine.given_whole(given, 2)?).unwrap_or_default();
    let taken: Vec<u8> = from.into_iter().skip(start).take(length).collect();
    let at = usize::try_from(machine.given_whole_or(given, 3, 0)?).unwrap_or_default();
    return write_at(machine, given, at, &taken);
}

/// `Memset(to, byte, count)`
fn memset(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let byte = u8::try_from(machine.given_whole(given, 1)? & 0xFF).unwrap_or_default();
    let length = usize::try_from(machine.given_whole(given, 2)?).unwrap_or_default();
    machine.pay_for(length)?;
    return write_at(machine, given, 0, &vec![byte; length]);
}

/// Writes `bytes` over what the first value holds, from `at` on.
pub(super) fn write_at(machine: &mut Machine<'_>, given: &[Value], at: usize, bytes: &[u8]) -> Result<Value, Stop>
{
    let Some(into) = given.first() else
    {
        return Err(machine.fault("this function needs something to write into"));
    };
    let end = at.saturating_add(bytes.len());
    machine.pay_for(end)?;
    if let Value::Row(mut row) = machine.plain(into.clone())?
    {
        machine.pay_for(row.len().saturating_mul(size_of::<Value>()))?;
        for (own, byte) in std::rc::Rc::make_mut(&mut row).iter_mut().skip(at).zip(bytes)
        {
            *own = Value::Whole(i128::from(*byte));
        }
        machine.store_behind(into, Value::Row(row))?;
        return Ok(Value::Nothing);
    }
    let mut own = machine.raw_bytes(into)?;
    own.resize(own.len().max(end), 0);
    for (own, byte) in own.iter_mut().skip(at).zip(bytes)
    {
        *own = *byte;
    }
    return store_first(machine, given, own);
}

/// A text with `\x` and two digits for everything in it that cannot be shown.
fn escaped(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    machine.pay_for(text.len().saturating_mul(4))?;
    let shown = text.iter().map(|byte| {
        return match *byte
        {
            b'\\' => "\\\\".to_string(),
            0x20..0x7F => char::from(*byte).to_string(),
            byte => format!("\\x{byte:02X}"),
        };
    });
    return machine.made(shown.collect::<String>());
}
