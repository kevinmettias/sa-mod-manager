//! Rows of equal records: the vehicles in a garage, the weapons, the people of a save. Each has the same length, and
//! much of what is in one is in the next at the same place too. So the length can be found, and with it a table.

mod known;
mod spreadsheet;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::known::{KnownList, NamedPlace, known_lists};
pub use self::spreadsheet::{changes_of_spreadsheet, spreadsheet};

use crate::source::ByteSource;
use std::ops::Range;
use crate::values::{Endian, NumberKind, TextKind, ValueKind};

/// So much on both sides of a place is looked at.
pub const REACH: usize = 1 << 17;
/// A record is no shorter and no longer than this.
const SHORTEST: usize = 6;
const LONGEST: usize = 2048;
/// Up to this length a few rows are enough to say something; above it, they would be another part of the file.
const SHORT: usize = 300;
/// The columns of a list are at least this evenly filled, from 0 for bytes in no order to 1.
const EVEN: f64 = 0.2;
/// So many lengths are offered at most.
const MOST_LENGTHS: usize = 6;
/// A column in which nearly all rows have a zero, or nearly none has, tells whether another row belongs to them.
const TELLING: f64 = 0.15;
/// This share of the telling columns has to be as expected in a row of the list.
const FITS: f64 = 0.7;
/// So many rows in a row may be quite different, as an empty or a special one is, before the list is over.
const MOST_ODD: usize = 3;
/// A list with more records than this has none that a game would write the number of.
const MOST_COUNTED: usize = 100_000;
/// So many rows tell what a column holds.
const TOLD_BY: u64 = 200;
/// A list has at least so many rows. Two things that are alike are none.
const FEWEST_ROWS: u64 = 3;
/// A name has so many letters, in most of the rows that have one.
const LETTERS: usize = 3;

/// A list of records of the same length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Records
{
    pub from: u64,
    /// How many bytes each has.
    pub length: usize,
    pub count: u64,
    /// The number of records stands right before them, as games write it.
    pub has_count: bool,
    pub columns: Vec<Column>,
    /// What stands in a column, by how far it is from the beginning of a record. Only somebody who knows the list can
    /// say so, and a list that was found has none.
    pub names: Vec<(usize, String)>,
}

/// A stretch, and the bytes that are to be there.
pub type Change = (Range<u64>, Vec<u8>);

/// What stands in every record at the same place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column
{
    /// How far from the beginning of a record.
    pub offset: usize,
    pub length: usize,
    pub kind: ValueKind,
    /// It is the same in all of them, so it tells nothing about any.
    pub is_same: bool,
}

impl Records
{
    /// Where a cell of the table stands.
    #[must_use]
    pub fn place(&self, row: u64, column: &Column) -> u64
    {
        let start = row.saturating_mul(u64::try_from(self.length).unwrap_or(0));
        return self.from.saturating_add(start).saturating_add(u64::try_from(column.offset).unwrap_or(0));
    }

    /// What a cell says.
    #[must_use]
    pub fn cell(&self, source: &dyn ByteSource, row: u64, column: &Column) -> String
    {
        let bytes = source.bytes_up_to(self.place(row, column), column.length);
        return column.kind.show(&bytes).unwrap_or_default();
    }

    /// What a column is called.
    #[must_use]
    pub fn name(&self, column: &Column) -> Option<&str>
    {
        return self.names.iter().find(|(offset, _)| return *offset == column.offset).map(|(_, name)| return name.as_str());
    }

    /// The column that `text` means: its name, or how far it is from the beginning of a record, such as `+1C`.
    #[must_use]
    pub fn column(&self, text: &str) -> Option<&Column>
    {
        let text = text.trim();
        let offset = match text.strip_prefix('+')
        {
            Some(offset) => usize::from_str_radix(offset, 16).ok()?,
            None => self.names.iter().find(|(_, name)| return name.eq_ignore_ascii_case(text)).map(|(offset, _)| return *offset)?,
        };
        return self.columns.iter().find(|column| return column.offset == offset);
    }

