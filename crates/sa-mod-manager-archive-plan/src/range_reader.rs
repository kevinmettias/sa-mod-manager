//! Bounded reads of an archive that may be larger than memory.

use std::io::{Read, Seek, SeekFrom};

/// Reads ranges of one archive. A range past the end is refused before memory
/// is reserved for it, so a damaged length cannot exhaust a sandbox.
pub struct RangeReader<R>
{
    input: R,
    length: u64,
}

impl<R: Read + Seek> RangeReader<R>
{
    /// `length` is the archive's size, taken from its metadata: not every
    /// sandboxed file can seek from its end.
    pub fn new(input: R, length: u64) -> Self
    {
        return Self { input, length };
    }

    pub fn length(&self) -> u64
    {
        return self.length;
    }

    /// # Errors
    /// When the range is past the end of the archive or cannot be read.
    pub fn read(&mut self, offset: u64, length: u64) -> Result<Vec<u8>, String>
    {
        let end = offset
            .checked_add(length)
            .ok_or_else(|| return "a range in the archive overflows".to_string())?;
        if end > self.length
        {
            return Err(format!(
                "bytes {offset}..{end} are past the end of the archive ({} bytes)",
                self.length
            ));
        }
        let length = usize::try_from(length)
            .map_err(|_| return "a range in the archive is too large to read".to_string())?;
        let mut bytes = vec![0u8; length];
        self.input
            .seek(SeekFrom::Start(offset))
            .and_then(|_| return self.input.read_exact(&mut bytes))
            .map_err(|error| return format!("read {length} bytes at {offset}: {error}"))?;
        return Ok(bytes);
    }
}

/// The little-endian 32-bit field at `offset`.
///
/// # Errors
/// When the bytes end before the field does.
pub fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String>
{
    return offset
        .checked_add(4)
        .and_then(|end| return bytes.get(offset..end))
        .and_then(|field| return field.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| return format!("the archive ends inside the field at byte {offset}"));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::io::Cursor;

    #[test]
    fn a_range_past_the_end_is_refused_before_memory_is_reserved()
    {
        let mut reader = RangeReader::new(Cursor::new(vec![1u8, 2, 3, 4]), 4);
        assert_eq!(reader.read(1, 2), Ok(vec![2, 3]));
        assert!(reader.read(0, u64::MAX).is_err());
        assert!(reader.read(4, 1).is_err());
        assert_eq!(read_u32(&[1, 0, 0, 0], 0), Ok(1));
        assert!(read_u32(&[1, 0, 0, 0], 1).is_err());
    }
}
