//! IPS: records of a place, a length and bytes, or of a place, zero, a count and one byte.

use super::{Changes, PatchKind, Write};

/// No record holds more.
const LONGEST: usize = 0xFFFF;
/// From here on a repeated byte is shorter as a record of its own.
const WORTH_REPEATING: usize = 9;

struct Marks
{
    head: &'static [u8],
    tail: &'static [u8],
    place_bytes: usize,
}

fn marks(kind: PatchKind) -> Marks
{
    return if kind == PatchKind::Ips32
    {
        Marks { head: b"IPS32", tail: b"EEOF", place_bytes: 4 }
    }
    else
    {
        Marks { head: b"PATCH", tail: b"EOF", place_bytes: 3 }
    };
}

fn number(bytes: &[u8]) -> u64
{
    return bytes.iter().fold(0, |number, byte| return (number << 8) | u64::from(*byte));
}

fn take<'bytes>(rest: &mut &'bytes [u8], length: usize) -> Result<&'bytes [u8], String>
{
    let (taken, left) = rest.split_at_checked(length).ok_or("the patch is cut short")?;
    *rest = left;
    return Ok(taken);
}

pub(super) fn read(patch: &[u8], kind: PatchKind) -> Result<Changes, String>
{
    let marks = marks(kind);
    let mut rest = patch.get(marks.head.len()..).unwrap_or_default();
    let mut changes = Changes::default();
    loop
    {
        // A place may happen to read `EOF` too; it is the end only when nothing but a length follows.
        let left_after = rest.strip_prefix(marks.tail).map(<[u8]>::len);
        if matches!(left_after, Some(0)) || left_after == Some(marks.place_bytes)
        {
            let after = rest.get(marks.tail.len()..).unwrap_or_default();
            changes.length = (!after.is_empty()).then(|| return number(after));
            return Ok(changes);
        }
        let at = number(take(&mut rest, marks.place_bytes)?);
        let length = usize::try_from(number(take(&mut rest, 2)?)).unwrap_or(LONGEST);
        let bytes = if length > 0
        {
            take(&mut rest, length)?.to_vec()
        }
        else
        {
            let count = usize::try_from(number(take(&mut rest, 2)?)).unwrap_or(LONGEST);
            take(&mut rest, 1)?.repeat(count)
        };
        changes.writes.push(Write { at, before: None, bytes });
    }
}

pub(super) fn write(changes: &Changes, kind: PatchKind) -> Result<Vec<u8>, String>
{
    let marks = marks(kind);
    let mut patch = marks.head.to_vec();
    let placed = |at: u64| {
        let bytes = at.to_be_bytes();
        let (high, low) = bytes.split_at(bytes.len().saturating_sub(marks.place_bytes));
        let is_small = high.iter().all(|byte| return *byte == 0);
        return is_small.then(|| return low.to_vec()).ok_or_else(|| return format!("{at:#x} is too far on for this kind of patch; use ips32 or bps"));
    };
    for write in &changes.writes
    {
        let mut at = write.at;
        for bytes in write.bytes.chunks(LONGEST)
        {
            let mut place = placed(at)?;
            if place == marks.tail
            {
                return Err("a change begins at the one place that this kind of patch reads as its end; use bps".to_string());
            }
            patch.append(&mut place);
            let length = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
            let first = bytes.first().copied().unwrap_or(0);
            if bytes.len() >= WORTH_REPEATING && bytes.iter().all(|byte| return *byte == first)
            {
                patch.extend([0, 0]);
                patch.extend(length.to_be_bytes());
                patch.push(first);
            }
            else
            {
                patch.extend(length.to_be_bytes());
                patch.extend(bytes);
            }
            at = at.saturating_add(u64::from(length));
        }
    }
    patch.extend(marks.tail);
    if let Some(length) = changes.length
    {
        patch.append(&mut placed(length)?);
    }
    return Ok(patch);
}
