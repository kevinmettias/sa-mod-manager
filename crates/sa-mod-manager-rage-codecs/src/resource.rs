//! RSC5 resources: a 12-byte header and one zlib stream holding the virtual
//! segment (structures) followed by the physical segment (pixel data).
//!
//! The largest known map texture inflates to 256 MB, so a resource is read as a
//! stream and never held whole.

use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

use crate::image_archive::EntryRange;
use crate::{CodecError, FileSource, read_u32};

/// `RSC` and version 5.
pub(crate) const MAGIC: u32 = 0x0543_5352;
pub(crate) const HEADER_BYTES: usize = 12;
const READ_BYTES: u64 = 64 * 1024;
const DISCARD_BYTES: usize = 32 * 1024;

/// The decoded resource header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceHeader
{
    pub kind: u32,
    pub virtual_bytes: u64,
    pub physical_bytes: u64,
}

impl ResourceHeader
{
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, CodecError>
    {
        let field = |offset: usize| {
            return read_u32(bytes, offset)
                .ok_or_else(|| CodecError::new("truncated resource header"));
        };
        if field(0)? != MAGIC
        {
            return Err(CodecError::new("not an RSC5 resource"));
        }
        let flags = field(8)?;
        return Ok(Self {
            kind: field(4)?,
            virtual_bytes: segment_bytes(flags),
            physical_bytes: segment_bytes(flags >> 15),
        });
    }
}

/// A segment size: an 11-bit count of pages, then the page size as a power of
/// two above 256 bytes.
fn segment_bytes(flags: u32) -> u64
{
    let pages = u64::from(flags & 0x7FF);
    let shift = ((flags >> 11) & 0xF).saturating_add(8);
    return pages.wrapping_shl(shift);
}

/// Reads one resource's inflated bytes in order.
pub struct ResourceReader<'a, S>
{
    source: &'a S,
    path: &'a str,
    header: ResourceHeader,
    next_offset: u64,
    end_offset: u64,
    packed: Vec<u8>,
    packed_used: usize,
    state: Box<InflateState>,
    finished: bool,
    position: u64,
}

impl<'a, S: FileSource> ResourceReader<'a, S>
{
    /// Open the resource stored at `range` of `path`.
    pub fn open(source: &'a S, path: &'a str, range: EntryRange) -> Result<Self, CodecError>
    {
        let header_bytes = u64::try_from(HEADER_BYTES).unwrap_or(0);
        if range.length < header_bytes
        {
            return Err(CodecError::new("truncated resource header"));
        }
        let header = ResourceHeader::parse(&source.read_range(path, range.offset, HEADER_BYTES)?)?;
        return Ok(Self {
            source,
            path,
            header,
            next_offset: range.offset.saturating_add(header_bytes),
            end_offset: range.offset.saturating_add(range.length),
            packed: Vec::new(),
            packed_used: 0,
            state: InflateState::new_boxed(DataFormat::Zlib),
            finished: false,
            position: 0,
        });
    }

    #[must_use]
    pub fn header(&self) -> ResourceHeader
    {
        return self.header;
    }

    /// Fill `out` with the next inflated bytes.
    pub fn read_exact(&mut self, out: &mut [u8]) -> Result<(), CodecError>
    {
        let mut filled = 0usize;
        while filled < out.len()
        {
            if self.finished
            {
                return Err(CodecError::new("the resource ends before its last texture"));
            }
            self.refill()?;
            let input = self.packed.get(self.packed_used..).unwrap_or(&[]);
            let target = out.get_mut(filled..).unwrap_or(&mut []);
            let result = inflate(&mut self.state, input, target, MZFlush::None);
            self.packed_used = self.packed_used.saturating_add(result.bytes_consumed);
            filled = filled.saturating_add(result.bytes_written);
            match result.status
            {
                Ok(MZStatus::Ok) => {}
                Ok(MZStatus::StreamEnd) => self.finished = true,
                Ok(MZStatus::NeedDict) =>
                {
                    return Err(CodecError::new("the resource needs a preset dictionary"));
                }
                // No progress is possible before more packed bytes are read.
                Err(MZError::Buf) if self.next_offset < self.end_offset => {}
                Err(err) =>
                {
                    return Err(CodecError::new(format!("inflate the resource: {err:?}")));
                }
            }
        }
        self.position = self
            .position
            .saturating_add(u64::try_from(filled).unwrap_or(u64::MAX));
        return Ok(());
    }

    /// Inflate and drop everything before `position`.
    pub fn skip_to(&mut self, position: u64) -> Result<(), CodecError>
    {
        let mut remaining = position.checked_sub(self.position).ok_or_else(|| {
            return CodecError::new("resource data must be read in ascending order");
        })?;
        let mut discard = vec![0u8; DISCARD_BYTES];
        while remaining > 0
        {
            let length = usize::try_from(remaining)
                .unwrap_or(DISCARD_BYTES)
                .min(DISCARD_BYTES);
            self.read_exact(discard.get_mut(..length).unwrap_or(&mut []))?;
            remaining = position.saturating_sub(self.position);
        }
        return Ok(());
    }

    /// Read the next packed bytes once the previous ones are used up.
    fn refill(&mut self) -> Result<(), CodecError>
    {
        if self.packed_used < self.packed.len() || self.next_offset >= self.end_offset
        {
            return Ok(());
        }
        let length = self.end_offset.saturating_sub(self.next_offset).min(READ_BYTES);
        self.packed = self.source.read_range(
            self.path,
            self.next_offset,
            usize::try_from(length).unwrap_or(0),
        )?;
        self.packed_used = 0;
        self.next_offset = self.next_offset.saturating_add(length);
        return Ok(());
    }
}
