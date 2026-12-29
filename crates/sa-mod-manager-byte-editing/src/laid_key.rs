//! A key that was laid over the bytes of a file again and again, with exclusive or. Games hide their saves that way,
//! and it hides little: where the save has a zero, the key itself stands.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

/// Longer keys are not laid over again and again, but made by a calculation that nobody can guess.
const LONGEST_KEY: usize = 256;
/// Each byte of the key has to be seen so often.
const FEWEST_TURNS: usize = 24;
/// So much of a file is enough to find the key.
const SAMPLE: usize = 1 << 16;
/// How often two bytes are the same by chance is one time in 256. In what is packed or well encrypted it is not more,
/// for no length of a key.
const MORE_THAN_CHANCE: f64 = 0.02;
/// In a text it is more than this, as some letters are far more common than others.
const LIKE_TEXT: f64 = 0.04;
/// Where a save is empty, the key stands again and again. So many bytes in a row that come again are no chance.
const RHYTHM: usize = 12;
/// This share of a save has to be such room.
const LEAST_ROOM: f64 = 0.01;
/// A file with more zeros than this has no key over it, and one without it has at least so many.
const ZEROS_OF_HIDDEN: f64 = 0.1;
const ZEROS_OF_PLAIN: f64 = 0.2;
/// The part without the key at the beginning of a file is no longer.
const LONGEST_HEADER: usize = 4096;

/// A key, and from where on it lies over the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaidKey
{
    /// Its first byte lies at `from`.
    pub key: Vec<u8>,
    pub from: u64,
    /// What is below it is text.
    pub is_text: bool,
}

/// Bytes with the key laid over them, or taken off: both is the same.
#[must_use]
pub fn with_key(bytes: &[u8], key: &[u8]) -> Vec<u8>
{
    return bytes.iter().zip(key.iter().cycle()).map(|(byte, key)| return byte ^ key).collect();
}

/// Work out the key that lies over a file. Nothing when there is none, or none that is laid over it again and again.
#[must_use]
pub fn find_key(bytes: &[u8]) -> Option<LaidKey>
{
    // The beginning is often a header without the key, so the middle tells more.
    let start = bytes.len().saturating_sub(SAMPLE) / 2;
    let sample = bytes.get(start..start.saturating_add(SAMPLE).min(bytes.len()))?;
    if share_of(sample, |byte| return byte == 0) >= ZEROS_OF_HIDDEN || share_of(sample, is_letter) > 0.9
    {
        return None;
    }
    let likeness: Vec<f64> = (1..=longest_key(sample)).map(|length| return alike(sample, length)).collect();
    // Lines of a text can repeat like empty room does, so it is asked first whether it is one.
    let text = key_of_text(sample, &likeness).map(|key| return (key, true));
    let (mut key, is_text) = text.or_else(|| return by_rhythm(sample).or_else(|| return by_likeness(sample, &likeness)).map(|key| return (key, false)))?;
    let length = key.len();
    // The key was found from the beginning of the sample on. Its first byte is wanted for the beginning of the file.
    let turn = length.saturating_sub(start.checked_rem(length)?).checked_rem(length)?;
    key.rotate_left(turn);
    shorten(&mut key);
    if key.iter().all(|byte| return *byte == 0)
    {
        return None;
    }
    let from = header_length(bytes, &key, is_text);
    let turn = from.checked_rem(key.len())?;
    key.rotate_left(turn);
    return Some(LaidKey { key, from: u64::try_from(from).unwrap_or(0), is_text });
}

fn longest_key(sample: &[u8]) -> usize
{
    return LONGEST_KEY.min(sample.len().checked_div(FEWEST_TURNS).unwrap_or(0));
}

/// The key below which the most common byte of each of its places is zero, when that makes sense of the whole.
fn key_of_zeros(sample: &[u8], length: usize) -> Option<Vec<u8>>
{
    let key: Vec<u8> = (0..length).map(|column| return most_common(sample, column, length)).collect();
    return (share_of(&with_key(sample, &key), |byte| return byte == 0) >= ZEROS_OF_PLAIN).then_some(key);
}

/// The key of a save with empty room, where it stands openly. The shortest rhythm is its length: rows of equal
/// records have a rhythm too, but a longer one.
fn by_rhythm(sample: &[u8]) -> Option<Vec<u8>>
{
    return (1..=longest_key(sample)).filter(|length| return room_at(sample, *length) >= LEAST_ROOM).find_map(|length| return key_of_zeros(sample, length));
}

/// The share of the bytes that stand in long rows which come again after `length` bytes.
#[expect(clippy::cast_precision_loss, reason = "a share needs no more")]
fn room_at(sample: &[u8], length: usize) -> f64
{
    let (mut row, mut all) = (0_usize, 0_usize);
    for (byte, later) in sample.iter().zip(sample.iter().skip(length))
    {
        row = if byte == later { row.saturating_add(1) } else { 0 };
        // The row counts as a whole once it is long enough.
        all = all.saturating_add(match row.cmp(&RHYTHM)
        {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Equal => RHYTHM,
            std::cmp::Ordering::Greater => 1,
        });
    }
    return all as f64 / sample.len().max(1) as f64;
}

