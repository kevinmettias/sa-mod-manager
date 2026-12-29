//! `Printf` and its like, with the `%` of C.

use super::Table;
use super::layout::{Align, Layout};
use crate::machine::{Machine, Stop, Value};
use crate::outcome::Level;

pub(super) const TEMPLATES: Table = &[
    ("Printf", printf),
    ("Str", str),
    ("WStr", str),
    ("Warning", warning),
    ("Assert", assert),
    ("Exit", exit),
    ("Terminate", exit),
    ("StatusMessage", printf),
    ("OutputMessage", printf),
];
pub(super) const WRITERS: Table = &[("SPrintf", sprintf), ("SWPrintf", sprintf)];

/// `given[0]` with the values behind it in the places of its `%`.
pub(super) fn printed(machine: &mut Machine<'_>, given: &[Value]) -> Result<String, Stop>
{
    let pattern = machine.given_text(given, 0)?;
    let pattern = String::from_utf8_lossy(&pattern).into_owned();
    let mut text = String::new();
    let mut characters = pattern.chars().peekable();
    let mut next = 1_usize;
    while let Some(character) = characters.next()
    {
        if character != '%'
        {
            text.push(character);
            continue;
        }
        let mut layout = Layout::default();
        let mut is_long = false;
        let mut after_point = false;
        let letter = loop
        {
            let Some(own) = characters.next() else
            {
                return Ok(text);
            };
            match own
            {
                '-' => layout.align = Some(Align::Left),
                '+' | ' ' => layout.sign = Some(own),
                '#' => layout.is_prefixed = true,
                '0' if layout.width == 0 && !after_point => layout.is_filled_with_zeros = true,
                '.' => {
                    after_point = true;
                    layout.precision = Some(0);
                }
                '0'..='9' | '*' => {
                    let digit = own.to_digit(10).and_then(|digit| return usize::try_from(digit).ok());
                    let before = if after_point { layout.precision.unwrap_or_default() } else { layout.width };
                    let number = if let Some(digit) = digit
                    {
                        before.saturating_mul(10).saturating_add(digit)
                    }
                    else
                    {
                        let asked = machine.given_whole(given, next)?;
                        next = next.saturating_add(1);
                        usize::try_from(asked).unwrap_or_default()
                    };
                    if after_point
                    {
                        layout.precision = Some(number);
                    }
                    else
                    {
                        layout.width = number;
                    }
                }
                'l' | 'L' | 'I' | 'q' => is_long = true,
                'h' | 'w' | 'z' | 'j' | 't' => {}
                letter => break letter,
            }
        };
        if letter == '%'
        {
            text.push('%');
            continue;
        }
        layout.letter = letter;
        if matches!(letter, 's' | 'S' | 'c' | 'C')
        {
            layout.align = layout.align.or(Some(Align::Right));
        }
        let value = machine.given(given, next)?;
        next = next.saturating_add(1);
        text.push_str(&laid_out(machine, &value, &layout, is_long));
        machine.pay_for(text.len() / 8)?;
    }
    return Ok(text);
}

fn laid_out(machine: &mut Machine<'_>, value: &Value, layout: &Layout, is_long: bool) -> String
{
    return match layout.letter
    {
        's' | 'S' => layout.text(&machine.shown_plainly(value)),
        'c' | 'C' => {
            let code = value.whole().and_then(|code| return u32::try_from(code & 0xFFFF).ok()).unwrap_or_default();
            layout.text(&machine.shown_plainly(&Value::Character(code)))
        }
        'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A' => layout.real(value.real().unwrap_or_default()),
        'x' | 'X' | 'o' | 'u' | 'b' | 'p' => {
            // Without a sign a negative number is what its bits say.
            let number = value.whole().unwrap_or_default();
            let is_wide = is_long || i32::try_from(number).is_err();
            let mask = if is_wide { i128::from(u64::MAX) } else { i128::from(u32::MAX) };
            layout.whole(if number < 0 { number & mask } else { number })
        }
        _ => match value
        {
            Value::Text(_) => layout.text(&machine.shown_plainly(value)),
            _ => layout.whole(value.whole().unwrap_or_default()),
        },
    };
}

fn printf(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = printed(machine, given)?;
    machine.write(&text);
    return Ok(Value::Whole(0));
}

fn str(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = printed(machine, given)?;
    return machine.made(text);
}

fn sprintf(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let (Some(into), Some(rest)) = (given.first(), given.get(1..)) else
    {
        return Err(machine.fault("this function needs something to write into, and a text"));
    };
    let text = printed(machine, rest)?;
    let length = Value::of_length(u64::try_from(text.len()).unwrap_or(u64::MAX));
    let made = machine.made(text)?;
    machine.store_behind(into, made)?;
    return Ok(length);
}

fn warning(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = printed(machine, given)?;
    machine.say(Level::Warning, text);
    return Ok(Value::Whole(0));
}

fn assert(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    if machine.given(given, 0)?.is_true()
    {
        return Ok(Value::Whole(0));
    }
    let text = if given.len() > 1 { machine.given_text(given, 1)? } else { b"something the template relies on does not hold".to_vec() };
    return Err(machine.fault(String::from_utf8_lossy(&text)));
}

fn exit(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Err(Stop::Done);
}
