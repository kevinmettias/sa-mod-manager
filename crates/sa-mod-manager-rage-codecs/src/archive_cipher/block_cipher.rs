//! AES-256 decryption of single blocks with lookup tables.
//!
//! Scripts are decrypted sixteen times over inside a sandbox that counts every
//! instruction. There the bit-sliced code of the `aes` crate takes about five
//! times as long, and what it protects against does not matter here: the key
//! lies open in the game's own executable. The tests hold this code against
//! that crate.

const ROUNDS: usize = 14;
const KEY_WORDS: usize = 8;
/// The polynomial AES reduces its products by, without the highest bit.
const REDUCTION: u8 = 0x1B;

/// The four words of a block or of a round key.
type Words = [u32; 4];

/// The substitution of every byte and, second, its inverse.
const SUBSTITUTIONS: ([u8; 256], [u8; 256]) = substitutions();
/// What one byte adds to its column when it is substituted back and mixed back.
/// The other three positions in a column take the same word rotated.
const UNMIXED: [u32; 256] = unmixed_columns();

const fn double(value: u8) -> u8
{
    let shifted = value << 1;
    return if value & 0x80 == 0 { shifted } else { shifted ^ REDUCTION };
}

const fn product(mut left: u8, mut right: u8) -> u8
{
    let mut sum = 0;
    while right != 0
    {
        if right & 1 == 1
        {
            sum ^= left;
        }
        left = double(left);
        right >>= 1;
    }
    return sum;
}

#[expect(clippy::indexing_slicing, reason = "a table of 256 indexed by a byte, at compile time")]
const fn substitutions() -> ([u8; 256], [u8; 256])
{
    let mut forward = [0u8; 256];
    let mut backward = [0u8; 256];
    // 3 generates every value but zero, and its inverse 0xF6 the inverse of it.
    let (mut value, mut inverse) = (1u8, 1u8);
    loop
    {
        let spread = inverse
            ^ inverse.rotate_left(1)
            ^ inverse.rotate_left(2)
            ^ inverse.rotate_left(3)
            ^ inverse.rotate_left(4);
        forward[value as usize] = spread ^ 0x63;
        value = product(value, 3);
        inverse = product(inverse, 0xF6);
        if value == 1
        {
            break;
        }
    }
    forward[0] = 0x63;
    let mut index = 0u8;
    loop
    {
        backward[forward[index as usize] as usize] = index;
        index = index.wrapping_add(1);
        if index == 0
        {
            return (forward, backward);
        }
    }
}

#[expect(clippy::indexing_slicing, reason = "a table of 256 indexed by a byte, at compile time")]
const fn unmixed_columns() -> [u32; 256]
{
    let mut columns = [0u32; 256];
    let mut index = 0u8;
    loop
    {
        columns[index as usize] = unmixed(SUBSTITUTIONS.1[index as usize]);
        index = index.wrapping_add(1);
        if index == 0
        {
            return columns;
        }
    }
}

const fn unmixed(value: u8) -> u32
{
    return u32::from_be_bytes([
        product(value, 0x0E),
        product(value, 0x09),
        product(value, 0x0D),
        product(value, 0x0B),
    ]);
}

fn from_table<Value: Copy + Default>(table: &[Value; 256], index: u8) -> Value
{
    return table.get(usize::from(index)).copied().unwrap_or_default();
}

fn substituted(word: u32) -> u32
{
    let bytes = word.to_be_bytes();
    return u32::from_be_bytes(bytes.map(|byte| return from_table(&SUBSTITUTIONS.0, byte)));
}

/// Decrypts blocks with one key.
pub(super) struct BlockCipher
{
    /// The round keys in the order decryption needs them.
    first: Words,
    middle: [Words; ROUNDS - 1],
    last: Words,
}

