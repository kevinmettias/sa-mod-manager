//! VCDIFF, RFC 3284, which is what xdelta writes: windows of the new file, each made of pieces of the old one, of
//! what was made before, and of bytes that are new. xdelta adds a check for each window and can pack its parts once more.

mod huffman;

use crate::comparison::with_moves;
use crate::digest::{DigestKind, digests};
use crate::source::ByteSource;
use std::borrow::Cow;

pub(super) const HEAD: &[u8] = &[0xD6, 0xC3, 0xC4, 0x00];
/// What the head says follows it.
const IS_PACKED: u8 = 1;
const HAS_OWN_CODES: u8 = 2;
const HAS_NOTE: u8 = 4;
/// The two ways of packing that xdelta names.
const PACKED_BY_HUFFMAN: u8 = 1;
const PACKED_BY_LZMA: u8 = 2;
/// What a window says of itself.
const FROM_OLD: u8 = 1;
const FROM_NEW: u8 = 2;
const HAS_CHECK: u8 = 4;
/// No file that a patch is made for is larger, and a damaged patch could ask for anything.
const MOST_MADE: usize = 0xFFFF_FFFF;
/// xdelta reads no larger window by itself.
const WINDOW: usize = 1 << 23;

/// The bytes of a patch that are still to be read.
struct Rest<'p>(&'p [u8]);

impl<'p> Rest<'p>
{
    fn take(&mut self, length: usize) -> Result<&'p [u8], String>
    {
        let (taken, rest) = self.0.split_at_checked(length).ok_or("the patch is cut short")?;
        self.0 = rest;
        return Ok(taken);
    }

    fn byte(&mut self) -> Result<u8, String>
    {
        let (byte, rest) = self.0.split_first().ok_or("the patch is cut short")?;
        self.0 = rest;
        return Ok(*byte);
    }

    /// A number in groups of seven bits, the highest first. All but the last group are marked.
    fn number(&mut self) -> Result<usize, String>
    {
        let mut number = 0_u64;
        loop
        {
            let byte = self.byte()?;
            number = number.checked_mul(0x80).and_then(|number| return number.checked_add(u64::from(byte & 0x7F))).ok_or("the patch has a number that is too large")?;
            if byte & 0x80 == 0
            {
                return usize::try_from(number).map_err(|_| return "the patch has a number that is too large".to_string());
            }
        }
    }

    fn part(&mut self, length: usize, is_packed: bool) -> Result<Cow<'p, [u8]>, String>
    {
        let mut part = Rest(self.take(length)?);
        if !is_packed
        {
            return Ok(Cow::Borrowed(part.0));
        }
        let unpacked = part.number()?;
        // Eight bytes of a code can stand in one byte at the most.
        if unpacked > length.saturating_mul(8)
        {
            return Err("a packed part of the patch is damaged".to_string());
        }
        return huffman::unpacked(part.0, unpacked).map(Cow::Owned);
    }
}

pub(super) fn apply(original: &[u8], patch: &[u8]) -> Result<Vec<u8>, String>
{
    let mut rest = Rest(patch.get(HEAD.len()..).unwrap_or_default());
    let head = rest.byte()?;
    if head & IS_PACKED != 0
    {
        match rest.byte()?
        {
            PACKED_BY_HUFFMAN => {}
            PACKED_BY_LZMA => return Err("the patch is packed with LZMA, which is not read here yet; xdelta3 itself can apply it".to_string()),
            other => return Err(format!("the patch is packed in a way that is not known ({other})")),
        }
    }
    if head & HAS_OWN_CODES != 0
    {
        return Err("the patch brings a table of codes of its own, which is not read here; xdelta3 itself can apply it".to_string());
    }
    if head & HAS_NOTE != 0
    {
        let length = rest.number()?;
        rest.take(length)?;
    }
    let mut made = Vec::new();
    // Even an empty file has a window. A patch without one was cut off, and would make nothing of a whole file.
    loop
    {
        make_window(original, &mut rest, head & IS_PACKED != 0, &mut made)?;
        if rest.0.is_empty()
        {
            return Ok(made);
        }
    }
}