/// The key of a text: with the right length the bytes below each byte of the key are spread as unevenly as letters are.
/// `likeness` is that of each length.
fn key_of_text(sample: &[u8], likeness: &[f64]) -> Option<Vec<u8>>
{
    /// Every multiple of the right length is as good, so it is among the first or there is none.
    const ATTEMPTS: usize = 6;
    let lengths = likeness.iter().zip(1..).filter(|(likeness, _)| return **likeness >= LIKE_TEXT).map(|(_, length)| return length).take(ATTEMPTS);
    return lengths.into_iter().find_map(|length| {
        let key: Vec<u8> = (0..length).map(|column| return best_for_text(sample, column, length)).collect();
        let text = with_key(sample, &key);
        // Something that is the same byte nearly everywhere is empty, whatever letter that byte could be.
        let commonest = most_common(&text, 0, 1);
        return (share_of(&text, is_letter) >= 0.98 && share_of(&text, |byte| return byte == commonest) < 0.5).then_some(key);
    });
}

/// The key of a save without empty room.
fn by_likeness(sample: &[u8], likeness: &[f64]) -> Option<Vec<u8>>
{
    let best = likeness.iter().copied().fold(0.0, f64::max);
    // Twice the length fits as well as the length itself, and the shortest is meant.
    let length = likeness.iter().position(|likeness| return *likeness >= best * 0.85).filter(|_| return best >= MORE_THAN_CHANCE)?;
    return key_of_zeros(sample, length.saturating_add(1));
}

fn is_letter(byte: u8) -> bool
{
    return matches!(byte, b' '..=b'~' | b'\n' | b'\r' | b'\t');
}

#[expect(clippy::cast_precision_loss, reason = "a share needs no more")]
fn share_of(bytes: &[u8], is_one: impl Fn(u8) -> bool) -> f64
{
    return bytes.iter().filter(|byte| return is_one(**byte)).count() as f64 / bytes.len().max(1) as f64;
}

fn counts(bytes: &[u8], column: usize, length: usize) -> [u64; 256]
{
    let mut counts = [0_u64; 256];
    for byte in bytes.iter().skip(column).step_by(length)
    {
        if let Some(count) = counts.get_mut(usize::from(*byte))
        {
            *count = count.saturating_add(1);
        }
    }
    return counts;
}

/// How often two bytes are the same that the same byte of a key of this length lies over.
#[expect(clippy::cast_precision_loss, reason = "a share needs no more")]
fn alike(bytes: &[u8], length: usize) -> f64
{
    let (mut pairs, mut all) = (0_u64, 0_u64);
    for column in 0..length
    {
        let counts = counts(bytes, column, length);
        let whole: u64 = counts.iter().sum();
        pairs = counts.iter().fold(pairs, |pairs, count| return pairs.saturating_add(count.saturating_mul(count.saturating_sub(1))));
        all = all.saturating_add(whole.saturating_mul(whole.saturating_sub(1)));
    }
    return pairs as f64 / all.max(1) as f64;
}

fn most_common(bytes: &[u8], column: usize, length: usize) -> u8
{
    let counts = counts(bytes, column, length);
    let most = counts.iter().enumerate().max_by_key(|(_, count)| return **count).map_or(0, |(byte, _)| return byte);
    return u8::try_from(most).unwrap_or(0);
}

/// The byte of the key below which most is written as people write.
fn best_for_text(bytes: &[u8], column: usize, length: usize) -> u8
{
    let counts = counts(bytes, column, length);
    let worth = |byte: u8| return match byte
    {
        b' ' | b'e' | b't' | b'a' | b'o' | b'i' | b'n' | b's' | b'r' => 12_i64,
        b'a'..=b'z' => 8,
        b'A'..=b'Z' | b'0'..=b'9' | b'"' | b'.' | b',' | b':' | b'=' | b'<' | b'>' | b'/' | b'_' | b'-' | b'{' | b'}' => 5,
        b'\n' | b'\r' | b'\t' | b'!'..=b'~' => 2,
        _ => -40,
    };
    let score = |key: &u8| {
        let seen = (0..=u8::MAX).zip(&counts);
        return seen.map(|(byte, count)| return worth(byte ^ key).saturating_mul(i64::try_from(*count).unwrap_or(i64::MAX))).fold(0_i64, i64::saturating_add);
    };
    return (0..=u8::MAX).max_by_key(score).unwrap_or(0);
}

/// A key that is made of a shorter one again and again is the shorter one.
fn shorten(key: &mut Vec<u8>)
{
    let length = key.len();
    let fits = |shorter: &usize| return length.checked_rem(*shorter) == Some(0) && key.iter().skip(*shorter).zip(key.iter()).all(|(later, earlier)| return later == earlier);
    if let Some(shorter) = (1..length).find(fits)
    {
        key.truncate(shorter);
    }
}

/// How many bytes at the beginning have no key over them: there the bytes make more sense as they are.
fn header_length(bytes: &[u8], key: &[u8], is_text: bool) -> usize
{
    let worth = |byte: u8| return match byte
    {
        0 if !is_text => 2_i64,
        byte if is_letter(byte) => 1,
        _ => 0,
    };
    let (mut sum, mut best, mut end) = (0_i64, 0_i64, 0_usize);
    for (index, (byte, key)) in bytes.iter().zip(key.iter().cycle()).take(LONGEST_HEADER).enumerate()
    {
        sum = sum.saturating_add(worth(*byte)).saturating_sub(worth(byte ^ key));
        if sum > best
        {
            (best, end) = (sum, index.saturating_add(1));
        }
    }
    // One or two bytes make sense by chance.
    return if best < 4 { 0 } else { end.next_multiple_of(4) };
}
