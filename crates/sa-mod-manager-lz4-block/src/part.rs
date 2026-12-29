//! A part of what a large block holds. Such a block can only be read from its beginning, but
//! of what lies before the part, no more is kept than later copies can reach.

use std::io::BufRead;

use super::SHORTEST_COPY;

/// A copy starts at most this far back.
const REACH: usize = u16::MAX as usize;
/// So much is unpacked before what nobody needs any more is let go.
const STEP: usize = 4 * 1024 * 1024;

/// Unpack a block from `input`, and put what it holds from `skip` on into `out`, as much as
/// goes in there. How many bytes that is: fewer when the block ends before.
///
/// # Errors
///
/// When the block is damaged or `input` cannot be read.
pub fn unpack_part(input: &mut impl BufRead, skip: u64, out: &mut [u8]) -> Result<usize, String>
{
    let mut part = Part { recent: Vec::with_capacity(REACH.saturating_add(STEP)), gone: 0, skip, out, written: 0 };
    while !part.is_full() && !is_at_the_end(input)?
    {
        let token = byte(input)?;
        let literals = run_length(input, token >> 4)?;
        part.take_literals(input, literals)?;
        // The last sequence has literals only.
        if part.is_full() || is_at_the_end(input)?
        {
            break;
        }
        let distance = usize::from(u16::from_le_bytes([byte(input)?, byte(input)?]));
        part.copy(distance, run_length(input, token & 0x0f)?.saturating_add(SHORTEST_COPY))?;
    }
    part.hand_over();
    return Ok(part.written);
}

struct Part<'a>
{
    /// The last bytes that were unpacked, and how many were let go before them.
    recent: Vec<u8>,
    gone: u64,
    skip: u64,
    out: &'a mut [u8],
    written: usize,
}

impl Part<'_>
{
    /// Whether all that is wanted is unpacked, handed over or not.
    fn is_full(&self) -> bool
    {
        let unpacked = self.gone.saturating_add(long(self.recent.len()));
        return unpacked >= self.skip.saturating_add(long(self.out.len()));
    }

    fn take_literals(&mut self, input: &mut impl BufRead, count: usize) -> Result<(), String>
    {
        let mut left = count;
        while left > 0 && !self.is_full()
        {
            let ready = input.fill_buf().map_err(|reason| return reason.to_string())?;
            let some = ready.get(..left.min(ready.len()).min(STEP)).unwrap_or_default();
            if some.is_empty()
            {
                return Err("the LZ4 block is cut short".to_string());
            }
            self.recent.extend_from_slice(some);
            let taken = some.len();
            input.consume(taken);
            left = left.saturating_sub(taken);
            self.make_room();
        }
        return Ok(());
    }

    /// Append `count` bytes that begin `distance` bytes back. The copy may overlap itself,
    /// which repeats the last `distance` bytes.
    fn copy(&mut self, distance: usize, count: usize) -> Result<(), String>
    {
        let mut left = count;
        while left > 0 && !self.is_full()
        {
            let start = self.recent.len().checked_sub(distance).filter(|_| return distance > 0);
            let start = start.ok_or_else(|| return "an LZ4 copy starts before the block".to_string())?;
            let mut now = left.min(STEP);
            left = left.saturating_sub(now);
            while now > 0
            {
                let some = now.min(self.recent.len().saturating_sub(start));
                self.recent.extend_from_within(start..start.saturating_add(some));
                now = now.saturating_sub(some);
            }
            self.make_room();
        }
        return Ok(());
    }

    fn make_room(&mut self)
    {
        if self.recent.len() >= REACH.saturating_add(STEP)
        {
            self.hand_over();
            let old = self.recent.len().saturating_sub(REACH);
            self.recent.drain(..old);
            self.gone = self.gone.saturating_add(long(old));
        }
    }

