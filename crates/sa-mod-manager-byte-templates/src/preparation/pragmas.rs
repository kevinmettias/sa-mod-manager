//! What a template says about itself in its `#pragma` lines.

use crate::dialect::Dialect;
use crate::words::{Word, literals};
use sa_mod_manager_byte_editing::search::BytePattern;
use sa_mod_manager_byte_editing::values::{Endian, parse_place, parse_whole};

#[derive(Clone, Debug, Default)]
pub(crate) struct Pragmas
{
    pub endian: Option<Endian>,
    /// The place that the first byte is said to have.
    pub base: Option<u64>,
    pub description: Option<String>,
    /// How deep structures and functions may be in one another, and how many fields there may be.
    pub depth: Option<usize>,
    pub fields: Option<usize>,
    /// What files of this format have, and where. A negative place counts from the end.
    pub magic: Vec<(BytePattern, i64)>,
}

impl Pragmas
{
    /// Takes one line in. What it does not know changes nothing here.
    pub fn take(&mut self, line: &str) -> Result<(), String>
    {
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        match word
        {
            "endian" => {
                self.endian = match rest
                {
                    "big" => Some(Endian::Big),
                    "little" | "native" => Some(Endian::Little),
                    _ => return Err(format!("`{rest}` is no order of bytes; there are `big`, `little` and `native`")),
                };
            }
            "eval_depth" => self.depth = count(rest),
            "pattern_limit" => self.fields = count(rest),
            "base_address" => self.base = Some(parse_place(rest)?),
            "description" => self.description = Some(rest.trim_matches('"').to_string()),
            // Nothing depends on it when the template runs, so one that says it in another way still can.
            "magic" => self.magic.extend(magic(rest)),
            _ => {}
        }
        return Ok(());
    }
}

/// How many of something there may be, where 0 means as many as there are.
fn count(text: &str) -> Option<usize>
{
    let number = parse_whole(text.split_whitespace().next()?).ok()?;
    return Some(if number == 0 { usize::MAX } else { usize::try_from(number).unwrap_or(usize::MAX) });
}

/// `[ 50 4B 03 04 ] @ 0x00`, `[ "RIFF" ] @ 0`, or the same without brackets.
fn magic(text: &str) -> Option<(BytePattern, i64)>
{
    let text = text.trim_start();
    let quoted = text.trim_start_matches(['[', ' ']);
    let (bytes, behind) = if quoted.starts_with('"')
    {
        let (Word::Text(bytes), length) = literals::quoted(quoted, '"', Dialect::Pattern) else
        {
            return None;
        };
        (BytePattern::exact(&bytes), quoted.get(length..)?)
    }
    else
    {
        let end = text.find([']', '@']).unwrap_or(text.len());
        let (bytes, behind) = text.split_at_checked(end)?;
        (BytePattern::parse(bytes.trim_start_matches('[')).ok()?, behind)
    };
    let behind = behind.split("//").next().unwrap_or_default();
    let at = match behind.split_once('@')
    {
        Some((_, place)) => i64::try_from(parse_whole(place.trim_matches(|character: char| return character == ';' || character.is_whitespace())).ok()?).ok()?,
        None => 0,
    };
    return Some((bytes, at)).filter(|(bytes, _)| return bytes.length() > 0);
}
