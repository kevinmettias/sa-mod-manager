//! The PSO container inside a decrypted GTA V save: the `PSIN` data chunk, the
//! `PMAP` block map, the `PSCH` schema and the `CHKS` checksum.
//!
//! The container describes itself. Every block names its structure by hash and
//! the schema names every member by hash, so values are found by name and never
//! by a fixed offset. All integers are big-endian. The format is documented in
//! `docs/formats/gta-v-save.md`.

use crate::jooat::{jooat_digest, jooat_update};
use crate::{read_u16_be, read_u32_be};

const CHUNK_HEADER: usize = 8;
const MAP_HEADER: usize = 16;
const MAP_ENTRY: usize = 16;
const SCHEMA_HEADER: usize = 12;
const SCHEMA_ENTRY: usize = 8;
const STRUCTURE_HEADER: usize = 12;
const MEMBER_ENTRY: usize = 12;
const CHECKSUM_CHUNK: usize = 20;
/// The seed of the JOOAT hash a `CHKS` chunk stores.
pub(crate) const CHECKSUM_SEED: u32 = 0x3fac_7125;

/// Member type codes the progress reader uses.
pub(crate) const KIND_INT: u8 = 0x05;
/// The game's own blocks store some counts without a sign.
pub(crate) const KIND_UNSIGNED: u8 = 0x06;
pub(crate) const KIND_FLOAT: u8 = 0x07;
/// Three floats and an unused word.
pub(crate) const KIND_VECTOR: u8 = 0x09;
pub(crate) const KIND_STRING: u8 = 0x0b;
pub(crate) const KIND_STRUCTURE: u8 = 0x0c;
pub(crate) const KIND_ARRAY: u8 = 0x0d;

/// One block of the data chunk, holding one structure or an array of them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block
{
    pub(crate) type_hash: u32,
    pub(crate) offset: usize,
    pub(crate) length: usize,
}

/// One member of a structure in the schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Member
{
    pub(crate) name_hash: u32,
    pub(crate) kind: u8,
    pub(crate) offset: usize,
    pub(crate) reference: u32,
}

/// The stored and recomputed container checksum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Checksum
{
    pub(crate) stored: u32,
    pub(crate) computed: u32,
    /// Where the hash is stored in the body.
    pub(crate) at: usize,
}

/// A parsed container over a decrypted save body.
pub(crate) struct Container<'a>
{
    body: &'a [u8],
    schema: usize,
    structure_count: usize,
    pub(crate) blocks: Vec<Block>,
    pub(crate) checksum: Checksum,
}

