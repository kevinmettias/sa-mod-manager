//! Numbers of every width, whole or with a fraction, with either end first.

use super::parse_whole;
use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Endian
{
    #[default]
    Little,
    Big,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumberKind
{
    U8,
    I8,
    U16,
    I16,
    U24,
    I24,
    U32,
    I32,
    U64,
    I64,
    F16,
    F32,
    F64,
}

/// A number that was read. A `f32` keeps its own width, so that it is written the short way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number
{
    Whole(i128),
    Single(f32),
    Double(f64),
}

impl Number
{
    #[must_use]
    pub fn as_f64(self) -> f64
    {
        return match self
        {
            // A place in the game or an amount is far below where this rounds.
            #[expect(clippy::cast_precision_loss, reason = "an f64 is asked for")]
            Self::Whole(number) => number as f64,
            Self::Single(number) => f64::from(number),
            Self::Double(number) => number,
        };
    }

    #[must_use]
    pub fn as_whole(self) -> Option<i128>
    {
        return match self
        {
            Self::Whole(number) => Some(number),
            Self::Single(_) | Self::Double(_) => None,
        };
    }
}

impl fmt::Display for Number
{
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            Self::Whole(number) => write!(into, "{number}"),
            Self::Single(number) if is_far(f64::from(*number)) => write!(into, "{number:e}"),
            Self::Single(number) => write!(into, "{number}"),
            Self::Double(number) if is_far(*number) => write!(into, "{number:e}"),
            Self::Double(number) => write!(into, "{number}"),
        };
    }
}

/// Whether a number takes a row of zeros to write out.
fn is_far(number: f64) -> bool
{
    let size = number.abs();
    return size.is_finite() && size > 0.0 && !(1e-6..1e16).contains(&size);
}

/// A half has 5 bits for the exponent and 10 for the rest.
const HALF_REST_BITS: u32 = 10;
const HALF_REST: u16 = 0x03FF;
const HALF_EXPONENTS: u16 = 0x1F;

fn half_to_single(bits: u16) -> f32
{
    let sign = if bits >> 15 == 0 { 1.0 } else { -1.0 };
    let exponent = (bits >> HALF_REST_BITS) & HALF_EXPONENTS;
    let rest = f32::from(bits & HALF_REST) / 1024.0;
    let size = match exponent
    {
        0 => rest * 2.0_f32.powi(-14),
        HALF_EXPONENTS if rest > 0.0 => f32::NAN,
        HALF_EXPONENTS => f32::INFINITY,
        _ => (1.0 + rest) * 2.0_f32.powi(i32::from(exponent).saturating_sub(15)),
    };
    return sign * size;
}

/// The half that is nearest to `number`.
fn single_to_half(number: f32) -> u16
{
    let sign = if number.is_sign_negative() { 0x8000 } else { 0 };
    if number.is_nan()
    {
        return sign | 0x7E00;
    }
    // Halves lie in the order of their bits, so the nearest is found by halving.
    let size = number.abs();
    let (mut low, mut high) = (0_u16, 0x7C00_u16);
    while high.saturating_sub(low) > 1
    {
        let middle = low.midpoint(high);
        if half_to_single(middle) <= size
        {
            low = middle;
        }
        else
        {
            high = middle;
        }
    }
    let above = if high == 0x7C00 { 65_536.0 } else { half_to_single(high) };
    let is_nearer_above = above - size < size - half_to_single(low);
    return sign | if is_nearer_above || size >= 65_520.0 { high } else { low };
}

