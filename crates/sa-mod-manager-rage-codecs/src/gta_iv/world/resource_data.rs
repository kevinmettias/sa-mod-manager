//! A resource of the archives with all its bytes, and the numbers in it that say where in it
//! something lies.

use super::FilePlace;
use crate::image_archive::EntryRange;
use crate::resource::{HEADER_BYTES, ResourceHeader};
use crate::{CodecError, FileSource, read_u16, read_u32, to_usize};

/// The highest four bits of such a number say in which part of the file it is meant.
const PART: u32 = 28;
const FIRST_PART: u32 = 5;
const SECOND_PART: u32 = 6;
/// The largest file of the city has 18 megabytes.
const MOST_BYTES: u64 = 64 * 1024 * 1024;

pub(super) struct ResourceData
{
    pub(super) bytes: Vec<u8>,
    /// Where the second part begins.
    pub(super) second: usize,
}

impl ResourceData
{
    pub(super) fn read<S: FileSource>(source: &S, place: &FilePlace) -> Result<Self, CodecError>
    {
        let EntryRange { offset, length } = place.range;
        let header = ResourceHeader::parse(&source.read_range(&place.archive, offset, HEADER_BYTES)?)?;
        let behind = u64::try_from(HEADER_BYTES).unwrap_or(0);
        let packed = EntryRange { offset: offset.saturating_add(behind), length: length.saturating_sub(behind) };
        let length = header.virtual_bytes.saturating_add(header.physical_bytes);
        if length > MOST_BYTES
        {
            return Err(CodecError::new("the resource is too large"));
        }
        let size = |bytes: u64| return usize::try_from(bytes).map_err(|_| return CodecError::new("the resource is too large"));
        let bytes = source.read_unpacked(&place.archive, packed, size(length)?)?;
        let second = size(header.virtual_bytes)?;
        if bytes.len() < second
        {
            return Err(CodecError::new("the resource ends too early"));
        }
        return Ok(Self { bytes, second });
    }

    pub(super) fn number(&self, at: usize) -> Option<u32>
    {
        return read_u32(&self.bytes, at);
    }

    pub(super) fn count(&self, at: usize) -> Option<usize>
    {
        return read_u16(&self.bytes, at).map(usize::from);
    }

    /// Where the number at `at` leads to; `None` for one that leads nowhere.
    pub(super) fn follow(&self, at: usize) -> Option<usize>
    {
        let number = self.number(at)?;
        let place = to_usize(number & !(u32::MAX << PART)).ok()?;
        return match number >> PART
        {
            FIRST_PART => Some(place).filter(|place| return *place < self.second),
            SECOND_PART => self.second.checked_add(place),
            _ => None,
        };
    }

    /// Where the things of a list lie: a number leads to the numbers that lead to them, and
    /// their count is behind it.
    pub(super) fn list(&self, at: usize) -> Vec<Option<usize>>
    {
        let (Some(start), Some(count)) = (self.follow(at), at.checked_add(4).and_then(|at| return self.count(at))) else
        {
            return Vec::new();
        };
        return (0..count).map(|place| return self.follow(start.checked_add(place.checked_mul(4)?)?)).collect();
    }

    /// The text that the number at `at` leads to.
    pub(super) fn text(&self, at: usize) -> Option<String>
    {
        return Some(crate::text_until_nul(self.bytes.get(self.follow(at)?..self.second)?));
    }
}