impl BlockCipher
{
    pub(super) fn new(key: &[u8; KEY_WORDS * 4]) -> Self
    {
        let words = expanded(key);
        let round_key = |round: usize| -> Words {
            let start = round.saturating_mul(4);
            return std::array::from_fn(|column| {
                return words.get(start.saturating_add(column)).copied().unwrap_or(0);
            });
        };
        // The middle keys are mixed back beforehand, so that each round can do
        // all of its steps with one lookup per byte.
        let mix_back = |word: u32| {
            let [first, second, third, fourth] = word.to_be_bytes();
            return unmixed(first)
                ^ unmixed(second).rotate_right(8)
                ^ unmixed(third).rotate_right(16)
                ^ unmixed(fourth).rotate_right(24);
        };
        return Self {
            first: round_key(ROUNDS),
            middle: std::array::from_fn(|index| {
                let round = ROUNDS.saturating_sub(index).saturating_sub(1);
                return round_key(round).map(mix_back);
            }),
            last: round_key(0),
        };
    }

    /// Decrypt one block several times over.
    pub(super) fn decrypt(&self, block: &mut [u8; 16], passes: usize)
    {
        let mut words = words_of(block);
        for _ in 0..passes
        {
            words = self.pass(words);
        }
        for (bytes, word) in block.chunks_exact_mut(4).zip(words)
        {
            bytes.copy_from_slice(&word.to_be_bytes());
        }
    }

    fn pass(&self, words: Words) -> Words
    {
        let mut state = combined(words, self.first);
        for round_key in &self.middle
        {
            state = combined(from_shifted_rows(state, unmixed_column), *round_key);
        }
        return combined(from_shifted_rows(state, substituted_back), self.last);
    }
}

/// Every column of the next state from the four bytes that the shifted rows
/// bring together in it.
fn from_shifted_rows([a, b, c, d]: Words, column: impl Fn([u8; 4]) -> u32) -> Words
{
    let [a, b, c, d] = [a, b, c, d].map(u32::to_be_bytes);
    return [
        column([a[0], d[1], c[2], b[3]]),
        column([b[0], a[1], d[2], c[3]]),
        column([c[0], b[1], a[2], d[3]]),
        column([d[0], c[1], b[2], a[3]]),
    ];
}

fn unmixed_column([first, second, third, fourth]: [u8; 4]) -> u32
{
    return from_table(&UNMIXED, first)
        ^ from_table(&UNMIXED, second).rotate_right(8)
        ^ from_table(&UNMIXED, third).rotate_right(16)
        ^ from_table(&UNMIXED, fourth).rotate_right(24);
}

fn substituted_back(bytes: [u8; 4]) -> u32
{
    return u32::from_be_bytes(bytes.map(|byte| return from_table(&SUBSTITUTIONS.1, byte)));
}

fn combined(mut words: Words, others: Words) -> Words
{
    for (word, other) in words.iter_mut().zip(others)
    {
        *word ^= other;
    }
    return words;
}

fn words_of(block: &[u8; 16]) -> Words
{
    let mut words = [0; 4];
    for (word, bytes) in words.iter_mut().zip(block.chunks_exact(4))
    {
        *word = <[u8; 4]>::try_from(bytes).map_or(0, u32::from_be_bytes);
    }
    return words;
}

/// The words of all round keys, in the order encryption uses them.
fn expanded(key: &[u8; KEY_WORDS * 4]) -> Vec<u32>
{
    let mut words: Vec<u32> = key
        .chunks_exact(4)
        .map(|bytes| return <[u8; 4]>::try_from(bytes).map_or(0, u32::from_be_bytes))
        .collect();
    let mut round_constant = 1u8;
    while let (Some(previous), Some(earlier)) =
        (words.last().copied(), words.iter().nth_back(KEY_WORDS - 1).copied())
        && words.len() < (ROUNDS + 1) * 4
    {
        let changed = match words.len() % KEY_WORDS
        {
            0 =>
            {
                let constant = u32::from_be_bytes([round_constant, 0, 0, 0]);
                round_constant = double(round_constant);
                substituted(previous.rotate_left(8)) ^ constant
            }
            4 => substituted(previous),
            _ => previous,
        };
        words.push(earlier ^ changed);
    }
    return words;
}
