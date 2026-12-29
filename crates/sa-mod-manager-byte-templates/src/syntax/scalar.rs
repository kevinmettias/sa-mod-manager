//! The plain things a field can be: a number, a character, a yes or no.

use sa_mod_manager_byte_editing::values::{Endian, NumberKind, TextKind, ValueKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scalar
{
    Whole { bytes: u8, is_signed: bool },
    Real { bytes: u8 },
    Flag,
    Character { bytes: u8 },
}

impl Scalar
{
    pub fn unsigned(bytes: u8) -> Self
    {
        return Self::Whole { bytes, is_signed: false };
    }

    pub fn signed(bytes: u8) -> Self
    {
        return Self::Whole { bytes, is_signed: true };
    }

    pub fn length(self) -> u64
    {
        return match self
        {
            Self::Whole { bytes, .. } | Self::Real { bytes } | Self::Character { bytes } => u64::from(bytes),
            Self::Flag => 1,
        };
    }

    pub fn is_character(self) -> bool
    {
        return matches!(self, Self::Character { .. });
    }

    /// The kind of number, unless it is one of a width that few things have.
    pub fn number_kind(self) -> Option<NumberKind>
    {
        return Some(match self
        {
            Self::Whole { bytes, is_signed } => match (bytes, is_signed)
            {
                (1, false) => NumberKind::U8,
                (1, true) => NumberKind::I8,
                (2, false) => NumberKind::U16,
                (2, true) => NumberKind::I16,
                (3, false) => NumberKind::U24,
                (3, true) => NumberKind::I24,
                (4, false) => NumberKind::U32,
                (4, true) => NumberKind::I32,
                (8, false) => NumberKind::U64,
                (8, true) => NumberKind::I64,
                _ => return None,
            },
            Self::Real { bytes: 2 } => NumberKind::F16,
            Self::Real { bytes: 4 } => NumberKind::F32,
            Self::Real { .. } => NumberKind::F64,
            Self::Flag | Self::Character { bytes: 1 } => NumberKind::U8,
            Self::Character { .. } => NumberKind::U16,
        });
    }

    /// What somebody who shows or writes the value needs to know. A number of a width that
    /// there is no kind for is only its bytes.
    pub fn value_kind(self, endian: Endian) -> ValueKind
    {
        return match self
        {
            // One byte alone is no UTF-8 when it is above 127.
            Self::Character { bytes: 1 } => ValueKind::Text(TextKind::Latin),
            Self::Character { bytes } => ValueKind::Text(text_kind(bytes, endian)),
            _ => self.number_kind().map_or(ValueKind::Bytes, |kind| return ValueKind::Number(kind, endian)),
        };
    }

    /// `number` as this keeps it: what does not fit falls off at the top.
    pub fn wrap(self, number: i128) -> i128
    {
        let Self::Whole { bytes, is_signed } = self else
        {
            return number;
        };
        let spare = 128_u32.saturating_sub(u32::from(bytes).saturating_mul(8));
        let raised = number.checked_shl(spare).unwrap_or_default();
        return if is_signed
        {
            raised.checked_shr(spare).unwrap_or_default()
        }
        else
        {
            raised.cast_unsigned().checked_shr(spare).unwrap_or_default().cast_signed()
        };
    }
}

/// How a row of characters of this width is read.
pub(crate) fn text_kind(bytes: u8, endian: Endian) -> TextKind
{
    return match (bytes, endian)
    {
        (1, _) => TextKind::Utf8,
        (_, Endian::Little) => TextKind::Utf16,
        (_, Endian::Big) => TextKind::Utf16Big,
    };
}
