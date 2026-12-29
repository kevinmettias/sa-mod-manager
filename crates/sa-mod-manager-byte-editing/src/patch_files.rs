//! Changes as a file of their own: what one file needs to become another, without either
//! of them in it. IPS and BPS are what the patches of old games come as, VCDIFF is what xdelta
//! writes; the text form is that of the common debugger, and can be read and written by hand.

mod bps;
mod ips;
mod listed;
mod vcdiff;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::comparison::{Difference, by_place};
use crate::source::ByteSource;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchKind
{
    Ips,
    /// As IPS, with places of four bytes, for files over 16 MB.
    Ips32,
    Bps,
    /// What xdelta writes.
    Vcdiff,
    /// `0000ABCD:74->EB`, a line for each byte.
    Listed,
}

/// What a patch puts where, in ascending order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes
{
    pub writes: Vec<Write>,
    /// The length of the file afterwards, where the patch says so.
    pub length: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write
{
    pub at: u64,
    /// What has to stand there before, where the patch knows it.
    pub before: Option<Vec<u8>>,
    pub bytes: Vec<u8>,
}

impl PatchKind
{
    pub const ALL: [Self; 5] = [Self::Ips, Self::Ips32, Self::Bps, Self::Vcdiff, Self::Listed];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Ips => "ips",
            Self::Ips32 => "ips32",
            Self::Bps => "bps",
            Self::Vcdiff => "vcdiff",
            Self::Listed => "1337",
        };
    }

    #[must_use]
    pub fn from_id(name: &str) -> Option<Self>
    {
        // The endings that xdelta itself is used with.
        if ["xdelta", "xdelta3", "xd3"].contains(&name)
        {
            return Some(Self::Vcdiff);
        }
        return Self::ALL.into_iter().find(|kind| return kind.id() == name);
    }

    /// What kind of patch these bytes are, by how they begin.
    #[must_use]
    pub fn of(patch: &[u8]) -> Option<Self>
    {
        // dispatch-table: allow: the first bytes of a fixed list of formats
        return match patch
        {
            [b'P', b'A', b'T', b'C', b'H', ..] => Some(Self::Ips),
            [b'I', b'P', b'S', b'3', b'2', ..] => Some(Self::Ips32),
            [b'B', b'P', b'S', b'1', ..] => Some(Self::Bps),
            patch if patch.starts_with(vcdiff::HEAD) => Some(Self::Vcdiff),
            [b'>', ..] => Some(Self::Listed),
            _ => None,
        };
    }
}

/// `original` with the patch in it.
///
/// # Errors
/// When the patch is damaged, or made for another file.
pub fn apply(original: &[u8], patch: &[u8]) -> Result<Vec<u8>, String>
{
    let kind = PatchKind::of(patch).ok_or("this is no patch that is known: IPS, IPS32, BPS, VCDIFF (xdelta) or a list of changed bytes")?;
    let changes = match kind
    {
        PatchKind::Ips | PatchKind::Ips32 => ips::read(patch, kind)?,
        PatchKind::Listed => listed::read(patch)?,
        PatchKind::Bps => return bps::apply(original, patch),
        PatchKind::Vcdiff => return vcdiff::apply(original, patch),
    };
    return changes.applied_to(original);
}

/// The patch that makes `second` out of `first`. `name` is what the file is called.
///
/// # Errors
/// When this kind of patch cannot say what differs.
pub fn create(kind: PatchKind, first: &[u8], second: &[u8], name: &str) -> Result<Vec<u8>, String>
{
    let changes = Changes::between(first, second);
    return match kind
    {
        PatchKind::Ips | PatchKind::Ips32 => ips::write(&changes, kind),
        PatchKind::Bps => Ok(bps::create(first, second)),
        PatchKind::Vcdiff => Ok(vcdiff::create(first, second)),
        PatchKind::Listed => listed::write(&changes, name),
    };
}

impl Changes
{
    /// What has to be written into `first` to make it `second`.
    #[must_use]
    pub fn between(first: &[u8], second: &[u8]) -> Self
    {
        let part = |bytes: &[u8], range: &Range<u64>| {
            let length = usize::try_from(range.end.saturating_sub(range.start)).unwrap_or(0);
            return bytes.bytes(range.start, length).filter(|bytes| return !bytes.is_empty());
        };
        let write = |Difference { first: old, second: new }: &Difference| {
            return Some(Write { at: new.start, before: part(first, old), bytes: part(second, new)? });
        };
        let writes = by_place(&first, &second).iter().filter_map(write).collect();
        return Self { writes, length: (first.len() != second.len()).then(|| return second.end()) };
    }

    /// # Errors
    /// When something else stands where the patch knows what should.
    pub fn applied_to(&self, original: &[u8]) -> Result<Vec<u8>, String>
    {
        let mut bytes = original.to_vec();
        for write in &self.writes
        {
            let at = usize::try_from(write.at).map_err(|_| return format!("{:#x} lies too far on", write.at))?;
            if let Some(before) = &write.before
            {
                let end = at.saturating_add(before.len());
                let is_there = original.get(at..end) == Some(before.as_slice());
                let is_done = original.get(at..at.saturating_add(write.bytes.len())) == Some(write.bytes.as_slice());
                if !is_there && !is_done
                {
                    return Err(format!("the file has something else at {at:#x} than the patch was made for"));
                }
            }
            let end = at.saturating_add(write.bytes.len());
            if bytes.len() < end
            {
                bytes.resize(end, 0);
            }
            if let Some(into) = bytes.get_mut(at..end)
            {
                into.copy_from_slice(&write.bytes);
            }
        }
        if let Some(length) = self.length.and_then(|length| return usize::try_from(length).ok())
        {
            bytes.resize(length, 0);
        }
        return Ok(bytes);
    }
}
