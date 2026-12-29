//! What a place has to hold to be kept, made ready for each kind of number, because it is
//! asked some hundred million times.

use super::Candidate;
use sa_mod_manager_byte_editing::values::{Number, NumberKind};

/// A number as somebody typed it. `1.5` stands for everything that is written so when it is rounded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wanted
{
    pub number: Number,
    /// How far from it a real number may be.
    pub within: f64,
}

impl Wanted
{
    /// # Errors
    /// When `text` is no number of this kind.
    pub fn parse(kind: NumberKind, text: &str) -> Result<Self, String>
    {
        let number = kind.parse(text)?;
        let digits = text.trim().split_once('.').map_or(0, |(_, behind)| return behind.chars().take_while(char::is_ascii_digit).count());
        let is_exact = !kind.is_real() || text.contains(['e', 'E']);
        let places = i32::try_from(digits).unwrap_or(0).saturating_neg();
        let within = if is_exact { 0.0 } else { 0.5 * 10_f64.powi(places) };
        return Ok(Self { number, within });
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Condition
{
    /// Any value: remember everything, to compare with it later.
    Unknown,
    Is(Wanted),
    IsNot(Wanted),
    Above(Wanted),
    Below(Wanted),
    Between(Wanted, Wanted),
    Changed,
    Unchanged,
    Increased,
    Decreased,
    IncreasedBy(Wanted),
    DecreasedBy(Wanted),
}

impl Condition
{
    /// Read a condition as people write it: `100`, `!=100`, `>5`, `<5`, `10..20`, `unknown`, `changed`,
    /// `same`, `up`, `down`, `up:5` and `down:5`.
    ///
    /// # Errors
    /// When the number in it is none of this kind.
    pub fn parse(kind: NumberKind, text: &str) -> Result<Self, String>
    {
        let text = text.trim();
        let wanted = |text: &str| return Wanted::parse(kind, text);
        if let Some((least, most)) = text.split_once("..")
        {
            return Ok(Self::Between(wanted(least)?, wanted(most)?));
        }
        for (sign, condition) in [("!=", Self::IsNot as fn(Wanted) -> Self), (">", Self::Above), ("<", Self::Below), ("up:", Self::IncreasedBy), ("down:", Self::DecreasedBy)]
        {
            if let Some(number) = text.strip_prefix(sign)
            {
                return wanted(number).map(condition);
            }
        }
        return match text
        {
            "unknown" => Ok(Self::Unknown),
            "changed" => Ok(Self::Changed),
            "same" => Ok(Self::Unchanged),
            "up" => Ok(Self::Increased),
            "down" => Ok(Self::Decreased),
            number => wanted(number).map(Self::Is),
        };
    }

    /// The same for numbers that are kept `factor` times as large, as money is that is kept in cents. This one has to
    /// be read as `f64`, and `kind` is what the numbers are kept as.
    #[must_use]
    pub fn times(&self, kind: NumberKind, factor: u32) -> Self
    {
        let larger = |wanted: &Wanted| {
            let number = wanted.number.as_f64() * f64::from(factor);
            if kind.is_real()
            {
                return Wanted { number: Number::Double(number), within: wanted.within * f64::from(factor) };
            }
            #[expect(clippy::cast_possible_truncation, reason = "what is too large for the kind is refused later")]
            return Wanted { number: Number::Whole(number.round() as i128), within: 0.0 };
        };
        return match self
        {
            Self::Is(wanted) => Self::Is(larger(wanted)),
            Self::IsNot(wanted) => Self::IsNot(larger(wanted)),
            Self::Above(wanted) => Self::Above(larger(wanted)),
            Self::Below(wanted) => Self::Below(larger(wanted)),
            Self::Between(least, most) => Self::Between(larger(least), larger(most)),
            Self::IncreasedBy(wanted) => Self::IncreasedBy(larger(wanted)),
            Self::DecreasedBy(wanted) => Self::DecreasedBy(larger(wanted)),
            other => other.clone(),
        };
    }

    #[must_use]
    pub fn needs_earlier(&self) -> bool
    {
        return matches!(self, Self::Changed | Self::Unchanged | Self::Increased | Self::Decreased | Self::IncreasedBy(_) | Self::DecreasedBy(_));
    }
}

/// A condition for one kind of number, to be asked for one value after the other.
#[derive(Clone, Copy, Debug)]
pub struct Check
{
    /// Nothing when every value will do.
    test: Option<Test>,
}

impl Check
{
    /// # Errors
    /// When the number that is asked for does not fit into the kind.
    pub fn new(kind: NumberKind, condition: &Condition) -> Result<Self, String>
    {
        let test = if *condition == Condition::Unknown { None } else { Some(Test::of(kind, condition)?) };
        return Ok(Self { test });
    }

    /// Whether it holds. Both values begin with their lowest byte, and zeros stand behind a shorter one.
    #[must_use]
    pub fn holds(&self, now: [u8; 8], before: [u8; 8]) -> bool
    {
        return self.test.is_none_or(|test| return test.holds(now, before));
    }
}

/// A condition for one kind of number.
#[derive(Clone, Copy, Debug)]
pub(super) enum Test
{
    U8(Ask<u8>),
    I8(Ask<i8>),
    U16(Ask<u16>),
    I16(Ask<i16>),
    U32(Ask<u32>),
    I32(Ask<i32>),
    U64(Ask<u64>),
    I64(Ask<i64>),
    F32(Ask<f32>),
    F64(Ask<f64>),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Ask<Value>
{
    /// From the first to the second, both with it.
    Within(Value, Value),
    Outside(Value, Value),
    Above(Value),
    Below(Value),
    Changed,
    Unchanged,
    Increased,
    Decreased,
    /// It grew by something between these two.
    Grew(Value, Value),
    Shrank(Value, Value),
}

pub(super) trait Value: Copy + PartialOrd
{
    const LENGTH: usize;
    fn read(bytes: &[u8]) -> Option<Self>;
    fn less(self, other: Self) -> Self;
    fn from_number(number: f64, whole: Option<i128>) -> Option<Self>;
    /// Not a number, or so large that nobody keeps such a value.
    fn is_senseless(self) -> bool;
}

macro_rules! whole_value {
    ($($kind:ty),*) => {
        $(impl Value for $kind
        {
            const LENGTH: usize = std::mem::size_of::<$kind>();

            fn read(bytes: &[u8]) -> Option<Self>
            {
                return bytes.first_chunk().map(|bytes| return Self::from_le_bytes(*bytes));
            }

            fn less(self, other: Self) -> Self
            {
                return self.wrapping_sub(other);
            }

            fn from_number(_: f64, whole: Option<i128>) -> Option<Self>
            {
                return Self::try_from(whole?).ok();
            }

            fn is_senseless(self) -> bool
            {
                return false;
            }
        })*
    };
}

whole_value!(u8, i8, u16, i16, u32, i32, u64, i64);

impl Value for f32
{
    const LENGTH: usize = 4;

    fn read(bytes: &[u8]) -> Option<Self>
    {
        return bytes.first_chunk().map(|bytes| return Self::from_le_bytes(*bytes));
    }

    fn less(self, other: Self) -> Self
    {
        return self - other;
    }

    fn from_number(number: f64, _: Option<i128>) -> Option<Self>
    {
        #[expect(clippy::cast_possible_truncation, reason = "the narrower number is what is asked for")]
        return Some(number as Self);
    }

    fn is_senseless(self) -> bool
    {
        return !self.is_finite();
    }
}

impl Value for f64
{
    const LENGTH: usize = 8;

    fn read(bytes: &[u8]) -> Option<Self>
    {
        return bytes.first_chunk().map(|bytes| return Self::from_le_bytes(*bytes));
    }

    fn less(self, other: Self) -> Self
    {
        return self - other;
    }

    fn from_number(number: f64, _: Option<i128>) -> Option<Self>
    {
        return Some(number);
    }

    fn is_senseless(self) -> bool
    {
        return !self.is_finite();
    }
}

impl<Own: Value> Ask<Own>
{
    fn of(condition: &Condition) -> Result<Self, String>
    {
        let low = |wanted: &Wanted| return Own::from_number(wanted.number.as_f64() - wanted.within, wanted.number.as_whole());
        let high = |wanted: &Wanted| return Own::from_number(wanted.number.as_f64() + wanted.within, wanted.number.as_whole());
        let exact = |wanted: &Wanted| return Own::from_number(wanted.number.as_f64(), wanted.number.as_whole());
        let ask = match condition
        {
            Condition::Is(wanted) => low(wanted).zip(high(wanted)).map(|(low, high)| return Self::Within(low, high)),
            Condition::IsNot(wanted) => low(wanted).zip(high(wanted)).map(|(low, high)| return Self::Outside(low, high)),
            Condition::Above(wanted) => exact(wanted).map(Self::Above),
            Condition::Below(wanted) => exact(wanted).map(Self::Below),
            Condition::Between(least, most) => exact(least).zip(exact(most)).map(|(least, most)| return Self::Within(least, most)),
            Condition::Changed => Some(Self::Changed),
            Condition::Unchanged => Some(Self::Unchanged),
            Condition::Increased => Some(Self::Increased),
            Condition::Decreased => Some(Self::Decreased),
            Condition::IncreasedBy(wanted) => low(wanted).zip(high(wanted)).map(|(low, high)| return Self::Grew(low, high)),
            Condition::DecreasedBy(wanted) => low(wanted).zip(high(wanted)).map(|(low, high)| return Self::Shrank(low, high)),
            Condition::Unknown => None,
        };
        return ask.ok_or_else(|| return "the number does not fit into what is looked for".to_string());
    }

    #[inline]
    fn holds(self, now: Own, before: Own) -> bool
    {
        return match self
        {
            Self::Within(least, most) => now >= least && now <= most,
            Self::Outside(least, most) => now < least || now > most,
            Self::Above(than) => now > than,
            Self::Below(than) => now < than,
            Self::Changed => now != before && !now.is_senseless(),
            Self::Unchanged => now == before,
            Self::Increased => now > before,
            Self::Decreased => now < before,
            Self::Grew(least, most) => now >= before && now.less(before) >= least && now.less(before) <= most,
            Self::Shrank(least, most) => now <= before && before.less(now) >= least && before.less(now) <= most,
        };
    }

    /// The places of a stretch where it holds. `own` bytes belong to the stretch; what is behind them only to numbers that begin before.
    fn places(self, now: &[u8], before: Option<&[u8]>, at: u64, alignment: u64, own: usize) -> Vec<Candidate>
    {
        let step = usize::try_from(alignment).unwrap_or(1).max(1);
        let first = usize::try_from(at.next_multiple_of(alignment.max(1)).saturating_sub(at)).unwrap_or(0);
        let mut places = Vec::new();
        for index in (first..own).step_by(step)
        {
            let Some(value) = now.get(index..).and_then(Own::read) else
            {
                break;
            };
            let earlier = match before
            {
                Some(before) => before.get(index..).and_then(Own::read).unwrap_or(value),
                None => value,
            };
            if self.holds(value, earlier)
            {
                let eight = |from: &[u8]| {
                    let mut eight = [0_u8; 8];
                    for (into, byte) in eight.iter_mut().take(Own::LENGTH).zip(from.iter().skip(index))
                    {
                        *into = *byte;
                    }
                    return eight;
                };
                let place = at.saturating_add(u64::try_from(index).unwrap_or(u64::MAX));
                places.push(Candidate { at: place, before: eight(now), first: eight(before.unwrap_or(now)) });
            }
        }
        return places;
    }

    fn holds_bytes(self, now: [u8; 8], before: [u8; 8]) -> bool
    {
        return Own::read(&now).zip(Own::read(&before)).is_some_and(|(now, before)| return self.holds(now, before));
    }
}

/// Do the same for whatever kind of number a test is for.
macro_rules! for_each_kind {
    ($test:expr, $ask:ident => $act:expr) => {
        match $test
        {
            Test::U8($ask) => $act,
            Test::I8($ask) => $act,
            Test::U16($ask) => $act,
            Test::I16($ask) => $act,
            Test::U32($ask) => $act,
            Test::I32($ask) => $act,
            Test::U64($ask) => $act,
            Test::I64($ask) => $act,
            Test::F32($ask) => $act,
            Test::F64($ask) => $act,
        }
    };
}

fn length_of<Own: Value>(_: &Ask<Own>) -> usize
{
    return Own::LENGTH;
}

impl Test
{
    pub(super) fn of(kind: NumberKind, condition: &Condition) -> Result<Self, String>
    {
        return match kind
        {
            NumberKind::U8 => Ask::of(condition).map(Self::U8),
            NumberKind::I8 => Ask::of(condition).map(Self::I8),
            NumberKind::U16 => Ask::of(condition).map(Self::U16),
            NumberKind::I16 => Ask::of(condition).map(Self::I16),
            NumberKind::U32 => Ask::of(condition).map(Self::U32),
            NumberKind::I32 => Ask::of(condition).map(Self::I32),
            NumberKind::U64 => Ask::of(condition).map(Self::U64),
            NumberKind::I64 => Ask::of(condition).map(Self::I64),
            NumberKind::F32 => Ask::of(condition).map(Self::F32),
            NumberKind::F64 => Ask::of(condition).map(Self::F64),
            NumberKind::U24 | NumberKind::I24 | NumberKind::F16 => Err(format!("no program keeps a {} by itself in its memory; look for one of 1, 2, 4 or 8 bytes", kind.id())),
        };
    }

    pub(super) fn length(&self) -> usize
    {
        return for_each_kind!(self, ask => length_of(ask));
    }

    pub(super) fn holds(&self, now: [u8; 8], before: [u8; 8]) -> bool
    {
        return for_each_kind!(self, ask => ask.holds_bytes(now, before));
    }
}

pub(super) fn with_test(test: &Test, now: &[u8], before: Option<&[u8]>, at: u64, alignment: u64, own: usize) -> Vec<Candidate>
{
    return for_each_kind!(test, ask => ask.places(now, before, at, alignment, own));
}