    /// Give a column a name, or take it away with an empty one.
    pub fn set_name(&mut self, column: &Column, name: &str)
    {
        self.names.retain(|(offset, _)| return *offset != column.offset);
        if !name.trim().is_empty()
        {
            self.names.push((column.offset, name.trim().to_string()));
            self.names.sort_by_key(|(offset, _)| return *offset);
        }
    }

    /// Read what stands at the beginning of a column as another kind. A number that is shorter than the column stands in
    /// it several times, and one that is longer takes in what follows.
    ///
    /// # Errors
    /// When a record has no room for such a number there.
    pub fn read_as(&mut self, source: &dyn ByteSource, column: &Column, kind: ValueKind) -> Result<(), String>
    {
        let first = self.columns.iter().position(|known| return known.offset == column.offset).ok_or("there is no such column")?;
        let wide = kind.length().unwrap_or(column.length).max(1);
        let mut end = column.offset.saturating_add(column.length);
        let mut last = first;
        while end < column.offset.saturating_add(wide)
        {
            last = last.saturating_add(1);
            let next = self.columns.get(last).ok_or_else(|| return format!("a record ends before {} fits there", kind.id()))?;
            end = next.offset.saturating_add(next.length);
        }
        let mut new = Vec::new();
        let mut offset = column.offset;
        while offset < end
        {
            let is_whole = offset.saturating_add(wide) <= end;
            let (length, kind) = if is_whole { (wide, kind) } else { (1, ValueKind::Number(NumberKind::U8, Endian::Little)) };
            new.push(Column { offset, length, kind, is_same: self.is_same(source, offset, length) });
            offset = offset.saturating_add(length);
        }
        self.columns.splice(first..=last, new);
        return Ok(());
    }

    fn is_same(&self, source: &dyn ByteSource, offset: usize, length: usize) -> bool
    {
        let place = |row: u64| return self.place(row, &Column { offset, length, kind: ValueKind::Bytes, is_same: false });
        let first = source.bytes_up_to(place(0), length);
        return (1..self.count.min(TOLD_BY)).all(|row| return source.bytes_up_to(place(row), length) == first);
    }

    /// The rows that are in use. One of zeros only is an empty place in the list.
    pub fn used_rows(&self, source: &dyn ByteSource) -> impl Iterator<Item = u64>
    {
        let start = |row: u64| return self.from.saturating_add(row.saturating_mul(u64::try_from(self.length).unwrap_or(0)));
        return (0..self.count).filter(move |row| return source.bytes_up_to(start(*row), self.length).iter().any(|byte| return *byte != 0));
    }

    /// What has to be written so that a column says `text` in these rows. Where it says so already, nothing has to be.
    ///
    /// # Errors
    /// When `text` is no value for that column.
    pub fn written(&self, source: &dyn ByteSource, column: &Column, rows: impl Iterator<Item = u64>, text: &str) -> Result<Vec<Change>, String>
    {
        let bytes = column.kind.encode_for(text, column.length)?;
        let cells = rows.filter(|row| return *row < self.count).map(|row| return self.place(row, column));
        let differing = cells.filter(|at| return source.bytes_up_to(*at, column.length) != bytes);
        return Ok(differing.map(|at| return (at..at.saturating_add(u64::try_from(column.length).unwrap_or(0)), bytes.clone())).collect());
    }

    /// How many bytes of a record stand in columns that make sense: names, real numbers, and whole ones that do not all
    /// end in a zero byte, as they do when they are read one byte too early.
    fn sense(&self, source: &dyn ByteSource) -> usize
    {
        let makes_sense = |column: &&Column| {
            let rows = (0..self.count.min(40)).map(|row| return source.bytes_up_to(self.place(row, column), column.length));
            let filled: Vec<Vec<u8>> = rows.filter(|cell| return cell.iter().any(|byte| return *byte != 0)).collect();
            return !filled.is_empty() && match column.kind
            {
                ValueKind::Bytes => false,
                ValueKind::Number(NumberKind::U8 | NumberKind::I32, _) => filled.iter().any(|cell| return cell.first() != Some(&0)),
                _ => true,
            };
        };
        // What is the same everywhere makes sense by chance sooner than what differs from row to row.
        let weight = |column: &Column| return column.length.saturating_mul(if column.is_same { 1 } else { 2 });
        return self.columns.iter().filter(makes_sense).map(weight).sum();
    }

