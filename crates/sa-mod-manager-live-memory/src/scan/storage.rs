//! What a scan keeps between two looks, and how it is written into a file, so that a
//! scan can go on in another run of the program.

use super::{Candidate, Scan, Sought};
use sa_mod_manager_byte_editing::search::BytePattern;
use sa_mod_manager_byte_editing::values::NumberKind;

const HEAD: &[u8] = b"SAMMSCN2";

/// A stretch of memory as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Block
{
    pub(super) at: u64,
    pub(super) bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Found
{
    /// Every place of these stretches.
    Everything(Vec<Block>),
    Listed(Vec<Candidate>),
}

impl Found
{
    /// How many bytes it takes in the memory of this program.
    pub(super) fn room(&self) -> usize
    {
        return match self
        {
            Self::Everything(blocks) => blocks.iter().map(|block| return block.bytes.len()).fold(0, usize::saturating_add),
            Self::Listed(places) => places.len().saturating_mul(size_of::<Candidate>()),
        };
    }
}

fn put(into: &mut Vec<u8>, bytes: &[u8])
{
    into.extend(u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_le_bytes());
    into.extend(bytes);
}

struct Reader<'bytes>(&'bytes [u8]);

impl<'bytes> Reader<'bytes>
{
    fn number(&mut self) -> Option<u64>
    {
        let (own, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        return Some(u64::from_le_bytes(*own));
    }

    fn bytes(&mut self) -> Option<&'bytes [u8]>
    {
        let length = usize::try_from(self.number()?).ok()?;
        let (own, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        return Some(own);
    }
}

impl Scan
{
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8>
    {
        let mut bytes = HEAD.to_vec();
        let (word, value) = match &self.sought
        {
            Sought::Number(kind) => ("number", kind.id().to_string()),
            Sought::Pattern(pattern) => ("pattern", pattern.to_string()),
        };
        put(&mut bytes, word.as_bytes());
        put(&mut bytes, value.as_bytes());
        bytes.extend(self.alignment.to_le_bytes());
        match &self.found
        {
            Found::Everything(blocks) => {
                put(&mut bytes, b"everything");
                for block in blocks
                {
                    bytes.extend(block.at.to_le_bytes());
                    put(&mut bytes, &block.bytes);
                }
            }
            Found::Listed(places) => {
                put(&mut bytes, b"listed");
                for place in places
                {
                    bytes.extend(place.at.to_le_bytes());
                    bytes.extend(place.before);
                    bytes.extend(place.first);
                }
            }
        }
        return bytes;
    }

    /// # Errors
    /// When the file is none that [`Scan::to_bytes`] made.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String>
    {
        return read(bytes).ok_or_else(|| return "the file with the scan is damaged; begin a new one".to_string());
    }
}

fn read(bytes: &[u8]) -> Option<Scan>
{
    let mut reader = Reader(bytes.strip_prefix(HEAD)?);
    let is_number = reader.bytes()? == b"number";
    let value = std::str::from_utf8(reader.bytes()?).ok()?;
    let sought = if is_number { Sought::Number(NumberKind::from_id(value)?) } else { Sought::Pattern(BytePattern::parse(value).ok()?) };
    let alignment = reader.number()?;
    let is_everything = reader.bytes()? == b"everything";
    let mut blocks = Vec::new();
    let mut places = Vec::new();
    while !reader.0.is_empty()
    {
        let at = reader.number()?;
        if is_everything
        {
            blocks.push(Block { at, bytes: reader.bytes()?.to_vec() });
        }
        else
        {
            places.push(Candidate { at, before: reader.number()?.to_le_bytes(), first: reader.number()?.to_le_bytes() });
        }
    }
    let found = if is_everything { Found::Everything(blocks) } else { Found::Listed(places) };
    return Some(Scan { sought, alignment, found, earlier: Vec::new() });
}
