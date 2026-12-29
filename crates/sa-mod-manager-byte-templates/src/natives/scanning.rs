//! `SScanf`, which takes a text apart the way C does.

use super::Table;
use crate::machine::{Machine, Stop, Value};

pub(super) const WRITERS: Table = &[("SScanf", scan), ("SScan", scan)];

/// What a `%` asks for.
struct Wanted
{
    letter: u8,
    /// The bytes that `%[a-z]` allows, or the others when it begins with `^`.
    set: Vec<u8>,
    most: usize,
    is_kept: bool,
}

/// The rest of a text, from which piece after piece is taken.
struct Rest<'t>(&'t [u8]);

impl<'t> Rest<'t>
{
    fn skip_blank(&mut self)
    {
        self.0 = self.0.trim_ascii_start();
    }

    /// As many bytes as fit, at least one and at most `most`.
    fn take_while(&mut self, most: usize, fits: impl Fn(usize, u8) -> bool) -> Option<&'t [u8]>
    {
        let count = self.0.iter().take(most).enumerate().take_while(|(index, byte)| return fits(*index, **byte)).count();
        let (taken, rest) = self.0.split_at_checked(count).filter(|(taken, _)| return !taken.is_empty())?;
        self.0 = rest;
        return Some(taken);
    }

    fn take(&mut self, expected: u8) -> bool
    {
        if self.0.first() != Some(&expected)
        {
            return false;
        }
        self.0 = self.0.get(1..).unwrap_or_default();
        return true;
    }

    fn whole(&mut self, wanted: &Wanted) -> Option<Value>
    {
        self.skip_blank();
        let is_hex = |rest: &[u8]| return rest.starts_with(b"0x") || rest.starts_with(b"0X");
        let radix = match wanted.letter
        {
            b'x' | b'X' | b'p' => 16,
            b'o' => 8,
            b'i' if is_hex(self.0) => 16,
            _ => 10,
        };
        let is_negative = self.0.first() == Some(&b'-');
        if is_negative || self.0.first() == Some(&b'+')
        {
            self.0 = self.0.get(1..).unwrap_or_default();
        }
        if radix == 16 && is_hex(self.0)
        {
            self.0 = self.0.get(2..).unwrap_or_default();
        }
        let digits = self.take_while(wanted.most, |_, byte| return char::from(byte).is_digit(radix))?;
        let number = i128::from_str_radix(std::str::from_utf8(digits).ok()?, radix).ok()?;
        return Some(Value::Whole(if is_negative { number.saturating_neg() } else { number }));
    }

    fn real(&mut self, wanted: &Wanted) -> Option<Value>
    {
        self.skip_blank();
        let belongs = |byte: u8| return byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+' | b'e' | b'E');
        let longest = self.0.iter().take(wanted.most).take_while(|byte| return belongs(**byte)).count();
        // `1.5-2` is `1.5` and something else.
        let (count, number) = (1..=longest).rev().find_map(|count| {
            let text = std::str::from_utf8(self.0.get(..count)?).ok()?;
            return text.parse::<f64>().ok().map(|number| return (count, number));
        })?;
        self.0 = self.0.get(count..).unwrap_or_default();
        return Some(Value::Real(number));
    }
}

/// Reads what stands behind a `%`, and leaves `pattern` behind it.
fn wanted_next(pattern: &mut Rest<'_>) -> Option<Wanted>
{
    let is_kept = !pattern.take(b'*');
    let width = pattern.take_while(9, |_, byte| return byte.is_ascii_digit());
    let most = width.and_then(|digits| return std::str::from_utf8(digits).ok()?.parse().ok()).unwrap_or(usize::MAX);
    // How wide a number is, the variable that it is put into says as well.
    pattern.take_while(3, |_, byte| return matches!(byte, b'l' | b'L' | b'h' | b'q' | b'j' | b'z'));
    let letter = *pattern.take_while(1, |_, _| return true)?.first()?;
    // A `]` that comes first belongs to the set.
    let set = if letter == b'[' { pattern.take_while(256, |index, byte| return byte != b']' || index == 0) } else { None };
    if letter == b'['
    {
        pattern.take(b']');
    }
    return Some(Wanted { letter, set: set.unwrap_or_default().to_vec(), most, is_kept });
}

/// Whether `%[a-z_]` allows a byte.
fn is_in_set(set: &[u8], byte: u8) -> bool
{
    let (is_other, set) = set.strip_prefix(b"^").map_or((false, set), |set| return (true, set));
    let mut index = 0_usize;
    let mut is_there = false;
    while let Some(from) = set.get(index)
    {
        let to = set.get(index.saturating_add(2)).filter(|_| return set.get(index.saturating_add(1)) == Some(&b'-'));
        is_there |= (*from..=*to.unwrap_or(from)).contains(&byte);
        index = index.saturating_add(if to.is_some() { 3 } else { 1 });
    }
    return is_there != is_other;
}

fn value_next(text: &mut Rest<'_>, wanted: &Wanted) -> Option<Value>
{
    return match wanted.letter
    {
        b'd' | b'i' | b'u' | b'x' | b'X' | b'o' | b'p' => text.whole(wanted),
        b'f' | b'e' | b'g' | b'E' | b'G' | b'a' => text.real(wanted),
        b's' => {
            text.skip_blank();
            text.take_while(wanted.most, |_, byte| return !byte.is_ascii_whitespace()).map(Value::text)
        }
        b'[' => text.take_while(wanted.most, |_, byte| return is_in_set(&wanted.set, byte)).map(Value::text),
        b'c' => {
            let most = if wanted.most == usize::MAX { 1 } else { wanted.most };
            let taken = text.take_while(most, |_, _| return true)?;
            Some(if let [one] = taken { Value::Character(u32::from(*one)) } else { Value::text(taken) })
        }
        _ => None,
    };
}

/// `SScanf(text, "%d %s", number, word)`: how many of them were there.
fn scan(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, pattern] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    machine.pay_for(text.len().saturating_add(pattern.len()))?;
    let (mut text, mut pattern) = (Rest(&text), Rest(&pattern));
    let begun = text.0.len();
    let mut into = given.iter().skip(2);
    let mut found = 0_u64;
    while let Some(first) = pattern.0.first().copied()
    {
        if first.is_ascii_whitespace()
        {
            pattern.skip_blank();
            text.skip_blank();
            continue;
        }
        pattern.take(first);
        if first != b'%' || pattern.0.first() == Some(&b'%')
        {
            if first == b'%'
            {
                pattern.take(b'%');
                text.skip_blank();
            }
            if !text.take(first)
            {
                break;
            }
            continue;
        }
        let Some(wanted) = wanted_next(&mut pattern) else
        {
            break;
        };
        if wanted.letter == b'n'
        {
            if let Some(into) = into.next()
            {
                machine.store_given(into, Value::of_length(u64::try_from(begun.saturating_sub(text.0.len())).unwrap_or_default()))?;
            }
            continue;
        }
        let Some(value) = value_next(&mut text, &wanted) else
        {
            break;
        };
        if !wanted.is_kept
        {
            continue;
        }
        let Some(into) = into.next() else
        {
            break;
        };
        machine.store_given(into, value)?;
        found = found.saturating_add(1);
    }
    return Ok(Value::of_length(found));
}
