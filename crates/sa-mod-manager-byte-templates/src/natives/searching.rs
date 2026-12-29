//! Searching the file and texts, in the templates of the 010 Editor.

use super::Table;
use crate::machine::{Machine, Stop, Value};
use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::search::{BytePattern, Expression, Match, Query, SearchOptions, find_all, find_next, find_previous};
use std::ops::Range;
use std::rc::Rc;

pub(super) const TEMPLATES: Table = &[("RegExMatch", matches_whole), ("RegExMatchW", matches_whole)];
/// The first two ask how wide the variable is that has what is looked for.
pub(super) const WRITERS: Table =
    &[("FindFirst", find_first), ("FindAll", find_every), ("RegExSearch", search_in_text), ("RegExSearchW", search_in_text)];

/// So many places are listed of what is found everywhere.
const MOST_FOUND: usize = 100_000;

/// What to look for, and what has to stand before it.
struct Wanted
{
    query: Query,
    before: Option<Expression>,
}

impl Wanted
{
    fn parse(text: &str, is_any_case: bool) -> Result<Self, String>
    {
        let text = in_our_way(text);
        // Nothing looks back here, so the one thing that is asked for it is looked at apart.
        let looked_back = text.strip_prefix("(?<=").and_then(|rest| {
            let end = end_of_group(rest)?;
            return Some((rest.get(..end)?, rest.get(end.saturating_add(1)..)?));
        });
        let (before, main) = looked_back.map_or((None, text.as_str()), |(before, main)| return (Some(before), main));
        return Ok(Self {
            query: Query::Expression(Expression::parse(main, is_any_case)?),
            before: before.map(|before| return Expression::parse(&format!("(?:{before})$"), is_any_case)).transpose()?,
        });
    }

