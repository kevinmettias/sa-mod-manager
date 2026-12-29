//! Where two files differ: place by place, or with what was put in and taken out found,
//! so that one inserted byte does not make everything after it look changed.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::source::ByteSource;
use std::collections::HashMap;
use std::ops::Range;

const WINDOW: usize = 1 << 16;
/// So many equal bytes in a row are no accident.
const ANCHOR: usize = 16;
/// As far as this is looked for the place where both go on alike.
const REACH: usize = 1 << 20;

/// What stands in the first and what in its place in the second. One of them may be empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference
{
    pub first: Range<u64>,
    pub second: Range<u64>,
}

/// The stretches in which the bytes at the same places differ, and what one of the two has more.
#[must_use]
pub fn by_place(first: &dyn ByteSource, second: &dyn ByteSource) -> Vec<Difference>
{
    let mut found: Vec<Difference> = Vec::new();
    let shared = first.end().min(second.end());
    let mut add = |range: Range<u64>| match found.last_mut().filter(|last| return last.first.end == range.start)
    {
        Some(last) => {
            last.first.end = range.end;
            last.second.end = range.end;
        }
        None => found.push(Difference { first: range.clone(), second: range }),
    };
    let mut at = 0;
    while at < shared
    {
        let length = usize::try_from(shared.saturating_sub(at)).unwrap_or(usize::MAX).min(WINDOW);
        let (one, other) = (first.bytes_up_to(at, length), second.bytes_up_to(at, length));
        if one != other
        {
            for (index, _) in one.iter().zip(&other).enumerate().filter(|(_, (one, other))| return one != other)
            {
                let place = at.saturating_add(wide(index));
                add(place..place.saturating_add(1));
            }
        }
        at = at.saturating_add(wide(length));
    }
    if first.end() != second.end()
    {
        found.push(Difference { first: shared..first.end(), second: shared..second.end() });
    }
    return found;
}

/// The differences without the places that are `ignored`, which count in the first file. Of a difference where both have
/// as many bytes, what lies between such places is left; any other goes as a whole when it touches one.
#[must_use]
pub fn without(differences: &[Difference], ignored: &[Range<u64>]) -> Vec<Difference>
{
    let mut left = Vec::new();
    for Difference { first, second } in differences
    {
        let touching: Vec<&Range<u64>> = ignored.iter().filter(|range| return range.start < first.end && first.start < range.end).collect();
        let length = |range: &Range<u64>| return range.end.saturating_sub(range.start);
        if touching.is_empty()
        {
            left.push(Difference { first: first.clone(), second: second.clone() });
            continue;
        }
        if length(first) != length(second)
        {
            continue;
        }
        let mut add = |from: u64, to: u64| {
            if from < to
            {
                let there = |at: u64| return second.start.saturating_add(at.saturating_sub(first.start));
                left.push(Difference { first: from..to, second: there(from)..there(to) });
            }
        };
        let mut at = first.start;
        for range in touching
        {
            add(at, range.start.min(first.end));
            at = at.max(range.end);
        }
        add(at, first.end);
    }
    return left;
}

/// Places joined with others, in ascending order and none reaching into another.
#[must_use]
pub fn joined(mut places: Vec<Range<u64>>) -> Vec<Range<u64>>
{
    places.sort_by_key(|range| return (range.start, range.end));
    let mut found: Vec<Range<u64>> = Vec::new();
    for range in places
    {
        match found.last_mut().filter(|last| return range.start <= last.end)
        {
            Some(last) => last.end = last.end.max(range.end),
            None => found.push(range),
        }
    }
    return found;
}