    /// Put what is wanted of the last bytes where it is wanted.
    fn hand_over(&mut self)
    {
        let next = self.skip.saturating_add(long(self.written));
        let from = usize::try_from(next.saturating_sub(self.gone)).unwrap_or(usize::MAX);
        let ready = self.recent.get(from..).unwrap_or_default();
        let room = self.out.get_mut(self.written..).unwrap_or_default();
        let count = ready.len().min(room.len());
        for (place, byte) in room.iter_mut().zip(ready)
        {
            *place = *byte;
        }
        self.written = self.written.saturating_add(count);
    }
}

fn long(length: usize) -> u64
{
    return u64::try_from(length).unwrap_or(u64::MAX);
}

fn is_at_the_end(input: &mut impl BufRead) -> Result<bool, String>
{
    return input.fill_buf().map(<[u8]>::is_empty).map_err(|reason| return reason.to_string());
}

fn byte(input: &mut impl BufRead) -> Result<u8, String>
{
    let byte = input.fill_buf().map_err(|reason| return reason.to_string())?.first().copied();
    input.consume(1);
    return byte.ok_or_else(|| return "the LZ4 block is cut short".to_string());
}

/// A length of 15 goes on in the next bytes, up to the first below 255.
fn run_length(input: &mut impl BufRead, nibble: u8) -> Result<usize, String>
{
    let mut length = usize::from(nibble);
    let mut is_open = nibble == 0x0f;
    while is_open
    {
        let more = byte(input)?;
        length = length.saturating_add(usize::from(more));
        is_open = more == u8::MAX;
    }
    return Ok(length);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// A block of `count` sequences: three new bytes each, and a copy of 400 from far back.
    fn block(count: u32) -> (Vec<u8>, Vec<u8>)
    {
        let (mut block, mut whole) = (Vec::new(), Vec::new());
        for number in 0..count
        {
            let new = [1, 2, 3].map(|factor| return u8::try_from(number.wrapping_mul(factor) % 251).unwrap_or(0));
            whole.extend(new);
            let back = number.wrapping_mul(37).checked_rem(60_000).and_then(|back| return usize::try_from(back).ok()).unwrap_or(0);
            let distance = whole.len().min(back.saturating_add(1));
            block.extend([0x3f]);
            block.extend(new);
            block.extend(u16::try_from(distance).unwrap_or(1).to_le_bytes());
            block.extend([255, 126]);
            let start = whole.len().saturating_sub(distance);
            for place in start..start.saturating_add(400)
            {
                whole.push(whole.get(place).copied().unwrap_or(0));
            }
        }
        block.extend([0x20, 7, 8]);
        whole.extend([7, 8]);
        return (block, whole);
    }

    #[test]
    fn any_part_of_a_large_block_is_what_the_whole_has_there()
    {
        let (block, whole) = block(30_000);
        assert!(whole.len() > 2 * STEP);
        assert_eq!(super::super::decode(&block, whole.len()).as_ref(), Ok(&whole));
        for (skip, length) in [(0, 100), (0, whole.len()), (5_000_000, 6_000_000), (whole.len().saturating_sub(10), 10), (REACH.saturating_add(STEP), 1)]
        {
            let mut out = vec![0; length];
            let read = unpack_part(&mut block.as_slice(), long(skip), &mut out).expect("a part");
            assert_eq!((read, Some(out.as_slice())), (length, whole.get(skip..skip.saturating_add(length))), "{skip} {length}");
        }
        let mut out = [9; 8];
        assert_eq!(unpack_part(&mut block.as_slice(), long(whole.len().saturating_sub(3)), &mut out), Ok(3), "no more is there");
        assert_eq!(unpack_part(&mut block.as_slice(), long(whole.len().saturating_add(3)), &mut out), Ok(0));
    }

    #[test]
    fn a_damaged_block_is_refused()
    {
        let mut out = [0; 64];
        assert!(unpack_part(&mut [0x30, 1, 2].as_slice(), 0, &mut out).is_err(), "cut short");
        assert!(unpack_part(&mut [0x10, 1, 9, 0].as_slice(), 0, &mut out).expect_err("too far back").contains("before the block"));
        assert!(unpack_part(&mut [0x10, 1, 0, 0].as_slice(), 0, &mut out).is_err(), "no way back");
    }
}
