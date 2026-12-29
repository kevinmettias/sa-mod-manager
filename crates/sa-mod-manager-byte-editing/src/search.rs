//! Finding bytes: a pattern that may leave bytes or halves of bytes open, a text in any
//! case, every number between two others, or a regular expression.

mod expression;
mod pattern;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::expression::Expression;
pub use self::pattern::BytePattern;

use crate::source::ByteSource;
use crate::values::{Endian, NumberKind, TextKind, ValueKind};
use std::ops::Range;

/// Looked through at once.
const WINDOW: usize = 1 << 20;

/// What is looked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Query
{
    Pattern(BytePattern),
    /// Every number of this kind from `least` to `most`.
    Between { kind: NumberKind, endian: Endian, least: f64, most: f64 },
    /// Its matches are as long as they happen to be.
    Expression(Expression),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match
{
    pub at: u64,
    pub length: usize,
}

impl Query
{
    /// A value as `parse_typed` gives it. A number may be a range, `1.5..2`.
    ///
    /// # Errors
    /// When the value is none of its kind.
    pub fn of(kind: ValueKind, text: &str) -> Result<Self, String>
    {
        if let (ValueKind::Number(number, endian), Some((least, most))) = (kind, text.split_once(".."))
        {
            let [least, most] = [number.parse(least)?.as_f64(), number.parse(most)?.as_f64()];
            return Ok(Self::Between { kind: number, endian, least, most });
        }
        let pattern = match kind
        {
            ValueKind::Bytes => BytePattern::parse(text)?,
            _ => BytePattern::exact(&kind.encode(text)?),
        };
        if pattern.length() == 0
        {
            return Err("there is nothing to look for".to_string());
        }
        return Ok(Self::Pattern(pattern));
    }

    /// A text, whether its letters are large or small.
    ///
    /// # Errors
    /// When the text cannot be written this way, or is empty.
    pub fn text_in_any_case(kind: TextKind, text: &str) -> Result<Self, String>
    {
        if text.is_empty()
        {
            return Err("there is nothing to look for".to_string());
        }
        return Ok(Self::Pattern(BytePattern::in_any_case(&kind.encode(text)?)));
    }

    /// How long a match is, and for an expression how long it can be at the most.
    #[must_use]
    pub fn length(&self) -> usize
    {
        return match self
        {
            Self::Pattern(pattern) => pattern.length(),
            Self::Between { kind, .. } => kind.length(),
            Self::Expression(_) => Expression::LONGEST,
        };
    }

    /// Where this stands in `bytes` for the first time, from `from` on.
    #[must_use]
    pub fn first_in(&self, bytes: &[u8], from: usize) -> Option<usize>
    {
        return match self
        {
            Self::Pattern(pattern) => pattern.first_in(bytes, from),
            Self::Between { kind, endian, least, most } => {
                let rest = bytes.get(from..)?;
                let found = rest.windows(kind.length()).position(|window| {
                    let number = kind.decode(window, *endian).map(|number| return number.as_f64());
                    return number.is_some_and(|number| return (*least..=*most).contains(&number));
                });
                found.map(|index| return index.saturating_add(from))
            }
            Self::Expression(expression) => expression.first_in(bytes, from).map(|found| return found.start),
        };
    }

    /// As [`Query::first_in`], with how long the match is.
    fn next_in(&self, bytes: &[u8], from: usize) -> Option<(usize, usize)>
    {
        return match self
        {
            Self::Expression(expression) => expression.first_in(bytes, from).map(|found| return (found.start, found.len())),
            _ => self.first_in(bytes, from).map(|index| return (index, self.length())),
        };
    }
}

/// Which matches are wanted.
#[derive(Clone, Copy, Debug)]
pub struct SearchOptions
{
    /// Stop after this many.
    pub limit: usize,
    /// Only at places that are a multiple of this.
    pub alignment: u64,
    /// Whether a match may begin inside of the one before it.
    pub may_overlap: bool,
}

impl Default for SearchOptions
{
    fn default() -> Self
    {
        return Self { limit: usize::MAX, alignment: 1, may_overlap: true };
    }
}

/// Every place in `range` where `query` stands, in ascending order.
#[must_use]
pub fn find_all(source: &dyn ByteSource, range: Range<u64>, query: &Query, options: SearchOptions) -> Vec<Match>
{
    let mut found = Vec::new();
    let length = query.length();
    let mut at = range.start;
    let end = range.end.min(source.end());
    while at < end && found.len() < options.limit && length > 0
    {
        let window = window_at(source, at, end);
        let is_last = at.saturating_add(wide(window.len())) >= end;
        // The last bytes may be the beginning of a match, unless the last one has them already.
        let kept = window.len().saturating_sub(length.saturating_sub(1));
        // What an expression finds there could go on behind the window.
        let is_cut = |index: usize| return !is_last && index >= kept && matches!(query, Query::Expression(_));
        let mut from = 0;
        while let Some((index, length)) = query.next_in(&window, from).filter(|(index, _)| return !is_cut(*index))
        {
            let place = at.saturating_add(wide(index));
            let is_wanted = place.checked_rem(options.alignment.max(1)) == Some(0);
            if is_wanted
            {
                found.push(Match { at: place, length });
            }
            if found.len() >= options.limit
            {
                return found;
            }
            from = index.saturating_add(if is_wanted && !options.may_overlap { length } else { 1 });
        }
        if is_last
        {
            break;
        }
        at = at.saturating_add(wide(kept.max(from).max(1)));
    }
    return found;
}

/// The next place from `from` on, or before it, where `query` stands.
#[must_use]
pub fn find_next(source: &dyn ByteSource, from: u64, query: &Query) -> Option<Match>
{
    let options = SearchOptions { limit: 1, ..SearchOptions::default() };
    return find_all(source, from..source.end(), query, options).first().copied();
}

/// The last place before `from` where `query` stands.
#[must_use]
pub fn find_previous(source: &dyn ByteSource, from: u64, query: &Query) -> Option<Match>
{
    let mut end = from;
    while end > 0
    {
        let start = end.saturating_sub(wide(WINDOW));
        // A match may begin before `end` and reach past it.
        let reach = end.saturating_add(wide(query.length().saturating_sub(1)));
        let found = find_all(source, start..reach, query, SearchOptions::default());
        if let Some(last) = found.iter().rev().find(|found| return found.at < end)
        {
            return Some(*last);
        }
        end = start;
    }
    return None;
}

fn window_at(source: &dyn ByteSource, at: u64, end: u64) -> Vec<u8>
{
    let left = usize::try_from(end.saturating_sub(at)).unwrap_or(usize::MAX);
    return source.bytes_up_to(at, left.min(WINDOW));
}

fn wide(length: usize) -> u64
{
    return u64::try_from(length).unwrap_or(u64::MAX);
}
