//! Giving a packed part of a file another content. It gets another length by that, and what stands around it says how
//! long it is, so that has to change as well.

use super::unpacking::gzip_header;
use super::kinds::Look;
use super::{InnerFile, WINDOW};
use crate::digest::{DigestKind, digests};
use crate::source::ByteSource;
use miniz_oxide::deflate::{compress_to_vec, compress_to_vec_zlib};
use std::ops::Range;

/// The length of a part is told in the bytes right before it, or at the beginning of the file.
const BEFORE: u64 = 64;
const BEGINNING: u64 = 256;
/// A smaller number is too likely to be something else.
const SMALLEST_LENGTH: u64 = 64;

/// What a number in a file is the length of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthOf
{
    /// Of the part as it is packed.
    Packed,
    /// Of what is in it.
    Content,
    /// Of the whole file.
    File,
}

/// A number of four bytes that says a length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LengthField
{
    pub at: u64,
    pub is_big: bool,
    pub of: LengthOf,
}

/// What has to change in a file for a packed part to have another content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Repacked
{
    /// In ascending order, as [`crate::document::Document::replace_all`] takes them.
    pub changes: Vec<(Range<u64>, Vec<u8>)>,
    /// The lengths that are among them.
    pub lengths: Vec<LengthField>,
}

/// Pack `content` the way `part` is packed, in its place.
///
/// # Errors
/// When the part is not packed, or cannot be read any more.
pub fn repack(source: &dyn ByteSource, part: &InnerFile, content: &[u8]) -> Result<Repacked, String>
{
    let packed = part.packed.ok_or_else(|| return format!("the {} at {:#x} is not packed", part.name.to_lowercase(), part.at))?;
    let bytes = if packed.has_file_header { gzip_of(source, part, content)? } else { zlib_of(source, part, content)? };
    let length = |bytes: &[u8]| return u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let (old_end, new_length) = (part.at.saturating_add(part.length), length(&bytes));
    let (taken, added) = rest_of_the_room(source, old_end, part.length, new_length);
    let file_length = source.end().saturating_sub(part.length).saturating_sub(taken).saturating_add(new_length).saturating_add(added);
    let mut bytes = bytes;
    bytes.resize(bytes.len().saturating_add(usize::try_from(added).unwrap_or(0)), 0);
    let wanted = [(LengthOf::Packed, part.length, new_length), (LengthOf::Content, packed.length, length(content)), (LengthOf::File, source.end(), file_length)];
    let mut repacked = Repacked::default();
    let near = part.at.saturating_sub(BEFORE)..part.at;
    let far = 0..part.at.min(BEGINNING).min(near.start);
    let mut at = far.start;
    while at < part.at
    {
        // What stands between the beginning and the bytes before the part is content, and no length of it.
        if at >= far.end
        {
            at = at.max(near.start);
        }
        let field = field_at(source, at, part.at, &wanted);
        let Some((field, value)) = field else
        {
            at = at.saturating_add(1);
            continue;
        };
        repacked.changes.push((at..at.saturating_add(4), value.to_vec()));
        repacked.lengths.push(field);
        at = at.saturating_add(4);
    }
    repacked.changes.push((part.at..old_end.saturating_add(taken), bytes));
    return Ok(repacked);
}

/// A file with empty room behind the part mostly has a fixed length, and keeps it: how many zeros the part takes from
/// there when it grows, and how many it leaves when it shrinks.
fn rest_of_the_room(source: &dyn ByteSource, from: u64, old: u64, new: u64) -> (u64, u64)
{
    let mut zeros = 0_u64;
    let mut at = from;
    while at < source.end()
    {
        let bytes = source.bytes_up_to(at, WINDOW);
        let count = bytes.iter().take_while(|byte| return **byte == 0).count();
        zeros = zeros.saturating_add(u64::try_from(count).unwrap_or(0));
        if count < bytes.len() || bytes.is_empty()
        {
            // Something else stands behind them, so they are no empty end.
            return (0, 0);
        }
        at = at.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
    }
    if zeros == 0
    {
        return (0, 0);
    }
    return (new.saturating_sub(old).min(zeros), old.saturating_sub(new));
}

/// The length that stands at a place, and what it becomes.
fn field_at(source: &dyn ByteSource, at: u64, before: u64, wanted: &[(LengthOf, u64, u64); 3]) -> Option<(LengthField, [u8; 4])>
{
    let bytes: [u8; 4] = source.bytes(at, 4).filter(|_| return at.saturating_add(4) <= before)?.try_into().ok()?;
    for (is_big, number) in [(false, u32::from_le_bytes(bytes)), (true, u32::from_be_bytes(bytes))]
    {
        let meant = wanted.iter().find(|(_, old, _)| return *old == u64::from(number) && *old >= SMALLEST_LENGTH);
        if let Some((of, old, new)) = meant.filter(|(_, old, new)| return old != new)
        {
            debug_assert!(old != new, "one that stays needs no change");
            let new = u32::try_from(*new).ok()?;
            return Some((LengthField { at, is_big, of: *of }, if is_big { new.to_be_bytes() } else { new.to_le_bytes() }));
        }
    }
    return None;
}

fn zlib_of(source: &dyn ByteSource, part: &InnerFile, content: &[u8]) -> Result<Vec<u8>, String>
{
    let kind = source.bytes(part.at, 2).and_then(|bytes| return bytes.last().copied()).ok_or_else(|| return format!("nothing can be read at {:#x}", part.at))?;
    // The second byte says how hard it was packed.
    let level = match kind
    {
        0x01 => 1,
        0x5E => 5,
        0xDA => 9,
        _ => 6,
    };
    let mut packed = compress_to_vec_zlib(content, level);
    // Some games compare the first two bytes. Any of the four is right, as each fits the first byte.
    if let Some(second) = packed.get_mut(1)
    {
        *second = kind;
    }
    return Ok(packed);
}

fn gzip_of(source: &dyn ByteSource, part: &InnerFile, content: &[u8]) -> Result<Vec<u8>, String>
{
    let look = Look { source, at: part.at };
    let (length, _) = gzip_header(&look).ok_or_else(|| return format!("the packed file at {:#x} has no header any more", part.at))?;
    let mut packed = look.up_to(0, usize::try_from(length).unwrap_or(0));
    packed.extend(compress_to_vec(content, 6));
    let sum = digests(&content, 0..content.end(), &[DigestKind::Crc32])?;
    let sum = sum.first().and_then(|(_, text)| return u32::from_str_radix(text, 16).ok()).unwrap_or(0);
    packed.extend(sum.to_le_bytes());
    packed.extend(u32::try_from(content.end() & 0xFFFF_FFFF).unwrap_or(0).to_le_bytes());
    return Ok(packed);
}
