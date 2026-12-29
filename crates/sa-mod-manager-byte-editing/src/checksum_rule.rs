//! The checksum that a file carries: how it is computed, of which bytes, and where it stands. A game does not
//! load a save whose checksum does not fit, so whoever changes one has to know this.

mod finding;
mod machines;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::finding::find_rules;
pub use self::machines::Way;

use self::machines::Machine;
use crate::source::ByteSource;
use crate::values::parse_place;
use std::fmt;
use std::ops::Range;

const WINDOW: usize = 1 << 20;

/// A place in files that are not all of the same length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor
{
    FromStart(u64),
    /// So many bytes before the end.
    FromEnd(u64),
}

impl Anchor
{
    fn of(self, length: u64) -> Option<u64>
    {
        return match self
        {
            Self::FromStart(at) => Some(at),
            Self::FromEnd(before) => length.checked_sub(before),
        };
    }

    fn parse(text: &str) -> Result<Self, String>
    {
        if text == "end"
        {
            return Ok(Self::FromEnd(0));
        }
        return match text.strip_prefix("end-")
        {
            Some(before) => parse_place(before).map(Self::FromEnd),
            None => parse_place(text).map(Self::FromStart),
        };
    }
}

impl fmt::Display for Anchor
{
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            Self::FromStart(at) => write!(into, "{at:#x}"),
            Self::FromEnd(0) => write!(into, "end"),
            Self::FromEnd(before) => write!(into, "end-{before:#x}"),
        };
    }
}

/// How the checksum itself is taken when it stands inside of the bytes that it is computed of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OwnBytes
{
    /// It stands outside of them.
    #[default]
    Outside,
    AsZero,
    LeftOut,
}

/// A game that computes a checksum over a buffer larger than its file takes no larger one than this.
const MOST_ZEROS: u64 = 1 << 26;

/// How a file keeps its checksum. It is written `crc32 0x8..end at 0x4`. When the bytes it is computed of end at a
/// place behind the end of the file, zeros stand for the rest: the game computes it over a buffer that is larger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChecksumRule
{
    pub way: Way,
    /// The number is kept with its highest byte first.
    pub is_big: bool,
    pub from: u64,
    pub to: Anchor,
    pub stored: Anchor,
    pub own_bytes: OwnBytes,
}

impl ChecksumRule
{
    /// Where the checksum stands in a file of this length. Nothing when the file is too short for it.
    #[must_use]
    pub fn stored_in(&self, length: u64) -> Option<Range<u64>>
    {
        let at = self.stored.of(length)?;
        let end = at.checked_add(u64::try_from(self.way.size()).ok()?)?;
        return (end <= length).then_some(at..end);
    }

    /// The checksum that these bytes need, as it is kept.
    ///
    /// # Errors
    /// When the file is too short, or cannot be read.
    pub fn compute(&self, source: &dyn ByteSource) -> Result<Vec<u8>, String>
    {
        let length = source.end();
        let short = || return format!("a file of {length} bytes is too short for `{self}`");
        let stored = self.stored_in(length).ok_or_else(short)?;
        let to = self.to.of(length).filter(|to| return *to >= self.from).ok_or_else(short)?;
        let mut machine = Machine::of(self.way);
        if self.own_bytes == OwnBytes::Outside
        {
            feed(&mut machine, source, self.from..to.min(length))?;
            let zeros = to.saturating_sub(length.max(self.from));
            if zeros > MOST_ZEROS
            {
                return Err(format!("`{self}` asks for {zeros} zeros behind the file, which no game does"));
            }
            machine.take(&vec![0; usize::try_from(zeros).unwrap_or(0)]);
        }
        else
        {
            feed(&mut machine, source, self.from..stored.start.max(self.from))?;
            if self.own_bytes == OwnBytes::AsZero
            {
                machine.take(&vec![0; self.way.size()]);
            }
            feed(&mut machine, source, stored.end..to.max(stored.end))?;
        }
        let mut value = machine.value(self.way).ok_or_else(short)?;
        if !self.is_big && self.way.is_number()
        {
            value.reverse();
        }
        return Ok(value);
    }

    /// Whether the checksum in a file is the one that its bytes need.
    #[must_use]
    pub fn fits(&self, source: &dyn ByteSource) -> bool
    {
        let stored = self.stored_in(source.end()).and_then(|stored| return source.bytes(stored.start, self.way.size()));
        return stored.is_some() && self.compute(source).ok() == stored;
    }

    /// The rule that was written down.
    ///
    /// # Errors
    /// Which part of it is wrong.
    pub fn parse(text: &str) -> Result<Self, String>
    {
        let sample = "a checksum is written like `crc32 0x8..end at 0x4`";
        let mut words = text.split_whitespace().peekable();
        let name = words.next().ok_or(sample)?;
        let way = Way::from_id(name).ok_or_else(|| {
            return format!("`{name}` is no way to compute a checksum; there are {}", Way::ALL.map(Way::id).join(", "));
        })?;
        let is_big = words.next_if_eq(&"be").is_some();
        let (from, to) = words.next().and_then(|range| return range.split_once("..")).ok_or(sample)?;
        let (Some("at"), Some(stored)) = (words.next(), words.next()) else
        {
            return Err(sample.to_string());
        };
        let own_bytes = match words.collect::<Vec<_>>().as_slice()
        {
            [] => OwnBytes::Outside,
            ["as", "zero"] => OwnBytes::AsZero,
            ["left", "out"] => OwnBytes::LeftOut,
            other => return Err(format!("`{}` is not known; {sample}, with `as zero` or `left out` behind it when it stands in these bytes itself", other.join(" "))),
        };
        return Ok(Self { way, is_big, from: parse_place(from)?, to: Anchor::parse(to)?, stored: Anchor::parse(stored)?, own_bytes });
    }
}

impl fmt::Display for ChecksumRule
{
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        let order = if self.is_big { " be" } else { "" };
        let own = match self.own_bytes
        {
            OwnBytes::Outside => "",
            OwnBytes::AsZero => " as zero",
            OwnBytes::LeftOut => " left out",
        };
        return write!(into, "{}{order} {:#x}..{} at {}{own}", self.way.id(), self.from, self.to, self.stored);
    }
}

fn feed(machine: &mut Machine, source: &dyn ByteSource, range: Range<u64>) -> Result<(), String>
{
    let mut at = range.start;
    while at < range.end
    {
        let count = usize::try_from(range.end.saturating_sub(at)).unwrap_or(usize::MAX).min(WINDOW);
        machine.take(&source.bytes(at, count).ok_or_else(|| return format!("nothing can be read at {at:#x}"))?);
        at = at.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
    }
    return Ok(());
}