    /// The list that begins at `from`, with records of `length` bytes. Without a `count` it goes on as long as the
    /// rows are filled alike.
    #[must_use]
    pub fn given(source: &dyn ByteSource, from: u64, length: usize, count: Option<u64>) -> Self
    {
        let wide = u64::try_from(length.max(1)).unwrap_or(1);
        let most = source.end().saturating_sub(from).checked_div(wide).unwrap_or(0);
        let count = count.unwrap_or_else(|| {
            let bytes = source.bytes_up_to(from, REACH.saturating_mul(2));
            let rows = Profile::of(&bytes, 0, length).map_or(1, |profile| return (0..bytes.len().checked_div(length).unwrap_or(0)).take_while(|row| return profile.fits(&bytes, row.saturating_mul(length))).count());
            return u64::try_from(rows).unwrap_or(1);
        }).min(most);
        let has_count = from.checked_sub(4).and_then(|before| return number_at(source, before)) == Some(count);
        return Self { from, length, count, has_count, columns: columns(source, from, length, count), names: Vec::new() };
    }

    /// The list that a place is in, with records of the given length or of the most likely one. Nothing when there is
    /// none around it.
    #[must_use]
    pub fn around(source: &dyn ByteSource, at: u64, length: Option<usize>) -> Option<Self>
    {
        let (start, bytes, cursor) = surroundings(source, at)?;
        let lengths = length.map_or_else(|| return lengths_in(&bytes, cursor), |length| return vec![length]);
        let list = lengths.into_iter().filter(|length| return *length > 0).filter_map(|length| return List::around(&bytes, cursor, length)).find(|list| return list.count >= FEWEST_ROWS)?;
        let from = start.saturating_add(u64::try_from(list.from).ok()?);
        let at = |from: u64| return Self { from, length: list.length, count: list.count, has_count: list.has_count, columns: columns(source, from, list.length, list.count), names: Vec::new() };
        if list.has_count || !list.length.is_multiple_of(4)
        {
            return Some(at(from));
        }
        // The beginning is known to a few bytes only. Numbers of four bytes make sense at one of four shifts.
        let shifted = [0_i64, 1, -1, 2].into_iter().map(|by| return at(from.saturating_add_signed(by)));
        return shifted.rev().max_by_key(|list| return list.sense(source));
    }
}

/// The lengths that records around a place can have, the most likely first. A list can have others in its records, so
/// there may be more than one that is right.
#[must_use]
pub fn likely_lengths(source: &dyn ByteSource, at: u64) -> Vec<usize>
{
    return surroundings(source, at).map(|(_, bytes, cursor)| return lengths_in(&bytes, cursor)).unwrap_or_default();
}

/// The bytes around a place, where they begin, and where the place is in them.
fn surroundings(source: &dyn ByteSource, at: u64) -> Option<(u64, Vec<u8>, usize)>
{
    let start = at.saturating_sub(u64::try_from(REACH).ok()?).max(source.begin());
    return Some((start, source.bytes_up_to(start, REACH.saturating_mul(2)), usize::try_from(at.checked_sub(start)?).ok()?));
}

fn number_at(source: &dyn ByteSource, at: u64) -> Option<u64>
{
    return source.bytes(at, 4).and_then(|bytes| return bytes.first_chunk().map(|bytes| return u64::from(u32::from_le_bytes(*bytes))));
}

