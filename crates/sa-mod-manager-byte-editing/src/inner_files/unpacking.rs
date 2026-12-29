//! Parts that are packed the way zlib and gzip do it.

use super::kinds::{Look, Measured};
use super::{FIRST_BYTES, Packed, ending_of};
use crate::source::ByteSource;
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

/// What is unpacked looks back no further than this.
const LOOKS_BACK: usize = 1 << 15;
/// Most places that look like a packed part are none, which shows after a few bytes.
const FIRST_LOOK: usize = 512;
const AT_ONCE: usize = 1 << 16;
/// More than this comes out of no part of a game, but of one that was made to fill the disk.
const MOST: u64 = 1 << 31;
/// Fewer bytes are not worth packing, so they are chance.
const FEWEST: u64 = 16;

pub(super) struct Unpacked
{
    /// How long the packed part is.
    pub(super) packed: u64,
    /// How much came out.
    pub(super) length: u64,
}

/// Unpack what begins there, and hand it over piece by piece. Nothing when it is no whole packed part, or when
/// `takes` says no.
pub(super) fn unpack(source: &dyn ByteSource, at: u64, has_file_header: bool, takes: &mut dyn FnMut(&[u8]) -> bool) -> Option<Unpacked>
{
    let begin = if has_file_header { gzip_header(&Look { source, at })?.0 } else { 0 };
    let kind = if has_file_header { 0 } else { inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER };
    let mut machine = Box::<DecompressorOxide>::default();
    let mut out = vec![0; LOOKS_BACK];
    let (mut read, mut length, mut into) = (begin, 0_u64, 0_usize);
    let mut count = FIRST_LOOK;
    loop
    {
        let input = source.bytes_up_to(at.saturating_add(read), count);
        let has_more = at.saturating_add(read).saturating_add(u64::try_from(input.len()).unwrap_or(0)) < source.end();
        let flags = kind | if has_more { inflate_flags::TINFL_FLAG_HAS_MORE_INPUT } else { 0 };
        let (status, taken, made) = decompress(&mut machine, &input, &mut out, into, flags);
        read = read.saturating_add(u64::try_from(taken).unwrap_or(u64::MAX));
        length = length.saturating_add(u64::try_from(made).unwrap_or(u64::MAX));
        if length > MOST || !takes(out.get(into..into.saturating_add(made))?)
        {
            return None;
        }
        into = into.saturating_add(made).checked_rem(LOOKS_BACK).unwrap_or(0);
        count = AT_ONCE;
        match status
        {
            TINFLStatus::Done => break,
            TINFLStatus::NeedsMoreInput if has_more => {}
            TINFLStatus::HasMoreOutput => {}
            _ => return None,
        }
    }
    if has_file_header
    {
        // Behind it stand a checksum and how much it was.
        let told = Look { source, at }.number(read.saturating_add(4))?;
        if told != length & 0xFFFF_FFFF
        {
            return None;
        }
        read = read.saturating_add(8);
    }
    return Some(Unpacked { packed: read, length });
}

/// How long the header of a gzip file is, and the name of the file in it.
pub(super) fn gzip_header(look: &Look<'_>) -> Option<(u64, String)>
{
    let flags = look.byte(3)?;
    if flags > 0x1F
    {
        return None;
    }
    let mut end = 10_u64;
    if flags & 4 != 0
    {
        end = end.saturating_add(2).saturating_add(u64::from(look.short(end)?));
    }
    let mut name = String::new();
    for (bit, is_name) in [(8, true), (16, false)]
    {
        if flags & bit != 0
        {
            let text = look.up_to(end, 260);
            let length = text.iter().position(|byte| return *byte == 0)?;
            if is_name
            {
                name = text.iter().take(length).map(|byte| return char::from(*byte)).collect();
            }
            end = end.saturating_add(u64::try_from(length).ok()?).saturating_add(1);
        }
    }
    return Some((end.saturating_add(if flags & 2 != 0 { 2 } else { 0 }), name));
}

fn measured(look: &Look<'_>, has_file_header: bool, note: String) -> Option<Measured>
{
    let mut first: Vec<u8> = Vec::new();
    let done = unpack(look.source, look.at, has_file_header, &mut |bytes| {
        first.extend(bytes.iter().take(FIRST_BYTES.saturating_sub(first.len())));
        return true;
    })?;
    let packed = Packed { length: done.length, ending: ending_of(&first), has_file_header };
    return (done.length >= FEWEST).then_some(Measured { length: done.packed, note, ending: None, packed: Some(packed) });
}

pub(super) fn zlib(look: &Look<'_>) -> Option<Measured>
{
    // The two bytes together are a multiple of 31, which leaves four for the usual way to pack.
    if !matches!(look.byte(1)?, 0x01 | 0x5E | 0x9C | 0xDA)
    {
        return None;
    }
    return measured(look, false, String::new());
}

pub(super) fn gzip(look: &Look<'_>) -> Option<Measured>
{
    let (_, name) = gzip_header(look)?;
    return measured(look, true, name);
}
