//! Regular expressions over bytes: `.` is any byte, `\xFF` is one, and letters are those of ASCII.

use regex::bytes::{Regex, RegexBuilder};
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct Expression(Regex);

impl PartialEq for Expression
{
    fn eq(&self, other: &Self) -> bool
    {
        return self.0.as_str() == other.0.as_str();
    }
}

impl Expression
{
    /// A match that is longer than this may be found cut off.
    pub const LONGEST: usize = 4096;

    /// # Errors
    /// When `text` is no expression, or one that every place matches.
    pub fn parse(text: &str, is_any_case: bool) -> Result<Self, String>
    {
        let built = RegexBuilder::new(text).unicode(false).dot_matches_new_line(true).case_insensitive(is_any_case).build();
        let expression = built.map_err(|why| return format!("`{text}` is no regular expression: {why}"))?;
        if expression.is_match(b"")
        {
            return Err(format!("`{text}` matches nothing at all everywhere; ask for one byte at the least"));
        }
        return Ok(Self(expression));
    }

    /// Where it matches in `bytes` for the first time, from `from` on.
    #[must_use]
    pub fn first_in(&self, bytes: &[u8], from: usize) -> Option<Range<usize>>
    {
        let mut from = from;
        while from <= bytes.len()
        {
            let found = self.0.find_at(bytes, from)?;
            if !found.is_empty()
            {
                return Some(found.range());
            }
            from = found.end().saturating_add(1);
        }
        return None;
    }
}