/// How evenly the columns are filled when `bytes` are cut into rows of this length: 0 when the zeros are spread as they
/// would be by chance, 1 when every column has only zeros or none.
#[expect(clippy::cast_precision_loss, reason = "a share of a few thousand bytes")]
fn evenness(bytes: &[u8], length: usize) -> f64
{
    let rows = bytes.len().checked_div(length).unwrap_or(0) as f64;
    let share = bytes.iter().filter(|byte| return **byte == 0).count() as f64 / bytes.len().max(1) as f64;
    if rows < 2.0 || !(0.0..=0.97).contains(&share) || share == 0.0
    {
        return 0.0;
    }
    let apart: f64 = (0..length).map(|column| {
        let zeros = bytes.iter().skip(column).step_by(length).filter(|byte| return **byte == 0).count() as f64;
        return (zeros / rows - share).powi(2);
    }).sum();
    let evenness = apart / length as f64 / (share * (1.0 - share));
    // Few rows look even by chance, and that much is taken off.
    return ((evenness - 1.0 / rows) / (1.0 - 1.0 / rows)).max(0.0);
}

/// The lengths at which the columns around the cursor are filled most evenly.
fn lengths_in(bytes: &[u8], cursor: usize) -> Vec<usize>
{
    let score = |length: usize| {
        let mut best: f64 = 0.0;
        for rows in [4, 8]
        {
            if rows == 4 && length > SHORT
            {
                continue;
            }
            // The cursor can stand in the first row of the list, in the last, or in the middle.
            let size = length.saturating_mul(rows);
            for before in [0, size, length.saturating_mul(rows / 2)]
            {
                let window = cursor.checked_sub(before).and_then(|from| return bytes.get(from..from.saturating_add(size)));
                best = best.max(window.map_or(0.0, |window| return evenness(window, length)));
            }
        }
        return best;
    };
    let scores: Vec<(usize, f64)> = (SHORTEST..=LONGEST).map(|length| return (length, score(length))).collect();
    let mut order = scores.clone();
    order.sort_by(|(_, one), (_, other)| return other.total_cmp(one));
    let best = order.first().map_or(0.0, |(_, score)| return *score);
    let mut found: Vec<usize> = Vec::new();
    for (length, score) in order
    {
        if score < EVEN.max(best * 0.45) || found.len() >= MOST_LENGTHS
        {
            break;
        }
        if found.iter().any(|known| return length.is_multiple_of(*known))
        {
            continue;
        }
        // Twice the length of a record is filled as evenly as one, or a little more so by chance.
        let shorter = scores.iter().find(|(own, evenness)| return *own < length && length.is_multiple_of(*own) && *evenness >= score * 0.6);
        let length = shorter.map_or(length, |(own, _)| return *own);
        if !found.contains(&length)
        {
            found.push(length);
        }
    }
    return found;
}

/// Which columns of a list have zeros, as far as that tells something. The columns are counted from any place, and go
/// round at the end of a row.
struct Profile
{
    from: usize,
    /// Whether a zero is expected. Nothing where some rows have one and others not.
    zeros: Vec<Option<bool>>,
}

impl Profile
{
    /// That of the rows around `at`. Nothing when nothing in them tells.
    #[expect(clippy::cast_precision_loss, reason = "a share of a few rows")]
    fn of(bytes: &[u8], at: usize, length: usize) -> Option<Self>
    {
        const ROWS: usize = 8;
        let size = length.saturating_mul(ROWS);
        let windows = [0, size, size / 2].into_iter().filter_map(|before| {
            let from = at.checked_sub(before)?;
            // A list of few rows ends before the window does.
            let end = from.saturating_add(size).min(bytes.len());
            return bytes.get(from..end).filter(|window| return window.len() >= length.saturating_mul(3)).map(|window| return (from, window));
        });
        let (from, window) = windows.max_by(|(_, one), (_, other)| return evenness(one, length).total_cmp(&evenness(other, length)))?;
        let zeros: Vec<Option<bool>> = (0..length).map(|column| {
            let cells = window.iter().skip(column).step_by(length);
            let share = cells.clone().filter(|byte| return **byte == 0).count() as f64 / cells.count().max(1) as f64;
            return if share <= TELLING { Some(false) } else if share >= 1.0 - TELLING { Some(true) } else { None };
        }).collect();
        // Only zeros, or none at all, are in any bytes.
        let has_both = zeros.contains(&Some(true)) && zeros.contains(&Some(false));
        return has_both.then_some(Self { from, zeros });
    }

