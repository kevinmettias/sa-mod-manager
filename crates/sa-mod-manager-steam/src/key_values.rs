//! Steam's `KeyValues`, from its text form (`.vdf`, `.acf`) and from its binary
//! one (`appcache`), as one tree. Steam reads its keys without regard to case.

mod binary;
mod text;
#[cfg(test)]
mod tests;

pub(crate) use self::binary::read_binary_part;
pub use self::binary::{Keys, read_binary};
pub use self::text::read_text;

/// How deep tables may lie in each other. Steam's own go to about ten; a file
/// that goes deeper is broken.
const DEEPEST: usize = 48;

/// What stands under one key.
#[derive(Clone, Debug, PartialEq)]
pub enum Value
{
    Text(String),
    /// Thirty-two bits, which the binary form has for numbers of every meaning.
    Bits(u32),
    Wide(u64),
    Real(f64),
    Table(Table),
}

/// Keys and what stands under them, in the order of the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table
{
    entries: Vec<(String, Value)>,
}

impl Table
{
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)>
    {
        return self.entries.iter().map(|(key, value)| return (key.as_str(), value));
    }

    pub fn get(&self, key: &str) -> Option<&Value>
    {
        return self.entries.iter().find(|(name, _)| return name.eq_ignore_ascii_case(key)).map(|(_, value)| return value);
    }

    pub fn table(&self, key: &str) -> Option<&Table>
    {
        return match self.get(key)?
        {
            Value::Table(table) => Some(table),
            _ => None,
        };
    }

    /// The table that a path of keys leads to.
    pub fn at(&self, path: &[&str]) -> Option<&Table>
    {
        return path.iter().try_fold(self, |table, key| return table.table(key));
    }

    /// The tables under this one, with their keys.
    pub fn tables(&self) -> impl Iterator<Item = (&str, &Table)>
    {
        return self.iter().filter_map(|(key, value)| {
            return match value
            {
                Value::Table(table) => Some((key, table)),
                _ => None,
            };
        });
    }

    /// The text under a key, when there is any.
    pub fn text(&self, key: &str) -> Option<&str>
    {
        return match self.get(key)?
        {
            Value::Text(text) => Some(text.as_str()).filter(|text| return !text.trim().is_empty()),
            _ => None,
        };
    }

    /// The whole number under a key, in either form.
    pub fn number(&self, key: &str) -> Option<u64>
    {
        return self.get(key)?.number();
    }

    pub(super) fn push(&mut self, key: String, value: Value)
    {
        self.entries.push((key, value));
    }
}

impl Value
{
    pub fn number(&self) -> Option<u64>
    {
        return match self
        {
            Self::Text(text) => text.trim().parse().ok(),
            Self::Bits(bits) => Some(u64::from(*bits)),
            Self::Wide(wide) => Some(*wide),
            Self::Real(_) | Self::Table(_) => None,
        };
    }
}
