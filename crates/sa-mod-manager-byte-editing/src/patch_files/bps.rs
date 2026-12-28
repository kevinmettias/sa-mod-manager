//! BPS: what to copy from the old file, from the new one so far, and what is new, with a
//! check over both files and the patch.

use crate::comparison::with_moves;
use crate::digest::{DigestKind, digests};
use crate::source::ByteSource;

const HEAD: &[u8] = b"BPS1";
/// Three checks of four bytes.
const CHECKS: usize = 12;

const SOURCE_READ: u64 = 0;
const TARGET_READ: u64 = 1;
const SOURCE_COPY: u64 = 2;

fn check_of(bytes: &[u8]) -> u32
{
    let found = digests(&bytes, 0..bytes.end(), &[DigestKind::Crc32]).unwrap_or_default();
    return found.first().and_then(|(_, text)| return u32::from_str_radix(text, 16).ok()).unwrap_or(0);
}

/// Numbers in groups of seven bits, each group one less than it says, the last one marked.
fn read_number(rest: &mut &[u8]) -> Result<u64, String>
{
    let mut number = 0_u64;
    let mut weight = 1_u64;
    loop
    {
        let (byte, left) = rest.split_first().ok_or("the patch is cut short")?;
        *rest = left;
        let too_large = "the patch has a number that is too large";
        number = u64::from(byte & 0x7F).checked_mul(weight).and_then(|part| return number.checked_add(part)).ok_or(too_large)?;
        if byte & 0x80 != 0
        {
            return Ok(number);
        }
        weight = weight.checked_mul(0x80).ok_or(too_large)?;
        number = number.checked_add(weight).ok_or(too_large)?;
    }
}

fn write_number(patch: &mut Vec<u8>, number: u64)
{
    let mut rest = number;
    loop
    {
        let [low, ..] = (rest & 0x7F).to_le_bytes();
        rest >>= 7;
        if rest == 0
        {
            patch.push(low | 0x80);
            return;
        }
        patch.push(low);
        rest = rest.saturating_sub(1);
    }
}

fn length_of(number: u64) -> Result<usize, String>
{
    return usize::try_from(number).map_err(|_| return "the patch has a length that is too large".to_string());
}

/// Move `at` by a number whose lowest bit is its sign.
fn moved(at: usize, by: u64) -> Result<usize, String>
{
    let distance = length_of(by >> 1)?;
    let place = if by & 1 == 0 { at.checked_add(distance) } else { at.checked_sub(distance) };
    return place.ok_or_else(|| return "the patch copies from outside of the file".to_string());
}

pub(super) fn apply(original: &[u8], patch: &[u8]) -> Result<Vec<u8>, String>
{
    let (body, checks) = patch.len().checked_sub(CHECKS).and_then(|end| return patch.split_at_checked(end)).ok_or("the patch is cut short")?;
    let check = |index: usize| {
        return checks.as_chunks::<4>().0.get(index).map_or(0, |bytes| return u32::from_le_bytes(*bytes));
    };
    let whole = patch.get(..patch.len().saturating_sub(4)).unwrap_or_default();
    if check_of(whole) != check(2)
    {
        return Err("the patch is damaged".to_string());
    }
    let mut rest = body.get(HEAD.len()..).unwrap_or_default();
    let source_length = read_number(&mut rest)?;
    let target_length = length_of(read_number(&mut rest)?)?;
    let note_length = length_of(read_number(&mut rest)?)?;
    rest = rest.get(note_length..).ok_or("the patch is cut short")?;
    if source_length != original.end() || check_of(original) != check(0)
    {
        return Err(format!("the patch is for another file: one of {source_length} bytes with the check {:08x}", check(0)));
    }
    let made = make(original, rest, target_length)?;
    if made.len() != target_length || check_of(&made) != check(1)
    {
        return Err("the patch did not make the file it says".to_string());
    }
    return Ok(made);
}

/// Do what the actions say, one after the other.
fn make(original: &[u8], actions: &[u8], target_length: usize) -> Result<Vec<u8>, String>
{
    let mut rest = actions;
    let mut made: Vec<u8> = Vec::new();
    let (mut source_at, mut target_at) = (0_usize, 0_usize);
    let outside = || return "the patch copies from outside of the file".to_string();
    while !rest.is_empty()
    {
        let action = read_number(&mut rest)?;
        let length = length_of(action >> 2)?.saturating_add(1);
        if made.len().saturating_add(length) > target_length
        {
            return Err("the patch makes more than it says".to_string());
        }
        match action & 3
        {
            SOURCE_READ => {
                let from = made.len();
                made.extend(original.get(from..from.saturating_add(length)).ok_or_else(outside)?);
            }
            TARGET_READ => {
                let (new, left) = rest.split_at_checked(length).ok_or("the patch is cut short")?;
                made.extend(new);
                rest = left;
            }
            SOURCE_COPY => {
                source_at = moved(source_at, read_number(&mut rest)?)?;
                let end = source_at.saturating_add(length);
                made.extend(original.get(source_at..end).ok_or_else(outside)?);
                source_at = end;
            }
            _ => {
                target_at = moved(target_at, read_number(&mut rest)?)?;
                // One by one: it may copy what it is just making.
                for _ in 0..length
                {
                    let byte = made.get(target_at).copied().ok_or_else(outside)?;
                    made.push(byte);
                    target_at = target_at.saturating_add(1);
                }
            }
        }
    }
    return Ok(made);
}

pub(super) fn create(first: &[u8], second: &[u8]) -> Vec<u8>
{
    let mut patch = HEAD.to_vec();
    write_number(&mut patch, first.end());
    write_number(&mut patch, second.end());
    write_number(&mut patch, 0);
    let mut writer = Writer { patch, made: 0, source_at: 0 };
    let (mut one, mut other) = (0_u64, 0_u64);
    for difference in with_moves(first, second)
    {
        writer.copy(one, difference.second.start.saturating_sub(other));
        let length = usize::try_from(difference.second.end.saturating_sub(difference.second.start)).unwrap_or(0);
        writer.add(&second.bytes(difference.second.start, length).unwrap_or_default());
        one = difference.first.end;
        other = difference.second.end;
    }
    writer.copy(one, second.end().saturating_sub(other));
    let mut patch = writer.patch;
    patch.extend(check_of(first).to_le_bytes());
    patch.extend(check_of(second).to_le_bytes());
    let own = check_of(&patch);
    patch.extend(own.to_le_bytes());
    return patch;
}

struct Writer
{
    patch: Vec<u8>,
    made: u64,
    source_at: u64,
}

impl Writer
{
    fn start(&mut self, action: u64, length: u64)
    {
        write_number(&mut self.patch, (length.saturating_sub(1) << 2) | action);
        self.made = self.made.saturating_add(length);
    }

    /// `length` bytes that stand at `from` in the old file.
    fn copy(&mut self, from: u64, length: u64)
    {
        if length == 0
        {
            return;
        }
        if from == self.made
        {
            self.start(SOURCE_READ, length);
            return;
        }
        self.start(SOURCE_COPY, length);
        let is_back = from < self.source_at;
        write_number(&mut self.patch, (from.abs_diff(self.source_at) << 1) | u64::from(is_back));
        self.source_at = from.saturating_add(length);
    }

    fn add(&mut self, bytes: &[u8])
    {
        if !bytes.is_empty()
        {
            self.start(TARGET_READ, bytes.end());
            self.patch.extend(bytes);
        }
    }
}
