//! What a template says about itself in its `#pragma` lines.

use sa_mod_manager_byte_editing::search::BytePattern;
use sa_mod_manager_byte_editing::values::{Endian, parse_place, parse_whole};

#[derive(Clone, Debug, Default)]
pub(crate) struct Pragmas
{
    pub endian: Option<Endian>,
    /// The place that the first byte is said to have.
    pub base: Option<u64>,
    pub description: Option<String>,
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
            "base_address" => self.base = Some(parse_place(rest)?),
            "description" => self.description = Some(rest.trim_matches('"').to_string()),
            "magic" => self.magic.push(magic(rest)?),
            _ => {}
        }
        return Ok(());
    }
}

/// `[ 50 4B 03 04 ] @ 0x00`
fn magic(text: &str) -> Result<(BytePattern, i64), String>
{
    let refused = || return format!("`{text}` is not written like `[ 50 4B 03 04 ] @ 0x00`");
    let (bytes, at) = text.split_once(']').ok_or_else(refused)?;
    let bytes = BytePattern::parse(bytes.trim().strip_prefix('[').ok_or_else(refused)?)?;
    let at = match at.trim().strip_prefix('@')
    {
        Some(place) => i64::try_from(parse_whole(place)?).map_err(|_| return refused())?,
        None => 0,
    };
    return Ok((bytes, at));
}