    /// Whether the bytes before a match are the ones that have to be there.
    fn fits(&self, machine: &mut Machine<'_>, found: Match) -> bool
    {
        let Some(before) = &self.before else
        {
            return true;
        };
        let from = found.at.saturating_sub(16);
        let bytes = machine.reader.bytes(from, usize::try_from(found.at.saturating_sub(from)).unwrap_or_default()).unwrap_or_default();
        return before.first_in(&bytes, 0).is_some();
    }
}

/// `\000` is a byte in octal and `\h` a digit in hex to the 010 Editor.
fn in_our_way(text: &str) -> String
{
    let mut made = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('\\')
    {
        let (before, escaped) = rest.split_at(at);
        made.push_str(before);
        let octal = escaped.get(1..4).filter(|digits| return digits.bytes().all(|digit| return matches!(digit, b'0'..=b'7'))).and_then(|digits| return u8::from_str_radix(digits, 8).ok());
        let length = if let Some(byte) = octal
        {
            made.extend(["\\x".to_string(), format!("{byte:02X}")]);
            4
        }
        else if escaped.starts_with("\\h")
        {
            made.push_str("[0-9A-Fa-f]");
            2
        }
        else
        {
            let length = 1_usize.saturating_add(escaped.chars().nth(1).map_or(0, char::len_utf8));
            made.push_str(escaped.get(..length).unwrap_or_default());
            length
        };
        rest = escaped.get(length..).unwrap_or_default();
    }
    made.push_str(rest);
    return made;
}

/// Where the bracket closes that was opened before `text`.
fn end_of_group(text: &str) -> Option<usize>
{
    let (mut open, mut is_in_set, mut is_escaped) = (1_usize, false, false);
    for (index, character) in text.char_indices()
    {
        match character
        {
            _ if is_escaped => {}
            '[' => is_in_set = true,
            ']' => is_in_set = false,
            '(' if !is_in_set => open = open.saturating_add(1),
            ')' if !is_in_set => open = open.saturating_sub(1),
            _ => {}
        }
        is_escaped = character == '\\' && !is_escaped;
        if open == 0
        {
            return Some(index);
        }
    }
    return None;
}

/// What `(data, matches_case, whole_word, method, ...)` asks for. `None` is found nowhere.
fn wanted_of(machine: &mut Machine<'_>, given: &[Value]) -> Result<Option<Wanted>, Stop>
{
    let bytes = machine.given_bytes(given, 0)?;
    let is_any_case = machine.given_whole_or(given, 1, 1)? == 0;
    let method = machine.given_whole_or(given, 3, 0)?;
    if bytes.is_empty()
    {
        return Ok(None);
    }
    let made = match method
    {
        // `*` stands for anything and `?` for one byte.
        1 => {
            let most = machine.given_whole_or(given, 8, 24)?.clamp(0, 1000);
            let escaped = |byte: &u8| return match byte
            {
                b'*' => format!(".{{0,{most}}}?"),
                b'?' => ".".to_string(),
                other => format!("\\x{other:02X}"),
            };
            Wanted::parse(&bytes.iter().map(escaped).collect::<String>(), is_any_case)
        }
        2 => Wanted::parse(&String::from_utf8_lossy(&bytes), is_any_case),
        _ => Ok(Wanted { query: Query::Pattern(if is_any_case { BytePattern::in_any_case(&bytes) } else { BytePattern::exact(&bytes) }), before: None }),
    };
    return made.map(Some).map_err(|message| return machine.fault(message));
}

/// The stretch that the values from `index` on name: where it begins and how long it is.
fn stretch_of(machine: &mut Machine<'_>, given: &[Value], index: usize) -> Result<std::ops::Range<u64>, Stop>
{
    let start = if given.len() > index { machine.given_place(given, index)? } else { 0 };
    let size = u64::try_from(machine.given_whole_or(given, index.saturating_add(1), 0)?).unwrap_or_default();
    let end = if size == 0 { machine.end() } else { start.saturating_add(size).min(machine.end()) };
    machine.pay_for_reading(end.saturating_sub(start))?;
    return Ok(start..end);
}

/// `FindFirst(what, matches_case, whole_word, method, tolerance, forward, start, size)`
fn find_first(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let Some(wanted) = wanted_of(machine, given)? else
    {
        return Ok(Value::Whole(-1));
    };
    let goes_forward = machine.given_whole_or(given, 5, 1)? != 0;
    let range = stretch_of(machine, given, 6)?;
    let mut from = if goes_forward { range.start } else { range.end };
    loop
    {
        machine.take_steps(1)?;
        let source = machine.reader.source();
        let found = if goes_forward { find_next(source, from, &wanted.query) } else { find_previous(source, from, &wanted.query) };
        let found = found.filter(|found| return found.at >= range.start && found.at.saturating_add(u64::try_from(found.length).unwrap_or(u64::MAX)) <= range.end);
        let Some(found) = found else
        {
            return Ok(Value::Whole(-1));
        };
        if wanted.fits(machine, found)
        {
            return Ok(Value::Whole(machine.address(found.at)));
        }
        machine.pay_for_reading(range.end.saturating_sub(range.start))?;
        from = if goes_forward { found.at.saturating_add(1) } else { found.at };
    }
}

/// Everything that `FindAll` finds when it is given this.
fn found_by(machine: &mut Machine<'_>, given: &[Value]) -> Result<Vec<Match>, Stop>
{
    let wanted = wanted_of(machine, given)?;
    let range = stretch_of(machine, given, 6)?;
    let mut found = Vec::new();
    if let Some(wanted) = wanted
    {
        let options = SearchOptions { limit: MOST_FOUND, ..SearchOptions::default() };
        found = find_all(machine.reader.source(), range, &wanted.query, options);
        found.retain(|found| return wanted.fits(machine, *found));
    }
    return Ok(found);
}

/// The same as the stretches of the file.
pub(super) fn places_of(machine: &mut Machine<'_>, given: &[Value]) -> Result<Vec<Range<u64>>, Stop>
{
    let found = found_by(machine, given)?;
    return Ok(found.iter().map(|found| return found.at..found.at.saturating_add(u64::try_from(found.length).unwrap_or(u64::MAX))).collect());
}

/// `FindAll(what, matches_case, whole_word, method, tolerance, forward, start, size)`: how
/// often it is there, and where and how long each of them is.
fn find_every(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let found = found_by(machine, given)?;
    machine.pay_for(found.len().saturating_mul(size_of::<Value>()).saturating_mul(2))?;
    let start = found.iter().map(|found| return Value::Whole(machine.address(found.at))).collect();
    let size = found.iter().map(|found| return Value::of_length(u64::try_from(found.length).unwrap_or(u64::MAX))).collect();
    let count = Value::of_length(u64::try_from(found.len()).unwrap_or(u64::MAX));
    return machine.made_group(vec![("count", count), ("start", Value::Row(Rc::new(start))), ("size", Value::Row(Rc::new(size)))]);
}

/// Where an expression matches in a text for the first time.
fn matched(machine: &mut Machine<'_>, given: &[Value], from: usize) -> Result<Option<(std::ops::Range<usize>, usize)>, Stop>
{
    let [text, expression] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    machine.pay_for(text.len().saturating_mul(4))?;
    let expression = Expression::parse(&in_our_way(&String::from_utf8_lossy(&expression)), false).map_err(|message| return machine.fault(message))?;
    return Ok(expression.first_in(&text, from).map(|found| return (found, text.len())));
}

fn matches_whole(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let found = matched(machine, given, 0)?;
    return Ok(Value::Flag(found.is_some_and(|(found, length)| return found == (0..length))));
}

/// `RegExSearch(text, expression, size_of_match, start)`
fn search_in_text(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let from = usize::try_from(machine.given_whole_or(given, 3, 0)?).unwrap_or_default();
    let found = matched(machine, given, from)?.map(|(found, _)| return found);
    if let Some(into) = given.get(2)
    {
        let length = found.as_ref().map_or(0, ExactSizeIterator::len);
        machine.store_given(into, Value::of_length(u64::try_from(length).unwrap_or(u64::MAX)))?;
    }
    return Ok(found.map_or(Value::Whole(-1), |found| return Value::of_length(u64::try_from(found.start).unwrap_or(u64::MAX))));
}

