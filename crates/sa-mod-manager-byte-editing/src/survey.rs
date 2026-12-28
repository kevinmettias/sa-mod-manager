//! What a file is like as a whole: how often each byte is in it, how full of information
//! each part is, and the texts in it.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::source::ByteSource;
use crate::values::TextKind;
use std::ops::Range;

const WINDOW: usize = 1 << 20;

/// How often each byte is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Histogram
{
    pub counts: Vec<u64>,
    pub total: u64,
}

impl Histogram
{
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self
    {
        let mut histogram = Self { counts: vec![0; 256], total: 0 };
        histogram.take(bytes);
        return histogram;
    }

    fn take(&mut self, bytes: &[u8])
    {
        for byte in bytes
        {
            if let Some(count) = self.counts.get_mut(usize::from(*byte))
            {
                *count = count.saturating_add(1);
            }
        }
        self.total = self.total.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    }

    /// How many bits of information a byte has here: 0 when all are the same, near 8 for
    /// what is packed or encrypted.
    #[must_use]
    #[expect(clippy::cast_precision_loss, reason = "a share needs no more")]
    pub fn entropy(&self) -> f64
    {
        let total = self.total.max(1) as f64;
        let shares = self.counts.iter().filter(|count| return **count > 0).map(|count| return *count as f64 / total);
        return shares.map(|share| return -share * share.log2()).sum::<f64>().abs();
    }
}

/// One stretch of a file, and how full it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntropyBlock
{
    pub at: u64,
    pub entropy: f64,
}

/// The whole file counted, and `blocks` stretches of it for a graph.
///
/// # Errors
/// When some of it cannot be read.
pub fn survey(source: &dyn ByteSource, blocks: u64) -> Result<(Histogram, Vec<EntropyBlock>), String>
{
    let mut whole = Histogram::of(&[]);
    let mut shares = Vec::new();
    // A block of fewer bytes than there are values looks emptier than it is.
    let length = source.end().div_ceil(blocks.max(1)).max(256);
    let mut at = 0;
    while at < source.end()
    {
        let end = at.saturating_add(length).min(source.end());
        let mut block = Histogram::of(&[]);
        let mut from = at;
        while from < end
        {
            let left = usize::try_from(end.saturating_sub(from)).unwrap_or(usize::MAX).min(WINDOW);
            let bytes = source.bytes(from, left).ok_or_else(|| return format!("nothing can be read at {from:#x}"))?;
            block.take(&bytes);
            from = from.saturating_add(u64::try_from(left).unwrap_or(u64::MAX));
        }
        for (count, more) in whole.counts.iter_mut().zip(&block.counts)
        {
            *count = count.saturating_add(*more);
        }
        whole.total = whole.total.saturating_add(block.total);
        shares.push(EntropyBlock { at, entropy: block.entropy() });
        at = end;
    }
    return Ok((whole, shares));
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundText
{
    pub at: u64,
    pub kind: TextKind,
    pub text: String,
}

/// Every run of at least `shortest` readable characters in `range`, of one byte each or of two.
#[must_use]
pub fn texts(source: &dyn ByteSource, range: Range<u64>, shortest: usize, limit: usize) -> Vec<FoundText>
{
    let mut runs = Runs { shortest: shortest.max(1), limit, found: Vec::new(), narrow: Run::default(), wide: [Run::default(), Run::default()] };
    let mut at = range.start;
    let end = range.end.min(source.end());
    let mut before = None;
    while at < end && runs.found.len() < limit
    {
        let left = usize::try_from(end.saturating_sub(at)).unwrap_or(usize::MAX).min(WINDOW);
        let bytes = source.bytes_up_to(at, left);
        if bytes.is_empty()
        {
            break;
        }
        for byte in bytes
        {
            runs.take(at, before, byte);
            before = Some(byte);
            at = at.saturating_add(1);
        }
    }
    runs.finish();
    runs.found.sort_by_key(|text| return text.at);
    runs.found.truncate(limit);
    return runs.found;
}

/// Readable characters that follow each other.
#[derive(Default)]
struct Run
{
    at: u64,
    text: String,
}

struct Runs
{
    shortest: usize,
    limit: usize,
    found: Vec<FoundText>,
    narrow: Run,
    /// One for the characters that begin at even places and one for the odd.
    wide: [Run; 2],
}

fn is_readable(byte: u8) -> bool
{
    return byte.is_ascii_graphic() || matches!(byte, b' ' | b'\t');
}

impl Run
{
    fn add(&mut self, at: u64, byte: u8)
    {
        if self.text.is_empty()
        {
            self.at = at;
        }
        self.text.push(char::from(byte));
    }

    fn end(&mut self, kind: TextKind, shortest: usize) -> Option<FoundText>
    {
        let text = std::mem::take(&mut self.text);
        return (text.len() >= shortest).then_some(FoundText { at: self.at, kind, text });
    }
}

impl Runs
{
    fn take(&mut self, at: u64, before: Option<u8>, byte: u8)
    {
        if self.found.len() >= self.limit
        {
            return;
        }
        if is_readable(byte)
        {
            self.narrow.add(at, byte);
        }
        else
        {
            self.found.extend(self.narrow.end(TextKind::Utf8, self.shortest));
        }
        // The second byte of a character of two decides about it.
        let Some(first) = before else
        {
            return;
        };
        let place = at.saturating_sub(1);
        let [even, odd] = &mut self.wide;
        let run = if place.is_multiple_of(2) { even } else { odd };
        if is_readable(first) && byte == 0
        {
            run.add(place, first);
        }
        else
        {
            self.found.extend(run.end(TextKind::Utf16, self.shortest));
        }
    }

    fn finish(&mut self)
    {
        self.found.extend(self.narrow.end(TextKind::Utf8, self.shortest));
        for run in &mut self.wide
        {
            self.found.extend(run.end(TextKind::Utf16, self.shortest));
        }
    }
}
