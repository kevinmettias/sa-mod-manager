//! The binary form: one byte for the kind, the key, the value.

use sa_mod_manager_foundation::app_error::AppError;
use super::{DEEPEST, Table, Value};

const TABLE: u8 = 0;
const TEXT: u8 = 1;
const NUMBER: u8 = 2;
const REAL: u8 = 3;
const POINTER: u8 = 4;
const COLOR: u8 = 6;
const WIDE: u8 = 7;
const END: u8 = 8;
const SIGNED_WIDE: u8 = 10;
const OTHER_END: u8 = 11;

/// Where the keys stand.
#[derive(Clone, Copy)]
pub enum Keys<'a>
{
    /// Each before its value.
    InPlace,
    /// In a list of the file, which the values name by number.
    Listed(&'a [String]),
}

/// Read the table that `bytes` begin with, up to its end or theirs.
pub fn read_binary(bytes: &[u8], keys: Keys<'_>) -> Result<Table, AppError>
{
    return read_binary_part(bytes, keys).map(|(table, _)| return table);
}

/// The same, and how many of the bytes the table takes.
pub(crate) fn read_binary_part(bytes: &[u8], keys: Keys<'_>) -> Result<(Table, usize), AppError>
{
    let mut rest = Rest { bytes, at: 0 };
    let mut open: Vec<(String, Table)> = Vec::new();
    let mut table = Table::default();
    while let Some(kind) = rest.kind()
    {
        if kind == END || kind == OTHER_END
        {
            let Some((name, mut outer)) = open.pop() else
            {
                return Ok((table, rest.at));
            };
            std::mem::swap(&mut table, &mut outer);
            table.push(name, Value::Table(outer));
            continue;
        }
        let key = match keys
        {
            Keys::InPlace => rest.text()?,
            Keys::Listed(list) =>
            {
                let number = u32::from_le_bytes(rest.take()?);
                let key = usize::try_from(number).ok().and_then(|number| return list.get(number));
                key.ok_or_else(|| return rest.broken("a key that its list does not have"))?.clone()
            }
        };
        let value = match kind
        {
            TABLE =>
            {
                if open.len() >= DEEPEST
                {
                    return Err(rest.broken("tables too deep in each other"));
                }
                open.push((key, std::mem::take(&mut table)));
                continue;
            }
            TEXT => Value::Text(rest.text()?),
            NUMBER | POINTER | COLOR => Value::Bits(u32::from_le_bytes(rest.take()?)),
            REAL => Value::Real(f64::from(f32::from_le_bytes(rest.take()?))),
            WIDE | SIGNED_WIDE => Value::Wide(u64::from_le_bytes(rest.take()?)),
            _ => return Err(rest.broken("a kind of value this does not know")),
        };
        table.push(key, value);
    }
    return if open.is_empty() { Ok((table, rest.at)) } else { Err(rest.broken("it ends early")) };
}

/// What is still to be read.
struct Rest<'a>
{
    bytes: &'a [u8],
    at: usize,
}

impl Rest<'_>
{
    fn kind(&mut self) -> Option<u8>
    {
        let kind = self.bytes.get(self.at).copied()?;
        self.at = self.at.saturating_add(1);
        return Some(kind);
    }

    fn take<const COUNT: usize>(&mut self) -> Result<[u8; COUNT], AppError>
    {
        let end = self.at.saturating_add(COUNT);
        let taken = self.bytes.get(self.at..end).and_then(|taken| return taken.try_into().ok());
        self.at = end;
        return taken.ok_or_else(|| return self.broken("it ends early"));
    }

    /// Text up to the zero that ends it.
    fn text(&mut self) -> Result<String, AppError>
    {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        let Some(length) = rest.iter().position(|byte| return *byte == 0) else
        {
            return Err(self.broken("a text without an end"));
        };
        let text = String::from_utf8_lossy(rest.get(..length).unwrap_or_default()).into_owned();
        self.at = self.at.saturating_add(length).saturating_add(1);
        return Ok(text);
    }

    fn broken(&self, reason: &str) -> AppError
    {
        return AppError::Usage(format!("not a file of Steam's: {reason}, at byte {}", self.at));
    }
}