/// The changes that give the first file what the second has at these differences. With `only`, just what lies in that
/// stretch of the first: a part of a difference where both have as many bytes, and the whole of any other.
///
/// # Errors
/// When the second cannot be read.
pub fn taken_over(second: &dyn ByteSource, differences: &[Difference], only: Option<&Range<u64>>) -> Result<Vec<(Range<u64>, Vec<u8>)>, String>
{
    let mut changes = Vec::new();
    for Difference { first, second: other } in differences
    {
        let (mut into, mut from) = (first.clone(), other.clone());
        if let Some(only) = only
        {
            let touches = first.start < only.end && only.start < first.end || first.is_empty() && (only.start..=only.end).contains(&first.start);
            if !touches
            {
                continue;
            }
            let length = |range: &Range<u64>| return range.end.saturating_sub(range.start);
            if length(first) == length(other)
            {
                into = first.start.max(only.start)..first.end.min(only.end);
                let skipped = into.start.saturating_sub(first.start);
                from = other.start.saturating_add(skipped)..other.start.saturating_add(skipped).saturating_add(length(&into));
            }
        }
        let count = usize::try_from(from.end.saturating_sub(from.start)).map_err(|why| return why.to_string())?;
        let bytes = second.bytes(from.start, count).ok_or_else(|| return format!("the other file cannot be read at {:#x}", from.start))?;
        changes.push((into, bytes));
    }
    return Ok(changes);
}

/// The differences when bytes may have been put in or taken out.
#[must_use]
pub fn with_moves(first: &[u8], second: &[u8]) -> Vec<Difference>
{
    let mut found = Vec::new();
    let (mut one, mut other) = (0_usize, 0_usize);
    loop
    {
        let equal = equal_from(first, second, one, other);
        one = one.saturating_add(equal);
        other = other.saturating_add(equal);
        if one >= first.len() && other >= second.len()
        {
            return found;
        }
        let (skip_one, skip_other) = next_alike(first, second, one, other);
        let ends = (one.saturating_add(skip_one), other.saturating_add(skip_other));
        found.push(Difference { first: wide(one)..wide(ends.0), second: wide(other)..wide(ends.1) });
        (one, other) = ends;
    }
}

fn equal_from(first: &[u8], second: &[u8], one: usize, other: usize) -> usize
{
    let rest = first.iter().skip(one).zip(second.iter().skip(other));
    return rest.take_while(|(one, other)| return one == other).count();
}

/// How much of each has to be left out until both go on alike.
fn next_alike(first: &[u8], second: &[u8], one: usize, other: usize) -> (usize, usize)
{
    let rest = |bytes: &'_ [u8], from: usize| return from..bytes.len().min(from.saturating_add(REACH));
    let (one_range, other_range) = (rest(first, one), rest(second, other));
    let is_last = one_range.end == first.len() && other_range.end == second.len();
    let everything = (one_range.len(), other_range.len());
    // Changed in place is by far the most common, and needs no search.
    let ahead = one_range.len().min(other_range.len()).min(WINDOW);
    let mut run = 0_usize;
    for index in 0..ahead
    {
        let is_equal = first.get(one.saturating_add(index)) == second.get(other.saturating_add(index));
        run = if is_equal { run.saturating_add(1) } else { 0 };
        if run == ANCHOR
        {
            let skip = index.saturating_add(1).saturating_sub(ANCHOR);
            return (skip, skip);
        }
    }
    let mut places: HashMap<&[u8], usize> = HashMap::new();
    let one_bytes = first.get(one_range).unwrap_or_default();
    let other_bytes = second.get(other_range).unwrap_or_default();
    for (index, window) in one_bytes.windows(ANCHOR).enumerate()
    {
        places.entry(window).or_insert(index);
    }
    let alike = other_bytes.windows(ANCHOR).enumerate().filter_map(|(index, window)| return Some((*places.get(window)?, index)));
    let nearest = alike.min_by_key(|(one, other)| return one.saturating_add(*other));
    let Some((mut skip_one, mut skip_other)) = nearest else
    {
        // The ends of both may still be alike, though too short to be sure of.
        let tail = one_bytes.iter().rev().zip(other_bytes.iter().rev()).take_while(|(one, other)| return one == other).count();
        let tail = if is_last { tail.min(ANCHOR) } else { 0 };
        return (everything.0.saturating_sub(tail), everything.1.saturating_sub(tail));
    };
    while skip_one > 0 && skip_other > 0 && one_bytes.get(skip_one.saturating_sub(1)) == other_bytes.get(skip_other.saturating_sub(1))
    {
        skip_one = skip_one.saturating_sub(1);
        skip_other = skip_other.saturating_sub(1);
    }
    return (skip_one, skip_other);
}

fn wide(length: usize) -> u64
{
    return u64::try_from(length).unwrap_or(u64::MAX);
}