    /// Whether the byte at a place is as expected. Nothing where nothing is.
    fn is_met(&self, bytes: &[u8], at: usize) -> Option<bool>
    {
        let length = self.zeros.len();
        let column = if at >= self.from { at.saturating_sub(self.from).checked_rem(length)? } else { length.saturating_sub(1).saturating_sub(self.from.saturating_sub(at).saturating_sub(1).checked_rem(length)?) };
        let expected = self.zeros.get(column).copied().flatten()?;
        return bytes.get(at).map(|byte| return (*byte == 0) == expected);
    }

    /// Whether a whole row from there on belongs to the list.
    #[expect(clippy::cast_precision_loss, reason = "a share of a few thousand bytes")]
    fn fits(&self, bytes: &[u8], at: usize) -> bool
    {
        let told: Vec<bool> = (at..at.saturating_add(self.zeros.len())).filter_map(|place| return self.is_met(bytes, place)).collect();
        let met = told.iter().filter(|is_met| return **is_met).count();
        return !told.is_empty() && met as f64 >= told.len() as f64 * FITS;
    }
}

/// Where a list is in the bytes that are looked at.
struct List
{
    from: usize,
    length: usize,
    count: u64,
    has_count: bool,
}

impl List
{
    fn around(bytes: &[u8], cursor: usize, length: usize) -> Option<Self>
    {
        let profile = Profile::of(bytes, cursor, length)?;
        let (first, end) = extent(bytes, &profile, cursor, length)?;
        if let Some((from, count)) = counted(bytes, &profile, first, end, length)
        {
            return Some(Self { from, length, count: u64::try_from(count).ok()?, has_count: true });
        }
        let count = u64::try_from(end.saturating_sub(first).saturating_add(length / 2).checked_div(length)?).ok()?;
        return Some(Self { from: first, length, count, has_count: false });
    }
}

/// From where to where the rows are filled like those around the cursor.
fn extent(bytes: &[u8], profile: &Profile, cursor: usize, length: usize) -> Option<(usize, usize)>
{
    // The rows are cut from where the profile begins, and the one with the cursor or the next beside it is in the list.
    let whole = bytes.len().saturating_sub(profile.from).checked_div(length)?;
    let own = cursor.saturating_sub(profile.from).checked_div(length)?;
    let mut near: Vec<usize> = (own.saturating_sub(8)..own.saturating_add(9).min(whole)).collect();
    near.sort_by_key(|row| return row.abs_diff(own));
    let inside = near.into_iter().map(|row| return profile.from.saturating_add(row.saturating_mul(length))).find(|from| return profile.fits(bytes, *from))?;
    let (mut first, mut odd, mut at) = (inside, 0, inside);
    while let Some(before) = at.checked_sub(length).filter(|_| return odd <= MOST_ODD)
    {
        at = before;
        (first, odd) = if profile.fits(bytes, at) { (at, 0) } else { (first, odd.saturating_add(1)) };
    }
    let (mut end, mut odd, mut at) = (inside.saturating_add(length), 0, inside.saturating_add(length));
    while at.saturating_add(length) <= bytes.len() && odd <= MOST_ODD
    {
        let fits = profile.fits(bytes, at);
        at = at.saturating_add(length);
        (end, odd) = if fits { (at, 0) } else { (end, odd.saturating_add(1)) };
    }
    // The rows were cut at any place, so the first and the last of them can stand partly outside, and a part of a row can
    // be left on both sides. Beginning one row further inside, the bytes are gone through one by one.
    let walk = |places: &mut dyn Iterator<Item = usize>| {
        let (mut sum, mut best, mut reached) = (0_i64, 0_i64, None);
        for place in places.take(length.saturating_mul(2))
        {
            sum = sum.saturating_add(match profile.is_met(bytes, place)
            {
                Some(true) => 1,
                Some(false) => -3,
                None => 0,
            });
            if sum > best
            {
                (best, reached) = (sum, Some(place));
            }
        }
        return reached;
    };
    let first = walk(&mut (0..first.saturating_add(length)).rev()).unwrap_or(first);
    let end = walk(&mut (end.saturating_sub(length)..bytes.len())).map_or(end, |last| return last.saturating_add(1));
    return (first < end).then_some((first, end));
}

