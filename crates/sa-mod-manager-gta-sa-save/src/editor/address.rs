//! Address resolution for save fields: turns a stable address string into a
//! byte range and a value kind, and enumerates the named fields.
//!
//! Addresses are either a named typed field (`player_info.money`,
//! `stats.int.12`, `tags.3`) or a raw view into a block (`block.16.u32.148`).
//! Named fields validate indices and ranges; raw views are bounds-checked
//! against the located block payload.

use crate::prelude::*;

use super::layout::{read_f32, read_u16, read_u32};

mod resolution;
mod field_listing;

pub use self::resolution::resolve;
pub use self::field_listing::{FieldEntry, enumerate, list_fields};

/// The value representation of one addressable field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind
{
    U8,
    U16,
    U32,
    I32,
    F32,
    Bool,
    Text,
    /// Some bits of a byte as a number: the first of them, counted from the lowest, and how
    /// many. The others stay as they are.
    Bits(u8, u8),
}

impl FieldKind
{
    fn parse(text: &str) -> Option<Self>
    {
        return match text
        {
            "u8" => Some(Self::U8),
            "u16" => Some(Self::U16),
            "u32" => Some(Self::U32),
            "i32" => Some(Self::I32),
            "f32" => Some(Self::F32),
            "bool" => Some(Self::Bool),
            "text" => Some(Self::Text),
            _ => None,
        };
    }

    pub(super) fn width(self, text_len: usize) -> usize
    {
        return match self
        {
            Self::U8 | Self::Bool | Self::Bits(..) => 1,
            Self::U16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::Text => text_len,
        };
    }
}

/// A byte with only so many of its lowest bits set.
fn lowest_bits(count: u8) -> u8
{
    return u8::MAX.checked_shr(u32::from(8u8.saturating_sub(count))).unwrap_or(0);
}

/// A resolved field in a concrete save.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResolvedField
{
    pub address: String,
    pub block: usize,
    pub offset: usize,
    pub kind: FieldKind,
    pub text_len: usize,
}

impl ResolvedField
{
    pub fn read(&self, bytes: &[u8]) -> Option<String>
    {
        return match self.kind
        {
            FieldKind::U8 => bytes.get(self.offset).map(|value| value.to_string()),
            FieldKind::U16 => read_u16(bytes, self.offset).map(|value| value.to_string()),
            FieldKind::U32 => read_u32(bytes, self.offset).map(|value| value.to_string()),
            FieldKind::I32 => read_u32(bytes, self.offset).map(|value| (value as i32).to_string()),
            FieldKind::F32 => read_f32(bytes, self.offset).map(|value| value.to_string()),
            FieldKind::Bool =>
            {
                bytes.get(self.offset).map(|value| (*value != 0).to_string())
            }
            FieldKind::Bits(first, count) => bytes.get(self.offset).map(|value| (value.checked_shr(u32::from(first)).unwrap_or(0) & lowest_bits(count)).to_string()),
            FieldKind::Text =>
            {
                let raw = bytes.get(self.offset..self.offset.saturating_add(self.text_len))?;
                let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
                Some(String::from_utf8_lossy(raw.get(..end)?).trim().to_string())
            }
        };
    }

    /// What to say to somebody who gave this field something else than a number it holds.
    fn needs_whole(&self, least: impl std::fmt::Display, most: impl std::fmt::Display, text: &str) -> AppError
    {
        return AppError::Usage(format!("{} takes whole numbers from {least} to {most}, and not `{text}`", self.address));
    }

    /// Parse and write a value; returns the previous display text.
    pub fn write(&self, bytes: &mut [u8], text: &str) -> Result<String, AppError>
    {
        let old = self.read(bytes).unwrap_or_default();
        let range = self.offset..self.offset.saturating_add(self.kind.width(self.text_len));
        let Some(slot) = bytes.get_mut(range) else {
            return Err(AppError::Usage(format!(
                "address {} lies outside the save",
                self.address
            )));
        };
        match self.kind
        {
            FieldKind::U8 =>
            {
                let value = text.parse::<u8>().map_err(|_| return self.needs_whole(u8::MIN, u8::MAX, text))?;
                slot.copy_from_slice(&[value]);
            }
            FieldKind::U16 =>
            {
                let value = text.parse::<u16>().map_err(|_| return self.needs_whole(u16::MIN, u16::MAX, text))?;
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::U32 =>
            {
                let value = text.parse::<u32>().map_err(|_| return self.needs_whole(u32::MIN, u32::MAX, text))?;
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::I32 =>
            {
                let value = text.parse::<i32>().map_err(|_| return self.needs_whole(i32::MIN, i32::MAX, text))?;
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::F32 =>
            {
                let value = text.parse::<f32>().map_err(|_| return AppError::Usage(format!("{} needs a number, and not `{text}`", self.address)))?;
                if !value.is_finite()
                {
                    return Err(AppError::Usage(format!("{} needs a finite number", self.address)));
                }
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::Bool =>
            {
                let value = match text
                {
                    "true" | "1" => 1u8,
                    "false" | "0" => 0u8,
                    _ => {
                        return Err(AppError::Usage(format!(
                            "{} needs true, false, 1 or 0",
                            self.address
                        )));
                    }
                };
                slot.copy_from_slice(&[value]);
            }
            FieldKind::Bits(first, count) =>
            {
                let most = lowest_bits(count);
                let value = text.parse::<u8>().ok().filter(|value| return *value <= most);
                let value = value.ok_or_else(|| return self.needs_whole(u8::MIN, most, text))?;
                let in_place = |bits: u8| return bits.checked_shl(u32::from(first)).unwrap_or(0);
                let (mask, value) = (in_place(most), in_place(value));
                for byte in slot
                {
                    *byte = *byte & !mask | value;
                }
            }
            FieldKind::Text =>
            {
                let value = text.as_bytes();
                if value.len() >= slot.len()
                {
                    return Err(AppError::Usage(format!(
                        "{} holds at most {} byte(s); the value is {} byte(s)",
                        self.address,
                        slot.len().saturating_sub(1),
                        value.len()
                    )));
                }
                slot.fill(0);
                if let Some(destination) = slot.get_mut(..value.len())
                {
                    destination.copy_from_slice(value);
                }
            }
        }
        return Ok(old);
    }
}