fn make_window(original: &[u8], rest: &mut Rest<'_>, can_be_packed: bool, made: &mut Vec<u8>) -> Result<(), String>
{
    let kind = rest.byte()?;
    let segment = match kind & (FROM_OLD | FROM_NEW)
    {
        0 => Cow::Borrowed(&[] as &[u8]),
        FROM_OLD =>
        {
            let (length, at) = (rest.number()?, rest.number()?);
            Cow::Borrowed(original.get(at..at.saturating_add(length)).ok_or("the patch is for another file: it copies from further on than this one has")?)
        }
        FROM_NEW =>
        {
            let (length, at) = (rest.number()?, rest.number()?);
            Cow::Owned(made.get(at..at.saturating_add(length)).ok_or("the patch is damaged: it copies what is not made yet")?.to_vec())
        }
        _ => return Err("the patch is damaged".to_string()),
    };
    let length = rest.number()?;
    let mut window = Rest(rest.take(length)?);
    let target = window.number()?;
    if made.len().saturating_add(target) > MOST_MADE
    {
        return Err("the patch makes a file that is too large".to_string());
    }
    let packed = window.byte()?;
    if packed != 0 && !can_be_packed
    {
        return Err("the patch is damaged".to_string());
    }
    let [new, codes, places] = [window.number()?, window.number()?, window.number()?];
    let check = if kind & HAS_CHECK != 0 { Some(window.take(4)?) } else { None };
    let new = window.part(new, packed & 1 != 0)?;
    let codes = window.part(codes, packed & 2 != 0)?;
    let places = window.part(places, packed & 4 != 0)?;

    let start = made.len();
    let mut maker = Maker { segment: &segment, start, end: start.saturating_add(target), made, new: Rest(&new), places: Rest(&places), cache: Cache::new() };
    let mut codes = Rest(&codes);
    while !codes.0.is_empty()
    {
        for step in steps_of(codes.byte()?)
        {
            maker.go(step, &mut codes)?;
        }
    }
    let window = made.get(start..).unwrap_or_default();
    if window.len() != target
    {
        return Err("the patch did not make what it says".to_string());
    }
    if check.is_some_and(|check| return check != check_of(window))
    {
        return Err("the patch is for another file: what it makes of this one is not what it should be".to_string());
    }
    return Ok(());
}

/// What one code stands for. A length of 0 is told after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step
{
    Nothing,
    Add(usize),
    Repeat,
    Copy
    {
        mode: usize, length: usize
    },
}

/// The table of codes of the standard: each stands for one step or for two.
fn steps_of(code: u8) -> [Step; 2]
{
    let code = usize::from(code);
    let from = |first: usize| return code.saturating_sub(first);
    return match code
    {
        0 => [Step::Repeat, Step::Nothing],
        1..=18 => [Step::Add(from(1)), Step::Nothing],
        19..=162 =>
        {
            let length = from(19) % 16;
            [Step::Copy { mode: from(19) / 16, length: if length == 0 { 0 } else { length.saturating_add(3) } }, Step::Nothing]
        }
        163..=234 =>
        {
            let pair = from(163) % 12;
            [Step::Add((pair / 3).saturating_add(1)), Step::Copy { mode: from(163) / 12, length: (pair % 3).saturating_add(4) }]
        }
        235..=246 => [Step::Add((from(235) % 4).saturating_add(1)), Step::Copy { mode: (from(235) / 4).saturating_add(6), length: 4 }],
        _ => [Step::Copy { mode: from(247), length: 4 }, Step::Add(1)],
    };
}

/// The places that were copied from last, as the next one is often near.
struct Cache
{
    near: [usize; 4],
    next: usize,
    same: Vec<usize>,
}

const SAME: usize = 3 * 256;

impl Cache
{
    fn new() -> Self
    {
        return Self { near: [0; 4], next: 0, same: vec![0; SAME] };
    }

    fn place(&mut self, mode: usize, here: usize, places: &mut Rest<'_>) -> Result<usize, String>
    {
        let damaged = || return "the patch is damaged: it copies from a place that does not exist".to_string();
        let at = match mode
        {
            0 => places.number()?,
            1 => here.checked_sub(places.number()?).ok_or_else(damaged)?,
            2..=5 => self.near.get(mode.saturating_sub(2)).copied().unwrap_or(0).saturating_add(places.number()?),
            _ => self.same.get(mode.saturating_sub(6).saturating_mul(256).saturating_add(usize::from(places.byte()?))).copied().ok_or_else(damaged)?,
        };
        if at >= here
        {
            return Err(damaged());
        }
        if let Some(near) = self.near.get_mut(self.next)
        {
            *near = at;
        }
        self.next = self.next.saturating_add(1) % 4;
        if let Some(same) = self.same.get_mut(at % SAME)
        {
            *same = at;
        }
        return Ok(at);
    }
}

/// Makes one window.
struct Maker<'w>
{
    /// The piece of a file that it may copy from. What the window has made so far follows it.
    segment: &'w [u8],
    made: &'w mut Vec<u8>,
    start: usize,
    end: usize,
    new: Rest<'w>,
    places: Rest<'w>,
    cache: Cache,
}

impl Maker<'_>
{
    fn go(&mut self, step: Step, codes: &mut Rest<'_>) -> Result<(), String>
    {
        let length = match step
        {
            Step::Nothing => return Ok(()),
            Step::Add(0) | Step::Copy { length: 0, .. } | Step::Repeat => codes.number()?,
            Step::Add(length) | Step::Copy { length, .. } => length,
        };
        if self.made.len().saturating_add(length) > self.end
        {
            return Err("the patch makes more than it says".to_string());
        }
        match step
        {
            Step::Nothing => {}
            Step::Add(_) => self.made.extend(self.new.take(length)?),
            Step::Repeat =>
            {
                let byte = self.new.byte()?;
                self.made.resize(self.made.len().saturating_add(length), byte);
            }
            Step::Copy { mode, .. } =>
            {
                let here = self.segment.len().saturating_add(self.made.len().saturating_sub(self.start));
                let at = self.cache.place(mode, here, &mut self.places)?;
                self.copy(at, length)?;
            }
        }
        return Ok(());
    }

    fn copy(&mut self, at: usize, length: usize) -> Result<(), String>
    {
        let old = self.segment.get(at..at.saturating_add(length).min(self.segment.len())).unwrap_or_default();
        self.made.extend(old);
        let from = self.start.saturating_add(at.saturating_add(old.len()).saturating_sub(self.segment.len()));
        // One by one: it may copy what it is just making.
        for place in (from..).take(length.saturating_sub(old.len()))
        {
            let byte = self.made.get(place).copied().ok_or("the patch is damaged: it copies what is not made yet")?;
            self.made.push(byte);
        }
        return Ok(());
    }
}

/// Adler's sum over a window, as it stands in the patch.
fn check_of(window: &[u8]) -> [u8; 4]
{
    let found = digests(&window, 0..window.end(), &[DigestKind::Adler32]).unwrap_or_default();
    return found.first().and_then(|(_, text)| return u32::from_str_radix(text, 16).ok()).unwrap_or(0).to_be_bytes();
}

fn write_number(patch: &mut Vec<u8>, number: usize)
{
    let groups = usize::BITS.saturating_sub(number.leading_zeros()).div_ceil(7).max(1);
    for group in (0..groups).rev()
    {
        let [low, ..] = (number >> group.saturating_mul(7) & 0x7F).to_le_bytes();
        patch.push(if group == 0 { low } else { low | 0x80 });
    }
}

/// A piece of the new file.
#[derive(Clone, Copy)]
enum Piece
{
    Old
    {
        from: usize, length: usize
    },
    New
    {
        at: usize, length: usize
    },
}

impl Piece
{
    fn length(self) -> usize
    {
        let (Self::Old { length, .. } | Self::New { length, .. }) = self;
        return length;
    }

    /// The first `length` bytes of it, and the rest.
    fn split(self, length: usize) -> (Self, Self)
    {
        let left = self.length().saturating_sub(length);
        return match self
        {
            Self::Old { from, .. } => (Self::Old { from, length }, Self::Old { from: from.saturating_add(length), length: left }),
            Self::New { at, .. } => (Self::New { at, length }, Self::New { at: at.saturating_add(length), length: left }),
        };
    }
}

pub(super) fn create(first: &[u8], second: &[u8]) -> Vec<u8>
{
    let small = |number: u64| return usize::try_from(number).unwrap_or(usize::MAX);
    let mut pieces = Vec::new();
    let (mut one, mut other) = (0_usize, 0_usize);
    for difference in with_moves(first, second)
    {
        let (start, end) = (small(difference.second.start), small(difference.second.end));
        pieces.push(Piece::Old { from: one, length: start.saturating_sub(other) });
        pieces.push(Piece::New { at: start, length: end.saturating_sub(start) });
        (one, other) = (small(difference.first.end), end);
    }
    pieces.push(Piece::Old { from: one, length: second.len().saturating_sub(other) });

    let mut patch = HEAD.to_vec();
    patch.push(0);
    let (mut window, mut length, mut start) = (Vec::new(), 0_usize, 0_usize);
    for mut piece in pieces
    {
        while piece.length() > 0
        {
            let (now, later) = piece.split(piece.length().min(WINDOW.saturating_sub(length)));
            length = length.saturating_add(now.length());
            window.push(now);
            piece = later;
            if length == WINDOW
            {
                write_window(&mut patch, &window, second, start);
                window.clear();
                start = start.saturating_add(length);
                length = 0;
            }
        }
    }
    if !window.is_empty() || start == 0
    {
        write_window(&mut patch, &window, second, start);
    }
    return patch;
}

/// Write the pieces of one window, which begins at `start` of the new file.
fn write_window(patch: &mut Vec<u8>, pieces: &[Piece], second: &[u8], start: usize)
{
    const ADD: u8 = 1;
    const COPY: u8 = 19;
    // Only the piece of the old file that is copied from is asked for.
    let olds = pieces.iter().filter_map(|piece| return if let Piece::Old { from, length } = piece { Some((*from, from.saturating_add(*length))) } else { None });
    let segment = olds.fold(None, |all: Option<(usize, usize)>, (from, to)| return Some(all.map_or((from, to), |(least, most)| return (least.min(from), most.max(to)))));
    let base = segment.map_or(0, |(least, _)| return least);
    let (mut new, mut codes, mut places, mut target) = (Vec::new(), Vec::new(), Vec::new(), 0_usize);
    for piece in pieces
    {
        target = target.saturating_add(piece.length());
        match *piece
        {
            Piece::Old { from, length } =>
            {
                codes.push(COPY);
                write_number(&mut codes, length);
                write_number(&mut places, from.saturating_sub(base));
            }
            Piece::New { at, length } =>
            {
                codes.push(ADD);
                write_number(&mut codes, length);
                new.extend(second.get(at..at.saturating_add(length)).unwrap_or_default());
            }
        }
    }
    patch.push(HAS_CHECK | if segment.is_some() { FROM_OLD } else { 0 });
    if let Some((least, most)) = segment
    {
        write_number(patch, most.saturating_sub(least));
        write_number(patch, least);
    }
    let mut body = Vec::new();
    write_number(&mut body, target);
    body.push(0);
    for part in [&new, &codes, &places]
    {
        write_number(&mut body, part.len());
    }
    body.extend(check_of(second.get(start..start.saturating_add(target)).unwrap_or_default()));
    body.extend(new.iter().chain(&codes).chain(&places));
    write_number(patch, body.len());
    patch.extend(body);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    /// A patch with one window that is made of these parts.
    fn patch(segment: Option<(usize, usize)>, target: &[u8], [new, codes, places]: [&[u8]; 3]) -> Vec<u8>
    {
        let mut patch = [HEAD, &[0]].concat();
        patch.push(HAS_CHECK | u8::from(segment.is_some()));
        if let Some((at, length)) = segment
        {
            write_number(&mut patch, length);
            write_number(&mut patch, at);
        }
        let mut body = Vec::new();
        write_number(&mut body, target.len());
        body.push(0);
        [new, codes, places].iter().for_each(|part| write_number(&mut body, part.len()));
        body.extend(check_of(target));
        body.extend([new, codes, places].concat());
        write_number(&mut patch, body.len());
        patch.extend(body);
        return patch;
    }

    /// The rows of the table in section 5.6 of RFC 3284, each at its first and its last code.
    #[test]
    fn the_codes_are_those_of_the_standard()
    {
        let copy = |mode: usize, length: usize| return Step::Copy { mode, length };
        let one = |step: Step| return [step, Step::Nothing];
        for (code, steps) in [
            (0, one(Step::Repeat)), (1, one(Step::Add(0))), (2, one(Step::Add(1))), (18, one(Step::Add(17))),
            (19, one(copy(0, 0))), (20, one(copy(0, 4))), (34, one(copy(0, 18))), (35, one(copy(1, 0))), (162, one(copy(8, 18))),
            (163, [Step::Add(1), copy(0, 4)]), (165, [Step::Add(1), copy(0, 6)]), (166, [Step::Add(2), copy(0, 4)]), (174, [Step::Add(4), copy(0, 6)]),
            (175, [Step::Add(1), copy(1, 4)]), (234, [Step::Add(4), copy(5, 6)]),
            (235, [Step::Add(1), copy(6, 4)]), (238, [Step::Add(4), copy(6, 4)]), (246, [Step::Add(4), copy(8, 4)]),
            (247, [copy(0, 4), Step::Add(1)]), (255, [copy(8, 4), Step::Add(1)]),
        ]
        {
            assert_eq!(steps_of(code), steps, "{code}");
        }
    }

    #[test]
    fn places_are_told_from_the_beginning_from_here_and_from_those_used_last()
    {
        let old = b"--abcdefghijklmnop--";
        // 4 from the beginning, 4 from here, 4 near the first, the same as the first, a run, and what it is just making.
        let target = b"abcdmnopefghabcdXXXXXXX";
        let codes = [20, 36, 52, 116, 0, 3, 38];
        // `here` is 16 + 4 at the second, the first place was 0, and the last copies one byte before it.
        let places = [0, 8, 4, 0, 1];
        assert_eq!(apply(old, &patch(Some((2, 16)), b"abcdmnopefghabcdXXX", [b"X", &codes[..6], &places[..4]])).expect("a patch"), &target[..19]);
        let more = [20, 36, 52, 116, 0, 1, 35, 6];
        assert_eq!(apply(old, &patch(Some((2, 16)), target, [b"X", &more, &places])).expect("a patch"), target);
    }

    #[test]
    fn a_patch_for_another_file_and_a_damaged_one_say_so()
    {
        let good = patch(Some((2, 4)), b"cdef", [b"", &[20], &[0]]);
        assert_eq!(apply(b"abcdef", &good).expect("a patch"), b"cdef");
        assert!(apply(b"abXdef", &good).expect_err("another file").contains("for another file"));
        assert!(apply(b"abcd", &good).expect_err("a shorter file").contains("further on than this one has"));
        for end in 5..good.len()
        {
            assert!(apply(b"abcdef", &good[..end]).is_err(), "cut at {end}");
        }
        assert!(apply(b"abcdef", &patch(Some((2, 4)), b"cdef", [b"", &[20], &[4]])).expect_err("a place that is not there").contains("does not exist"));
        let too_much = patch(None, b"ab", [b"abc", &[4], &[]]);
        assert!(apply(b"", &too_much).expect_err("more than it says").contains("more than it says"));
        let by_lzma = [HEAD, &[IS_PACKED, PACKED_BY_LZMA]].concat();
        assert!(apply(b"", &by_lzma).expect_err("another way of packing").contains("LZMA"));
    }

    #[test]
    fn an_empty_file_can_be_made_and_be_changed()
    {
        for (old, new) in [(&b"abc"[..], &b""[..]), (b"", b"abc"), (b"", b"")]
        {
            assert_eq!(apply(old, &create(old, new)).expect("a patch"), new);
        }
    }

    #[test]
    fn numbers_are_written_as_they_are_read()
    {
        // The example of the standard: 123456789 is BA EF 9A 15.
        let mut written = Vec::new();
        write_number(&mut written, 123_456_789);
        assert_eq!(written, [0xBA, 0xEF, 0x9A, 0x15]);
        for number in [0, 1, 127, 128, 16_383, 16_384, 0xFFFF_FFFF]
        {
            let mut written = Vec::new();
            write_number(&mut written, number);
            assert_eq!(Rest(&written).number(), Ok(number));
        }
        assert!(Rest(&[0xFF; 12]).number().is_err());
    }

    #[test]
    fn a_large_file_is_written_in_windows_that_xdelta_reads()
    {
        let old: Vec<u8> = (0..2_300_000_u32).flat_map(|number| return number.wrapping_mul(2_654_435_761).to_le_bytes()).collect();
        let mut new = old.clone();
        new[WINDOW + 5] ^= 0xFF;
        let made = create(&old, &new);
        assert!(made.len() < 200, "{}", made.len());
        assert_eq!(apply(&old, &made).expect("a patch"), new);
    }
}
