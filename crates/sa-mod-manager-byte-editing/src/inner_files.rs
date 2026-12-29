//! Files that stand inside of another one: pictures, sounds, films, fonts, programs and archives, and
//! parts that are packed. Games put them behind each other in files of their own, and each still begins
//! with the marks of its kind and says how long it is.

mod kinds;
mod packing;
mod pictures;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
mod unpacking;

use self::kinds::{KINDS, Kind, Look};
pub use self::packing::{LengthField, LengthOf, Repacked, repack};
pub use self::pictures::texture;
use self::unpacking::{Unpacked, unpack};
use crate::source::ByteSource;
use std::io::Write;
use std::ops::Range;

/// So much is looked at in one go.
const WINDOW: usize = 1 << 20;
/// The marks that a file begins with are no longer than this.
const LONGEST_MARK: usize = 8;
/// So much of an unpacked part tells what it is.
const FIRST_BYTES: usize = 64;

/// A file that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InnerFile
{
    pub at: u64,
    pub length: u64,
    /// What its name would end in: `png`, `wav`, `dll`.
    pub ending: &'static str,
    /// What it is, for a person.
    pub name: &'static str,
    /// What else it says about itself: how large a picture is, how fast a sound.
    pub note: String,
    /// What is in it, when it is packed.
    pub packed: Option<Packed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packed
{
    pub length: u64,
    pub ending: &'static str,
    /// It begins with the header of a file on its own, and not with the one of a part in another file.
    has_file_header: bool,
}

impl InnerFile
{
    /// What is in it in the end: the kind of the file itself, or of what is packed.
    #[must_use]
    pub fn content(&self) -> &'static str
    {
        return self.packed.map_or(self.ending, |packed| return packed.ending);
    }
}

/// What to look for, and where.
#[derive(Clone, Debug)]
pub struct InnerSearch
{
    pub range: Range<u64>,
    /// Look also inside of what was found.
    pub goes_inside: bool,
    pub limit: usize,
}

/// The files in a part of the source, in the order they stand. `goes_on` is told now and then how far the search
/// is, and ends it with `false`.
#[must_use]
pub fn inner_files(source: &dyn ByteSource, search: &InnerSearch, goes_on: &dyn Fn(u64) -> bool) -> Vec<InnerFile>
{
    let mut by_first: Vec<Vec<&Kind>> = vec![Vec::new(); 256];
    for kind in KINDS
    {
        if let Some(kinds) = kind.mark.first().and_then(|first| return by_first.get_mut(usize::from(*first)))
        {
            kinds.push(kind);
        }
    }
    let end = search.range.end.min(source.end());
    let mut found = Vec::new();
    let mut at = search.range.start;
    while at < end && found.len() < search.limit && goes_on(at)
    {
        let bytes = source.bytes_up_to(at, WINDOW.saturating_add(LONGEST_MARK));
        if bytes.is_empty()
        {
            // A running program has gaps, and a file has none.
            at = at.saturating_add(u64::try_from(WINDOW).unwrap_or(u64::MAX));
            continue;
        }
        let mut into = 0_usize;
        while into < bytes.len().min(WINDOW) && found.len() < search.limit
        {
            let rest = bytes.get(into..).unwrap_or_default();
            let place = at.saturating_add(u64::try_from(into).unwrap_or(u64::MAX));
            into = into.saturating_add(1);
            let kinds = rest.first().and_then(|first| return by_first.get(usize::from(*first))).map(Vec::as_slice).unwrap_or_default();
            if place >= end || kinds.is_empty()
            {
                continue;
            }
            let Some(file) = kinds.iter().filter(|kind| return rest.starts_with(kind.mark)).find_map(|kind| return file_at(source, place, kind, end)) else
            {
                continue;
            };
            // The file that is looked at is no file in itself, and what it has behind its marks is what is asked for.
            let is_itself = place == 0;
            if !search.goes_inside && !is_itself
            {
                into = into.saturating_add(usize::try_from(file.length.saturating_sub(1)).unwrap_or(usize::MAX));
            }
            // A file that is packed as a whole is listed all the same, as there is something in it.
            if !is_itself || file.length < end || file.packed.is_some()
            {
                found.push(file);
            }
        }
        at = at.saturating_add(u64::try_from(into).unwrap_or(u64::MAX));
    }
    return found;
}

/// The file of this kind that begins there, when there is a whole one.
fn file_at(source: &dyn ByteSource, at: u64, kind: &Kind, end: u64) -> Option<InnerFile>
{
    let look = Look { source, at };
    let measured = (kind.measure)(&look)?;
    let is_whole = measured.length > 0 && at.checked_add(measured.length).is_some_and(|last| return last <= end);
    return is_whole.then(|| return InnerFile {
        at,
        length: measured.length,
        ending: measured.ending.unwrap_or(kind.ending),
        name: kind.name,
        note: measured.note,
        packed: measured.packed,
    });
}

/// Write one of the files that were found, and what is in it when it is packed and `is_unpacked` asks for that.
/// Returns how many bytes that were.
///
/// # Errors
/// When it cannot be read any more, or not be written.
pub fn take_out(source: &dyn ByteSource, file: &InnerFile, is_unpacked: bool, into: &mut dyn Write) -> Result<u64, String>
{
    if let Some(packed) = file.packed.filter(|_| return is_unpacked)
    {
        let mut failed = None;
        let done = unpack(source, file.at, packed.has_file_header, &mut |bytes| {
            failed = into.write_all(bytes).err();
            return failed.is_none();
        });
        return match (failed, done)
        {
            (Some(why), _) => Err(why.to_string()),
            (None, Some(Unpacked { length, .. })) => Ok(length),
            (None, None) => Err(format!("what is packed at {:#x} cannot be unpacked any more", file.at)),
        };
    }
    let mut done = 0_u64;
    while done < file.length
    {
        let count = usize::try_from(file.length.saturating_sub(done)).unwrap_or(usize::MAX).min(WINDOW);
        let at = file.at.saturating_add(done);
        let bytes = source.bytes(at, count).ok_or_else(|| return format!("nothing can be read at {at:#x}"))?;
        into.write_all(&bytes).map_err(|why| return why.to_string())?;
        done = done.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
    }
    return Ok(done);
}

/// What a file is that begins with `first`, as the ending of its name.
fn ending_of(first: &[u8]) -> &'static str
{
    if let Some(ending) = kinds::riff_ending(first)
    {
        return ending;
    }
    // One or two letters are too few to be sure without the rest of the file.
    if let Some(kind) = KINDS.iter().find(|kind| return kind.mark.len() > 2 && first.starts_with(kind.mark))
    {
        return kind.ending;
    }
    let is_text = !first.is_empty() && first.iter().all(|byte| return byte.is_ascii_graphic() || matches!(byte, b' ' | b'\n' | b'\r' | b'\t'));
    return match (is_text, first.first())
    {
        (true, Some(b'<')) => "xml",
        (true, _) => "txt",
        _ => "bin",
    };
}
