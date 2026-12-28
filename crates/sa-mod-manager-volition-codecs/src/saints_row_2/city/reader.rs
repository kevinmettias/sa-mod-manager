//! Reading a file of the city from its start to its end.

use crate::{read_u16, read_u32};

/// Three numbers of four bytes: a place, or a direction.
pub(super) const POINT_BYTES: usize = 12;

/// Bytes, and how far they are read. Everything past their end is an error, so a file
/// that is cut short or not of this kind is refused and never read as something else.
pub(super) struct Reader<'file>
{
    bytes: &'file [u8],
    at: usize,
}

impl<'file> Reader<'file>
{
    pub(super) fn new(bytes: &'file [u8]) -> Self
    {
        return Self { bytes, at: 0 };
    }

    pub(super) fn u16(&mut self) -> Result<u16, String>
    {
        let number = read_u16(self.bytes, self.at).ok_or_else(|| return self.too_short())?;
        self.at = self.at.saturating_add(2);
        return Ok(number);
    }

    pub(super) fn u32(&mut self) -> Result<u32, String>
    {
        let number = read_u32(self.bytes, self.at).ok_or_else(|| return self.too_short())?;
        self.at = self.at.saturating_add(4);
        return Ok(number);
    }

    /// How many of something follow, or how many bytes.
    pub(super) fn count(&mut self) -> Result<usize, String>
    {
        let number = self.u32()?;
        return usize::try_from(number).map_err(|_| return self.too_short());
    }

    pub(super) fn point(&mut self) -> Result<[f32; 3], String>
    {
        let bytes = self.bytes.get(self.at..).unwrap_or_default();
        let point = point_at(bytes).ok_or_else(|| return self.too_short())?;
        self.at = self.at.saturating_add(POINT_BYTES);
        return Ok(point);
    }

    /// Pass over `count` things of `each` bytes.
    pub(super) fn skip(&mut self, count: usize, each: usize) -> Result<(), String>
    {
        let end = count.checked_mul(each).and_then(|length| return self.at.checked_add(length));
        self.at = end.filter(|end| return *end <= self.bytes.len()).ok_or_else(|| return self.too_short())?;
        return Ok(());
    }

    /// Go on at the next multiple of `each`.
    pub(super) fn align(&mut self, each: usize)
    {
        self.at = self.at.checked_next_multiple_of(each).unwrap_or(usize::MAX);
    }

    /// A text that ends with a zero.
    pub(super) fn text(&mut self) -> Result<&'file str, String>
    {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        let length = rest.iter().position(|byte| return *byte == 0).ok_or_else(|| return self.too_short())?;
        let text = rest.get(..length).and_then(|text| return std::str::from_utf8(text).ok());
        self.at = self.at.saturating_add(length).saturating_add(1);
        return text.ok_or_else(|| return format!("the name before byte {} is no text", self.at));
    }

    fn too_short(&self) -> String
    {
        return format!("the file ends within what begins at byte {}", self.at);
    }
}

/// The point that begins a run of bytes.
pub(super) fn point_at(bytes: &[u8]) -> Option<[f32; 3]>
{
    let [first, second, third] = bytes.first_chunk::<POINT_BYTES>()?.as_chunks::<4>().0 else
    {
        return None;
    };
    return Some([*first, *second, *third].map(f32::from_le_bytes));
}
