//! How xdelta packs the parts of a patch once more. The standard leaves this open, and only the source of xdelta
//! (Apache 2.0, by Joshua MacDonald) describes it: up to eight Huffman codes that take turns, whose own lengths are
//! told by moving what was used last to the front, with runs, and packed by yet another code.

const LONGEST_CODE: usize = 20;
/// Two symbols say that something repeats. The others are places in the row of what was used last.
const RUN_SYMBOLS: usize = 2;
const LENGTH_SYMBOLS: usize = LONGEST_CODE + RUN_SYMBOLS;
/// The lengths in the order in which they are expected most.
const EXPECTED: [u8; LONGEST_CODE + 1] = [0, 4, 5, 6, 7, 8, 9, 10, 3, 11, 2, 12, 13, 1, 14, 15, 16, 17, 18, 19, 20];
/// So many symbols of the code for the lengths always have a length told.
const ALWAYS_TOLD: usize = 7;
const ALPHABET: usize = 256;
/// The bytes that one code is used for come in multiples of this.
const STRETCH: usize = 5;

/// Bits from the lowest of each byte on.
struct Bits<'p>
{
    rest: &'p [u8],
    byte: u8,
    left: u32,
}

impl Bits<'_>
{
    fn next(&mut self) -> Result<usize, String>
    {
        if self.left == 0
        {
            let (byte, rest) = self.rest.split_first().ok_or("a packed part of the patch is cut short")?;
            (self.byte, self.rest, self.left) = (*byte, rest, u8::BITS);
        }
        let bit = usize::from(self.byte & 1);
        self.byte >>= 1;
        self.left = self.left.saturating_sub(1);
        return Ok(bit);
    }

    /// A number of so many bits, the highest first.
    fn number(&mut self, count: u32) -> Result<usize, String>
    {
        let mut number = 0;
        for _ in 0..count
        {
            number = (number << 1) | self.next()?;
        }
        return Ok(number);
    }
}

/// A Huffman code, which its lengths alone describe.
struct Code
{
    /// How many symbols have a code of each length.
    counts: [usize; LONGEST_CODE + 1],
    /// Those with the shortest code first.
    symbols: Vec<usize>,
}

impl Code
{
    fn of(lengths: &[u8]) -> Self
    {
        let mut counts = [0_usize; LONGEST_CODE + 1];
        let mut symbols: Vec<usize> = (0..lengths.len()).filter(|symbol| return lengths.get(*symbol).is_some_and(|length| return *length != 0)).collect();
        symbols.sort_by_key(|symbol| return lengths.get(*symbol).copied());
        for length in lengths.iter().filter(|length| return **length != 0)
        {
            if let Some(count) = counts.get_mut(usize::from(*length))
            {
                *count = count.saturating_add(1);
            }
        }
        return Self { counts, symbols };
    }

