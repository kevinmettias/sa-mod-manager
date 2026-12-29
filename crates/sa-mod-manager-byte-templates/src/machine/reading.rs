//! The bytes under a template. It asks for a few at a time and mostly for the ones that
//! come next, so whole pages are kept instead of going to the file for every number.

use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_byte_editing::values::{Endian, Number, NumberKind};
use super::values::Value;

/// The memory of a program is there or not in pages of this size, so a page is never half there.
const PAGE: u64 = 4096;
const KEPT_PAGES: usize = 64;

struct Page
{
    number: u64,
    /// Shorter where the file ends, and empty where nothing can be read.
    bytes: Vec<u8>,
}

pub(crate) struct Reader<'s>
{
    source: &'s dyn ByteSource,
    /// The bytes in place of those of the source, once a script changes them.
    own: Option<Vec<u8>>,
    end: u64,
    /// Each page has one place where it is kept, so that finding it takes no search.
    pages: Vec<Page>,
}

impl<'s> Reader<'s>
{
    pub fn new(source: &'s dyn ByteSource) -> Self
    {
        let pages = (0..KEPT_PAGES).map(|_| return Page { number: u64::MAX, bytes: Vec::new() }).collect();
        return Self { source, own: None, end: source.end(), pages };
    }

    pub fn end(&self) -> u64
    {
        return self.own.as_ref().map_or(self.end, ByteSource::end);
    }

    pub fn source(&self) -> &dyn ByteSource
    {
        return match &self.own
        {
            Some(own) => own,
            None => self.source,
        };
    }

    pub fn is_own(&self) -> bool
    {
        return self.own.is_some();
    }

    /// The bytes, to be changed. Nothing when the source cannot be read as a whole.
    pub fn own(&mut self) -> Option<&mut Vec<u8>>
    {
        if self.own.is_none()
        {
            self.own = Some(self.source.bytes(0, usize::try_from(self.end).ok()?)?);
        }
        return self.own.as_mut();
    }

    /// Reads other bytes from now on, or those of the source. Returns the ones it had of its own.
    pub fn swap(&mut self, own: Option<Vec<u8>>) -> Option<Vec<u8>>
    {
        return std::mem::replace(&mut self.own, own);
    }

    /// Fills `into` from `at` on, or says that not all of it can be read.
    pub fn read(&mut self, at: u64, into: &mut [u8]) -> bool
    {
        if let Some(own) = &self.own
        {
            return own.read(at, into);
        }
        if self.read_kept(at, into).is_some()
        {
            return true;
        }
        let last = u64::try_from(into.len()).ok().and_then(|length| return at.checked_add(length));
        return last.is_some_and(|last| return last <= self.end) && self.source.read(at, into);
    }

    fn read_kept(&mut self, at: u64, into: &mut [u8]) -> Option<()>
    {
        if into.len() > 256
        {
            return None;
        }
        let mut done = 0_usize;
        while let Some(rest) = into.get_mut(done..).filter(|rest| return !rest.is_empty())
        {
            let place = at.checked_add(u64::try_from(done).ok()?)?;
            let from = usize::try_from(place % PAGE).ok()?;
            let kept = self.page(place / PAGE)?.get(from..).filter(|kept| return !kept.is_empty())?;
            let length = kept.len().min(rest.len());
            rest.get_mut(..length)?.copy_from_slice(kept.get(..length)?);
            done = done.saturating_add(length);
        }
        return Some(());
    }

    fn page(&mut self, number: u64) -> Option<&[u8]>
    {
        let index = usize::try_from(number).ok()? % KEPT_PAGES;
        let page = self.pages.get_mut(index)?;
        if page.number != number
        {
            let start = number.checked_mul(PAGE)?;
            let length = self.end.saturating_sub(start).min(PAGE);
            page.bytes = self.source.bytes(start, usize::try_from(length).ok()?).unwrap_or_default();
            page.number = number;
        }
        return Some(&page.bytes);
    }

    pub fn bytes(&mut self, at: u64, length: usize) -> Option<Vec<u8>>
    {
        let last = at.checked_add(u64::try_from(length).ok()?)?;
        if last > self.end()
        {
            return None;
        }
        let mut bytes = vec![0; length];
        return self.read(at, &mut bytes).then_some(bytes);
    }

    /// Whether there is something at both ends of a stretch.
    pub fn is_there(&mut self, at: u64, length: u64) -> bool
    {
        let Some(last) = at.checked_add(length).filter(|last| return *last <= self.end()) else
        {
            return false;
        };
        let mut one = [0_u8];
        return length == 0 || (self.read(at, &mut one) && self.read(last.saturating_sub(1), &mut one));
    }

    /// One value of a plain type.
    pub fn scalar(&mut self, at: u64, scalar: Scalar, endian: Endian) -> Option<Value>
    {
        let mut bytes = [0_u8; 16];
        let length = usize::try_from(scalar.length()).ok()?;
        let own = bytes.get_mut(..length)?;
        if !self.read(at, own)
        {
            return None;
        }
        return Some(decode(own, scalar, endian));
    }
}

/// The same number with its bytes the other way round.
pub(crate) fn turned(value: &Value, scalar: Scalar) -> Value
{
    return decode(&encode(value, scalar, Endian::Little), scalar, Endian::Big);
}

/// The bytes that a plain type keeps a value in.
pub(crate) fn encode(value: &Value, scalar: Scalar, endian: Endian) -> Vec<u8>
{
    let number = match (value, scalar)
    {
        (_, Scalar::Real { bytes: 8 }) => u128::from(value.real().unwrap_or_default().to_bits()),
        #[expect(clippy::cast_possible_truncation, reason = "a number of this width is what is kept")]
        (_, Scalar::Real { bytes: 2 }) => {
            let half = NumberKind::F16.encode(Number::Single(value.real().unwrap_or_default() as f32), Endian::Little).unwrap_or_default();
            half.first_chunk().map_or(0, |half| return u128::from(u16::from_le_bytes(*half)))
        }
        #[expect(clippy::cast_possible_truncation, reason = "a number of this width is what is kept")]
        (_, Scalar::Real { .. }) => u128::from((value.real().unwrap_or_default() as f32).to_bits()),
        _ => value.whole().unwrap_or_default().cast_unsigned(),
    };
    let length = usize::try_from(scalar.length()).unwrap_or_default();
    let mut bytes = number.to_le_bytes().get(..length).unwrap_or_default().to_vec();
    if endian == Endian::Big
    {
        bytes.reverse();
    }
    return bytes;
}

/// What `bytes`, at most 16 of them, are as a plain type.
pub(crate) fn decode(bytes: &[u8], scalar: Scalar, endian: Endian) -> Value
{
    if let (Scalar::Real { .. }, Some(kind)) = (scalar, scalar.number_kind())
    {
        return match kind.decode(bytes, endian)
        {
            Some(Number::Single(number)) => Value::Real(f64::from(number)),
            Some(number) => Value::Real(number.as_f64()),
            None => Value::Nothing,
        };
    }
    let join = |number: u128, byte: &u8| return (number << 8) | u128::from(*byte);
    let number = match endian
    {
        Endian::Big => bytes.iter().fold(0, join),
        Endian::Little => bytes.iter().rev().fold(0, join),
    };
    return match scalar
    {
        Scalar::Flag => Value::Flag(number != 0),
        Scalar::Character { .. } => Value::Character(u32::try_from(number).unwrap_or_default()),
        _ => Value::Whole(scalar.wrap(number.cast_signed())),
    };
}