impl<'a> Container<'a>
{
    /// Parse a body that starts with `PSIN`. `None` when a chunk is missing or
    /// a table runs past the body.
    pub(crate) fn parse(body: &'a [u8]) -> Option<Self>
    {
        let data = Chunk::read(body, 0)?;
        if data.magic != *b"PSIN"
        {
            return None;
        }
        let mut map = None;
        let mut schema = None;
        let mut checksum = None;
        let mut next = data.end;
        while checksum.is_none()
        {
            let chunk = Chunk::read(body, next)?;
            match &chunk.magic
            {
                b"PMAP" => map = Some(chunk),
                b"PSCH" => schema = Some(chunk),
                b"CHKS" => checksum = Some(read_checksum(body, chunk)?),
                _ =>
                {}
            }
            next = chunk.end;
        }
        let schema = schema?;
        let structure_count = usize::try_from(read_u32_be(body, schema.start.checked_add(8)?)?).ok()?;
        return Some(Self {
            body,
            schema: schema.start,
            structure_count,
            blocks: read_blocks(body, map?, data.end)?,
            checksum: checksum?,
        });
    }

    /// The bytes the container's offsets index.
    pub(crate) fn body(&self) -> &'a [u8]
    {
        return self.body;
    }

    /// The members of the structure named by `type_hash`, in schema order.
    pub(crate) fn members(&self, type_hash: u32) -> Option<Vec<Member>>
    {
        let definition = self.structure_offset(type_hash)?;
        let head = read_u32_be(self.body, definition)?;
        // The top byte is 0 for a structure and 1 for an enumeration.
        if head >> 24 != 0
        {
            return None;
        }
        let count = usize::try_from(head & 0xffff).ok()?;
        let mut members = Vec::with_capacity(count);
        for index in 0..count
        {
            let entry = definition
                .checked_add(STRUCTURE_HEADER)?
                .checked_add(index.checked_mul(MEMBER_ENTRY)?)?;
            members.push(read_member(self.body, entry)?);
        }
        return Some(members);
    }

    /// One member of the structure named by `type_hash`.
    pub(crate) fn member(&self, type_hash: u32, name_hash: u32) -> Option<Member>
    {
        return self
            .members(type_hash)?
            .into_iter()
            .find(|member| return member.name_hash == name_hash);
    }

    /// How many bytes one structure named by `type_hash` takes.
    pub(crate) fn size(&self, type_hash: u32) -> Option<usize>
    {
        let at = self.structure_offset(type_hash)?.checked_add(4)?;
        return usize::try_from(read_u32_be(self.body, at)?).ok();
    }

    /// The first block of structures named by `type_hash`.
    pub(crate) fn block(&self, type_hash: u32) -> Option<Block>
    {
        return self
            .blocks
            .iter()
            .copied()
            .find(|block| return block.type_hash == type_hash);
    }

    fn structure_offset(&self, type_hash: u32) -> Option<usize>
    {
        let index_start = self.schema.checked_add(SCHEMA_HEADER)?;
        for index in 0..self.structure_count
        {
            let entry = index_start.checked_add(index.checked_mul(SCHEMA_ENTRY)?)?;
            if read_u32_be(self.body, entry)? != type_hash
            {
                continue;
            }
            let relative = read_u32_be(self.body, entry.checked_add(4)?)?;
            return self.schema.checked_add(usize::try_from(relative).ok()?);
        }
        return None;
    }
}

/// One length-prefixed chunk; the length covers its own 8-byte header.
#[derive(Clone, Copy)]
struct Chunk
{
    magic: [u8; 4],
    start: usize,
    end: usize,
}

impl Chunk
{
    fn read(body: &[u8], start: usize) -> Option<Self>
    {
        let magic = body.get(start..start.checked_add(4)?)?.try_into().ok()?;
        let length = usize::try_from(read_u32_be(body, start.checked_add(4)?)?).ok()?;
        let end = start.checked_add(length)?;
        if length < CHUNK_HEADER || end > body.len()
        {
            return None;
        }
        return Some(Self { magic, start, end });
    }
}

fn read_blocks(body: &[u8], map: Chunk, data_end: usize) -> Option<Vec<Block>>
{
    let count = usize::from(read_u16_be(body, map.start.checked_add(12)?)?);
    let mut blocks = Vec::with_capacity(count);
    for index in 0..count
    {
        let entry = map
            .start
            .checked_add(MAP_HEADER)?
            .checked_add(index.checked_mul(MAP_ENTRY)?)?;
        if entry.checked_add(MAP_ENTRY)? > map.end
        {
            return None;
        }
        let block = Block {
            type_hash: read_u32_be(body, entry)?,
            offset: usize::try_from(read_u32_be(body, entry.checked_add(4)?)?).ok()?,
            length: usize::try_from(read_u32_be(body, entry.checked_add(12)?)?).ok()?,
        };
        if block.offset.checked_add(block.length)? > data_end
        {
            return None;
        }
        blocks.push(block);
    }
    return Some(blocks);
}

/// A member's offset is 18 bits: the low 16 are stored as a half-word and the
/// high 2 are the top bits of the subtype byte before it.
fn read_member(body: &[u8], entry: usize) -> Option<Member>
{
    let kind = body.get(entry.checked_add(4)?).copied()?;
    let subtype = body.get(entry.checked_add(5)?).copied()?;
    let low = usize::from(read_u16_be(body, entry.checked_add(6)?)?);
    let high = usize::from(subtype >> 6).checked_shl(16)?;
    return Some(Member {
        name_hash: read_u32_be(body, entry)?,
        kind,
        offset: low | high,
        reference: read_u32_be(body, entry.checked_add(8)?)?,
    });
}

/// The stored hash covers every byte up to the end of the `CHKS` chunk, with
/// the chunk's own size and hash words taken as zero.
fn read_checksum(body: &[u8], chunk: Chunk) -> Option<Checksum>
{
    if chunk.end.checked_sub(chunk.start)? != CHECKSUM_CHUNK
    {
        return None;
    }
    let zeroed_from = chunk.start.checked_add(8)?;
    let zeroed_to = chunk.start.checked_add(16)?;
    let mut state = jooat_update(CHECKSUM_SEED, body.get(..zeroed_from)?);
    state = jooat_update(state, &[0u8; 8]);
    state = jooat_update(state, body.get(zeroed_to..chunk.end)?);
    let at = chunk.start.checked_add(12)?;
    return Some(Checksum {
        stored: read_u32_be(body, at)?,
        computed: jooat_digest(state),
        at,
    });
}