/// The beginning of the list and the number of its records, when that number stands right before it. The first bytes of
/// a record often differ from one to the next, and zeros before a list can be like those at the end of a record, so the
/// list may begin a little before or behind the bytes that are filled alike.
fn counted(bytes: &[u8], profile: &Profile, first: usize, end: usize, length: usize) -> Option<(usize, usize)>
{
    /// Small numbers stand everywhere, so for a short list or a doubtful one it has to be just before it.
    const NEAR: usize = 16;
    let mut starts: Vec<usize> = (first.saturating_sub(length).max(4)..=first.saturating_add(length)).collect();
    starts.sort_by_key(|start| return start.abs_diff(first));
    return starts.into_iter().find_map(|from| {
        let told = bytes.get(from.saturating_sub(4)..from).and_then(|bytes| return bytes.first_chunk()).map(|bytes| return u32::from_le_bytes(*bytes))?;
        let told = usize::try_from(told).ok().filter(|told| return (3..=MOST_COUNTED).contains(told))?;
        let rows = end.saturating_sub(from).saturating_add(length / 2).checked_div(length)?;
        let is_beside = from.abs_diff(first) <= NEAR;
        let is_exact = told == rows && (is_beside || told >= 20);
        // The list can go on behind a part that is filled in another way, which takes a look at all of its rows.
        let is_longer = is_beside && (rows.max(7).saturating_add(1)..=rows.saturating_mul(4)).contains(&told) && from.saturating_add(told.saturating_mul(length)) <= bytes.len() && {
            let step = (told / 64).max(1);
            let looked: Vec<bool> = (0..told).step_by(step).map(|row| return profile.fits(bytes, from.saturating_add(row.saturating_mul(length)))).collect();
            looked.iter().filter(|fits| return **fits).count().saturating_mul(10) >= looked.len().saturating_mul(8)
        };
        return (is_exact || is_longer).then_some((from, told));
    });
}

/// What the columns hold, by what stands in them in all of the rows.
fn columns(source: &dyn ByteSource, from: u64, length: usize, count: u64) -> Vec<Column>
{
    let wide = u64::try_from(length).unwrap_or(u64::MAX);
    let rows: Vec<Vec<u8>> = (0..count.min(TOLD_BY)).map(|row| return source.bytes_up_to(from.saturating_add(row.saturating_mul(wide)), length)).filter(|row| return row.len() == length).collect();
    let is_same = |offset: usize, size: usize| {
        let cell = |row: &'_ Vec<u8>| return row.get(offset..offset.saturating_add(size)).map(<[u8]>::to_vec);
        let first = rows.first().and_then(cell);
        return rows.iter().all(|row| return cell(row) == first);
    };
    let mut columns = Vec::new();
    let mut offset = 0_usize;
    while offset < length
    {
        let (size, kind) = match name_at(&rows, offset, length)
        {
            Some(size) => (size, ValueKind::Text(TextKind::Utf8)),
            None => kind_at(&rows, offset, length),
        };
        columns.push(Column { offset, length: size, kind, is_same: is_same(offset, size) });
        offset = offset.saturating_add(size.max(1));
    }
    return columns;
}