    fn symbol(&self, bits: &mut Bits<'_>) -> Result<usize, String>
    {
        // The codes of one length follow each other, and the first is behind the last of those that are shorter.
        let (mut code, mut first, mut before) = (0_usize, 0_usize, 0_usize);
        for count in self.counts.iter().skip(1)
        {
            code |= bits.next()?;
            let into = code.wrapping_sub(first);
            if into < *count
            {
                return self.symbols.get(before.saturating_add(into)).copied().ok_or_else(damaged);
            }
            before = before.saturating_add(*count);
            first = first.saturating_add(*count) << 1;
            code <<= 1;
        }
        return Err(damaged());
    }
}

fn damaged() -> String
{
    return "a packed part of the patch is damaged".to_string();
}

/// Values that are told as places in a row where the last used one is moved to the front. With `like_before` a value
/// is not told at all where the one so many places before is zero.
fn moved_to_front(bits: &mut Bits<'_>, code: &Code, mut row: Vec<u8>, count: usize, like_before: Option<usize>) -> Result<Vec<u8>, String>
{
    let mut values: Vec<u8> = Vec::with_capacity(count);
    let (mut repeats, mut weight, mut place) = (0_usize, 1_usize, None);
    while values.len() < count
    {
        let is_known = like_before.and_then(|back| return values.len().checked_sub(back)).and_then(|at| return values.get(at)) == Some(&0);
        if is_known
        {
            values.push(0);
        }
        else if repeats > 0
        {
            values.push(row.first().copied().ok_or_else(damaged)?);
            repeats = repeats.saturating_sub(1);
        }
        else if let Some(at) = place.take()
        {
            if at >= row.len()
            {
                return Err(damaged());
            }
            let value = row.remove(at);
            row.insert(0, value);
            values.push(value);
        }
        else
        {
            let symbol = code.symbol(bits)?;
            if symbol < RUN_SYMBOLS
            {
                // The digits 1 and 2 of a number to the base of two, the lowest first.
                repeats = symbol.saturating_add(1).saturating_mul(weight);
                weight = weight.saturating_mul(2);
            }
            else
            {
                place = Some(symbol.saturating_sub(1));
                weight = 1;
            }
        }
    }
    return if repeats == 0 { Ok(values) } else { Err(damaged()) };
}

/// The `length` bytes that were packed into these.
pub(super) fn unpacked(packed: &[u8], length: usize) -> Result<Vec<u8>, String>
{
    if length == 0
    {
        return Err(damaged());
    }
    let mut bits = Bits { rest: packed, byte: 0, left: 0 };
    let groups = bits.number(3)?.saturating_add(1);
    let stretch = if groups > 1 { bits.number(5)?.saturating_add(1).saturating_mul(STRETCH) } else { length };

    // The code for the lengths, then the lengths of all the codes.
    let told = bits.number(4)?.saturating_add(ALWAYS_TOLD);
    let mut lengths = vec![0_u8; LENGTH_SYMBOLS];
    for length in lengths.iter_mut().take(told)
    {
        *length = u8::try_from(bits.number(4)?).unwrap_or(0);
    }
    let lengths = moved_to_front(&mut bits, &Code::of(&lengths), EXPECTED.to_vec(), ALPHABET.saturating_mul(groups), Some(ALPHABET))?;
    let codes: Vec<Code> = lengths.chunks(ALPHABET).map(Code::of).collect();

    // Which code each stretch of the bytes uses.
    let stretches = length.div_ceil(stretch);
    let chosen = if groups > 1
    {
        let mut lengths = vec![0_u8; groups.saturating_add(1)];
        for length in &mut lengths
        {
            *length = u8::try_from(bits.number(3)?).unwrap_or(0);
        }
        let row = (0..=u8::try_from(groups).unwrap_or(u8::MAX)).collect();
        moved_to_front(&mut bits, &Code::of(&lengths), row, stretches, None)?
    }
    else
    {
        vec![0; stretches]
    };

    let mut bytes = Vec::with_capacity(length);
    for group in chosen
    {
        let code = codes.get(usize::from(group)).ok_or_else(damaged)?;
        for _ in 0..stretch.min(length.saturating_sub(bytes.len()))
        {
            bytes.push(u8::try_from(code.symbol(&mut bits)?).map_err(|_| return damaged())?);
        }
    }
    return if bits.rest.is_empty() { Ok(bytes) } else { Err(damaged()) };
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    #[derive(Default)]
    struct Writer
    {
        bits: Vec<usize>,
    }

    impl Writer
    {
        fn number(&mut self, number: usize, count: usize)
        {
            self.bits.extend((0..count).rev().map(|bit| return number >> bit & 1));
        }

        /// A symbol in the code that these lengths describe.
        fn symbol(&mut self, lengths: &[u8], symbol: usize)
        {
            let length = lengths[symbol];
            let mut code = 0;
            for shorter in 1..length
            {
                code = (code + lengths.iter().filter(|other| return **other == shorter).count()) << 1;
            }
            code += lengths[..symbol].iter().filter(|other| return **other == length).count();
            self.number(code, usize::from(length));
        }

        /// Values as places in a row where the last used one is moved to the front, and runs.
        fn moved(&mut self, lengths: &[u8], values: &[u8], mut row: Vec<u8>)
        {
            let mut at = 0;
            while at < values.len()
            {
                let mut run = values[at..].iter().take_while(|value| return **value == row[0]).count();
                at += run;
                while run > 0
                {
                    let digit = if run % 2 == 1 { 1 } else { 2 };
                    self.symbol(lengths, digit - 1);
                    run = (run - digit) / 2;
                }
                if let Some(value) = values.get(at)
                {
                    let place = row.iter().position(|other| return other == value).expect("it is in the row");
                    self.symbol(lengths, place + 1);
                    row.remove(place);
                    row.insert(0, *value);
                    at += 1;
                }
            }
        }

        fn bytes(&self) -> Vec<u8>
        {
            return self.bits.chunks(8).map(|bits| return bits.iter().enumerate().fold(0, |byte, (at, bit)| return byte | u8::try_from(*bit << at).expect("a bit"))).collect();
        }
    }

    /// Sixteen bytes in one code, and four of them in a shorter one. Each stretch takes the shorter where it can.
    fn packed(bytes: &[u8]) -> Vec<u8>
    {
        const STRETCHES: usize = 10;
        let of = |count: usize, length: u8| return (0..ALPHABET).map(|byte| return if byte < count { length } else { 0 }).collect::<Vec<u8>>();
        let codes = [of(16, 4), of(4, 2)];
        let chosen: Vec<u8> = bytes.chunks(STRETCHES).map(|part| return u8::from(part.iter().all(|byte| return *byte < 4))).collect();
        let mut writer = Writer::default();
        writer.number(1, 3);
        writer.number(STRETCHES / STRETCH - 1, 5);
        let lengths = [5_u8; LENGTH_SYMBOLS];
        writer.number(LENGTH_SYMBOLS - ALWAYS_TOLD, 4);
        lengths.iter().for_each(|length| writer.number(usize::from(*length), 4));
        // The second code is not told where the first one has nothing.
        writer.moved(&lengths, &[&codes[0][..], &codes[1][..16]].concat(), EXPECTED.to_vec());
        let choice = [2_u8; 3];
        choice.iter().for_each(|length| writer.number(usize::from(*length), 3));
        writer.moved(&choice, &chosen, vec![0, 1, 2]);
        for (part, code) in bytes.chunks(STRETCHES).zip(&chosen)
        {
            part.iter().for_each(|byte| writer.symbol(&codes[usize::from(*code)], usize::from(*byte)));
        }
        return writer.bytes();
    }

    #[test]
    fn what_was_packed_with_codes_that_take_turns_is_unpacked()
    {
        let bytes: Vec<u8> = (0..137_u8).map(|at| return if at / 10 % 3 == 0 { at % 16 } else { at % 4 }).collect();
        let packed = packed(&bytes);
        assert_eq!(unpacked(&packed, bytes.len()).expect("it is whole"), bytes);
        assert!(unpacked(&packed[..packed.len() - 1], bytes.len()).expect_err("cut").contains("cut short"));
        assert!(unpacked(&[&packed[..], &[0, 0]].concat(), bytes.len()).is_err(), "something is left over");
        assert!(unpacked(&packed, 0).is_err());
        assert!(unpacked(&[0xFF; 40], 100).is_err(), "bits that are no code");
    }
}