impl NumberKind
{
    pub const ALL: [Self; 13] = [
        Self::U8, Self::I8, Self::U16, Self::I16, Self::U24, Self::I24, Self::U32, Self::I32, Self::U64, Self::I64, Self::F16,
        Self::F32, Self::F64,
    ];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::U8 => "u8",
            Self::I8 => "i8",
            Self::U16 => "u16",
            Self::I16 => "i16",
            Self::U24 => "u24",
            Self::I24 => "i24",
            Self::U32 => "u32",
            Self::I32 => "i32",
            Self::U64 => "u64",
            Self::I64 => "i64",
            Self::F16 => "f16",
            Self::F32 => "f32",
            Self::F64 => "f64",
        };
    }

    /// The kind with this name, or with the name other tools give it.
    #[must_use]
    pub fn from_id(name: &str) -> Option<Self>
    {
        // dispatch-table: allow: the names of a fixed vocabulary
        return Some(match name
        {
            "byte" | "ubyte" | "uchar" => Self::U8,
            "s8" | "sbyte" | "char" => Self::I8,
            "ushort" | "word" => Self::U16,
            "s16" | "short" => Self::I16,
            "s24" => Self::I24,
            "uint" | "dword" => Self::U32,
            "s32" | "int" => Self::I32,
            "ulong" | "qword" => Self::U64,
            "s64" | "long" => Self::I64,
            "half" => Self::F16,
            "float" => Self::F32,
            "double" => Self::F64,
            _ => return Self::ALL.into_iter().find(|kind| return kind.id() == name),
        });
    }

    #[must_use]
    pub fn length(self) -> usize
    {
        return match self
        {
            Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 | Self::F16 => 2,
            Self::U24 | Self::I24 => 3,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::U64 | Self::I64 | Self::F64 => 8,
        };
    }

    #[must_use]
    pub fn is_real(self) -> bool
    {
        return matches!(self, Self::F16 | Self::F32 | Self::F64);
    }

    #[must_use]
    pub fn is_signed(self) -> bool
    {
        return matches!(self, Self::I8 | Self::I16 | Self::I24 | Self::I32 | Self::I64) || self.is_real();
    }

    /// The least and the largest whole number of this kind. A real one has none.
    #[must_use]
    pub fn limits(self) -> Option<(i128, i128)>
    {
        if self.is_real()
        {
            return None;
        }
        let bits = u32::try_from(self.length()).unwrap_or(8).saturating_mul(8);
        let count = 1_i128.checked_shl(bits)?;
        let half = count / 2;
        return Some(if self.is_signed() { (half.saturating_neg(), half.saturating_sub(1)) } else { (0, count.saturating_sub(1)) });
    }

    /// The number that the first of `bytes` are.
    #[must_use]
    pub fn decode(self, bytes: &[u8], endian: Endian) -> Option<Number>
    {
        let own = bytes.get(..self.length())?;
        let mut eight = [0_u8; 8];
        for (into, byte) in eight.iter_mut().zip(ordered(own, endian))
        {
            *into = byte;
        }
        let raw = u64::from_le_bytes(eight);
        return Some(match self
        {
            Self::F16 => Number::Single(half_to_single(u16::try_from(raw).ok()?)),
            Self::F32 => Number::Single(f32::from_bits(u32::try_from(raw).ok()?)),
            Self::F64 => Number::Double(f64::from_bits(raw)),
            _ => {
                let (_, most) = self.limits()?;
                let whole = i128::from(raw);
                let count = most.saturating_add(1).saturating_mul(2);
                Number::Whole(if self.is_signed() && whole > most { whole.saturating_sub(count) } else { whole })
            }
        });
    }

    /// The bytes of `number`.
    ///
    /// # Errors
    /// When it does not fit.
    pub fn encode(self, number: Number, endian: Endian) -> Result<Vec<u8>, String>
    {
        let raw: [u8; 8] = match self
        {
            #[expect(clippy::cast_possible_truncation, reason = "the narrower number is what is asked for")]
            Self::F16 => u64::from(single_to_half(number.as_f64() as f32)).to_le_bytes(),
            Self::F32 => match number
            {
                Number::Single(single) => u64::from(single.to_bits()).to_le_bytes(),
                #[expect(clippy::cast_possible_truncation, reason = "the narrower number is what is asked for")]
                other => u64::from((other.as_f64() as f32).to_bits()).to_le_bytes(),
            },
            Self::F64 => number.as_f64().to_le_bytes(),
            _ => {
                let whole = number.as_whole().ok_or_else(|| return format!("{number} is no whole number, which a {} is", self.id()))?;
                let (least, most) = self.limits().unwrap_or_default();
                if !(least..=most).contains(&whole)
                {
                    return Err(format!("{whole} does not fit into a {}, which goes from {least} to {most}", self.id()));
                }
                *whole.to_le_bytes().first_chunk().unwrap_or(&[0; 8])
            }
        };
        return Ok(ordered(raw.get(..self.length()).unwrap_or_default(), endian).collect());
    }

    /// The number of this kind that `text` writes.
    ///
    /// # Errors
    /// When it is none, or does not fit.
    pub fn parse(self, text: &str) -> Result<Number, String>
    {
        let text = text.trim();
        if !self.is_real()
        {
            let whole = parse_whole(text)?;
            self.encode(Number::Whole(whole), Endian::Little)?;
            return Ok(Number::Whole(whole));
        }
        if self == Self::F64
        {
            return text.parse().map(Number::Double).map_err(|_| return format!("`{text}` is no number"));
        }
        return text.parse().map(Number::Single).map_err(|_| return format!("`{text}` is no number"));
    }
}

/// `bytes` with the little end first, or the other way round.
fn ordered(bytes: &[u8], endian: Endian) -> impl Iterator<Item = u8>
{
    let last = bytes.len().saturating_sub(1);
    return (0..bytes.len()).filter_map(move |index| {
        return bytes.get(if endian == Endian::Little { index } else { last.saturating_sub(index) }).copied();
    });
}