/// How long the names are that begin here, with the room behind them. Nothing when no names stand here.
fn name_at(rows: &[Vec<u8>], offset: usize, length: usize) -> Option<usize>
{
    let letters = |row: &Vec<u8>| return row.get(offset..).unwrap_or_default().iter().take_while(|byte| return byte.is_ascii_graphic() || **byte == b' ').count();
    let filled: Vec<&Vec<u8>> = rows.iter().filter(|row| return row.get(offset).is_some_and(|byte| return *byte != 0)).collect();
    let named = filled.iter().filter(|row| {
        let count = letters(row);
        return count >= LETTERS && row.get(offset.saturating_add(count)).is_none_or(|end| return *end == 0);
    }).count();
    if filled.len() < 2 || named.saturating_mul(10) < filled.len().saturating_mul(8)
    {
        return None;
    }
    let longest = filled.iter().map(|row| return letters(row)).max()?;
    // Behind the longest name there is a zero, and the next column begins where four divides, or with other bytes.
    let mut end = offset.saturating_add(longest).saturating_add(1);
    let is_empty = |at: usize| return rows.iter().filter(|row| return row.get(at) == Some(&0)).count().saturating_mul(10) >= rows.len().saturating_mul(9);
    while end < length && is_empty(end) && (!end.is_multiple_of(4) || end.saturating_sub(offset) < 8)
    {
        end = end.saturating_add(1);
    }
    return Some(end.min(length).saturating_sub(offset));
}

/// The kind of number that makes sense in all rows, and how long it is.
fn kind_at(rows: &[Vec<u8>], offset: usize, length: usize) -> (usize, ValueKind)
{
    let number = |kind: NumberKind| return ValueKind::Number(kind, Endian::Little);
    if offset % 4 == 2
    {
        // The second of two short numbers is one because the first is.
        let (size, kind) = kind_at(rows, offset.saturating_sub(2), length);
        return if size == 2 { (2, kind) } else { (1, number(NumberKind::U8)) };
    }
    if !offset.is_multiple_of(4) || offset.saturating_add(4) > length
    {
        return (1, number(NumberKind::U8));
    }
    let fours: Vec<[u8; 4]> = rows.iter().filter_map(|row| return row.get(offset..)?.first_chunk().copied()).collect();
    let is_real = |bytes: &[u8; 4]| return *bytes == [0; 4] || (1e-4..1e7).contains(&f32::from_le_bytes(*bytes).abs());
    let is_count = |bytes: &[u8; 4]| return i32::from_le_bytes(*bytes).unsigned_abs() < 10_000_000;
    // One row in ten may be something else: the first or the last can stand outside of the list.
    let mostly = |is_one: &dyn Fn(&[u8; 4]) -> bool| return fours.iter().filter(|bytes| return is_one(bytes)).count().saturating_mul(10) >= fours.len().saturating_mul(9);
    if mostly(&is_count)
    {
        // Two short numbers side by side make one that is large, and always has something in its upper half.
        let (low, high) = (fours.iter().all(|[one, other, ..]| return u16::from_le_bytes([*one, *other]) < 1000), fours.iter().filter(|[.., one, other]| return *one != 0 && *other == 0).count());
        let are_shorts = low && high.saturating_mul(2) > fours.len() && fours.len() > 1;
        return if are_shorts { (2, number(NumberKind::U16)) } else { (4, number(NumberKind::I32)) };
    }
    if mostly(&is_real)
    {
        return (4, number(NumberKind::F32));
    }
    // Places on a map are often kept as short numbers, and bytes in no order hardly ever make such in all rows.
    let is_short_pair = |[one, other, third, fourth]: &[u8; 4]| return [[*one, *other], [*third, *fourth]].iter().all(|half| return i16::from_le_bytes(*half).unsigned_abs() <= 10_000);
    if fours.len() >= 4 && mostly(&is_short_pair)
    {
        return (2, number(NumberKind::I16));
    }
    // Nothing fits all rows, so each byte stands for itself: switches, colours, small numbers.
    return (4, ValueKind::Bytes);
}
