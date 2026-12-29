//! Texts with `{}` in them, and saying something to whoever runs the pattern.

use super::Table;
use super::layout::{Align, Layout};
use crate::machine::{Machine, Stop, Value};
use crate::outcome::Level;
use std::iter::Peekable;
use std::str::Chars;

pub(super) const PATTERNS: Table = &[
    ("std::print", print),
    ("std::format", format),
    ("std::error", error),
    ("std::warning", warning),
    ("std::assert", assert),
    ("std::assert_warn", assert_warn),
    ("std::sys::assert", assert),
    ("std::sys::error", error),
    ("std::sys::warning", warning),
];

/// `{0:#06x}` between its brackets.
#[derive(Debug, Default)]
struct Slot
{
    /// Which value goes here, when it is said.
    index: Option<usize>,
    layout: Layout,
    /// Whether the next value is the width, as in `{:0{}X}`.
    is_width_given: bool,
}

fn digits(characters: &mut Peekable<Chars<'_>>) -> Option<usize>
{
    let mut number: Option<usize> = None;
    while let Some(digit) = characters.peek().and_then(|character| return character.to_digit(10))
    {
        let digit = usize::try_from(digit).unwrap_or_default();
        number = Some(number.unwrap_or_default().saturating_mul(10).saturating_add(digit));
        characters.next();
    }
    return number;
}

fn align_of(character: char) -> Option<Align>
{
    return match character
    {
        '<' => Some(Align::Left),
        '^' => Some(Align::Middle),
        '>' => Some(Align::Right),
        _ => None,
    };
}

/// Reads up to the `}`. `None` when it is not written the way it has to be.
fn slot(characters: &mut Peekable<Chars<'_>>) -> Option<Slot>
{
    let mut slot = Slot { index: digits(characters), ..Slot::default() };
    match characters.next()?
    {
        '}' => return Some(slot),
        ':' => {}
        _ => return None,
    }
    let layout = &mut slot.layout;
    let mut ahead = characters.clone();
    if let (Some(fill), Some(align)) = (ahead.next(), ahead.next().and_then(align_of))
    {
        layout.fill = fill;
        layout.align = Some(align);
        characters.next();
        characters.next();
    }
    else if let Some(align) = characters.peek().copied().and_then(align_of)
    {
        layout.align = Some(align);
        characters.next();
    }
    if let Some(sign) = characters.next_if(|character| return matches!(character, '+' | '-' | ' '))
    {
        layout.sign = Some(sign).filter(|sign| return *sign != '-');
    }
    layout.is_prefixed = characters.next_if_eq(&'#').is_some();
    layout.is_filled_with_zeros = characters.next_if_eq(&'0').is_some();
    layout.width = digits(characters).unwrap_or_default();
    if characters.next_if_eq(&'{').is_some()
    {
        slot.is_width_given = characters.next()? == '}';
    }
    let layout = &mut slot.layout;
    if characters.next_if_eq(&'.').is_some()
    {
        layout.precision = Some(digits(characters)?);
    }
    if let Some(letter) = characters.next_if(|character| return character.is_ascii_alphabetic())
    {
        layout.letter = letter;
    }
    return (characters.next()? == '}').then_some(slot);
}

/// `given[0]` with the values behind it in the places of its `{}`.
pub(super) fn formatted(machine: &mut Machine<'_>, given: &[Value]) -> Result<String, Stop>
{
    let pattern = machine.given_text(given, 0)?;
    let pattern = String::from_utf8_lossy(&pattern).into_owned();
    let mut text = String::new();
    let mut characters = pattern.chars().peekable();
    let mut next = 0_usize;
    while let Some(character) = characters.next()
    {
        if matches!(character, '{' | '}') && characters.next_if_eq(&character).is_some()
        {
            text.push(character);
            continue;
        }
        if character != '{'
        {
            text.push(character);
            continue;
        }
        let Some(mut slot) = slot(&mut characters) else
        {
            return Err(machine.fault(format!("a `{{}}` in \"{pattern}\" is not written the way it has to be")));
        };
        let index = slot.index.unwrap_or(next);
        next = index.saturating_add(1);
        let Some(value) = given.get(index.saturating_add(1)) else
        {
            return Err(machine.fault(format!("\"{pattern}\" asks for more values than it is given")));
        };
        if slot.is_width_given
        {
            next = next.saturating_add(1);
            slot.layout.width = usize::try_from(machine.given_whole(given, next)?).unwrap_or_default();
        }
        text.push_str(&laid_out(machine, value, &slot.layout)?);
        machine.pay_for(text.len() / 8)?;
    }
    return Ok(text);
}

fn laid_out(machine: &mut Machine<'_>, value: &Value, layout: &Layout) -> Result<String, Stop>
{
    let asks_for_number = matches!(layout.letter, 'x' | 'X' | 'o' | 'b' | 'B' | 'd' | 'p');
    let plain = machine.plain(value.clone())?;
    return Ok(match &plain
    {
        Value::Whole(_) if layout.letter == 'c' => layout.text(&machine.shown_plainly(&Value::Character(plain.whole().and_then(|code| return u32::try_from(code).ok()).unwrap_or_default()))),
        Value::Whole(number) if !matches!(value, Value::Field(node) if machine.has_own_text(*node)) || asks_for_number => layout.whole(*number),
        Value::Real(number) => layout.real(*number),
        Value::Entry(_, number) if asks_for_number => layout.whole(*number),
        Value::Flag(_) | Value::Character(_) if asks_for_number => layout.whole(plain.whole().unwrap_or_default()),
        _ => layout.text(&machine.shown_plainly(value)),
    });
}

fn format(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = formatted(machine, given)?;
    return machine.made(text);
}

fn print(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = formatted(machine, given)?;
    machine.say(Level::Note, text);
    return Ok(Value::Nothing);
}

fn warning(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    machine.say(Level::Warning, String::from_utf8_lossy(&text));
    return Ok(Value::Nothing);
}

fn error(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    return Err(machine.fault(String::from_utf8_lossy(&text)));
}

fn assert(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let holds = machine.given(given, 0)?.is_true();
    // Nothing is in the file while only the size of a type is worked out.
    if holds || machine.is_detached()
    {
        return Ok(Value::Nothing);
    }
    let text = if given.len() > 1 { machine.given_text(given, 1)? } else { b"something the template relies on does not hold".to_vec() };
    return Err(machine.fault(String::from_utf8_lossy(&text)));
}

fn assert_warn(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    if !machine.given(given, 0)?.is_true()
    {
        let text = if given.len() > 1 { machine.given_text(given, 1)? } else { Vec::new() };
        machine.say(Level::Warning, String::from_utf8_lossy(&text));
    }
    return Ok(Value::Nothing);
}
