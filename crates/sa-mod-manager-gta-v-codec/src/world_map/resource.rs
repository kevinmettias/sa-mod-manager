//! Texture dictionaries inside a game archive, found without the archive's
//! index.
//!
//! A resource starts on a 512-byte block: 16 bytes the reader does not need,
//! then a raw deflate stream. Inflated, it is a system segment followed by a
//! graphics segment; a pointer names its segment in its top four bits.

use std::ops::Range;

use miniz_oxide::inflate::decompress_to_vec_with_limit;

use super::pixels::PixelFormat;
use super::{Archive, MAP_ARCHIVE};
use crate::{CodecError, read_u16_le, read_u32_le};

pub(super) const BLOCK_BYTES: usize = 512;
/// The bytes before a resource's stream.
pub(super) const RESOURCE_HEADER: usize = 16;
/// The first system page, which holds a map tile's whole dictionary.
pub(super) const SYSTEM_PAGE: usize = 0x2000;
/// Enough packed bytes to inflate the first system page.
const PAGE_INPUT: usize = SYSTEM_PAGE + 0x400;
/// The largest system segment a map tile's dictionary may have.
const MAX_SYSTEM_BYTES: usize = 0x1_0000;
/// The largest side of one tile; the game's own are 512 and 1024.
const MAX_TILE_SIDE: usize = 2048;
/// How far into the graphics segment a sheet may end.
const MAX_SHEET_END: usize = 16 * 1024 * 1024;
const SYSTEM_SEGMENT: u32 = 5;
const GRAPHICS_SEGMENT: u32 = 6;
const GRAPHICS_START: u32 = 0x6000_0000;
/// What of a pointer is the offset in its segment.
const OFFSET_IN_SEGMENT: u32 = 0x0fff_ffff;

/// Offsets in the dictionary at the start of the system segment.
const PAGES_POINTER: usize = 0x08;
/// How many pages the system segment has, in what the pointer leads to.
const SYSTEM_PAGE_COUNT: usize = 0x08;
const TEXTURE_LIST: usize = 0x30;
const TEXTURE_LIST_ENTRY: usize = 8;
const TEXTURE_COUNT: usize = 0x38;
/// Where a texture record of either game has the name.
const NAME_POINTER: usize = 0x28;
/// Offsets in a texture record of GTA V Enhanced.
const PIXEL_BLOCK_COUNT: usize = 0x08;
const PIXEL_BLOCK_BYTES: usize = 0x0c;
const WIDTH: usize = 0x18;
const HEIGHT: usize = 0x1a;
const FORMAT: usize = 0x1f;
const LEVELS: usize = 0x22;
const DATA_POINTER: usize = 0x38;
/// The same in the older game, GTA V Legacy. It has the bytes in a line of pixels
/// in place of the blocks.
const LEGACY_WIDTH: usize = 0x50;
const LEGACY_HEIGHT: usize = 0x52;
const LEGACY_LINE_BYTES: usize = 0x56;
const LEGACY_FORMAT: usize = 0x58;
const LEGACY_LEVELS: usize = 0x5d;
const LEGACY_DATA_POINTER: usize = 0x70;

/// Fields of a dynamic deflate block's own header.
const DYNAMIC_BLOCK: u128 = 2;
const FIRST_CODE_LENGTH_BIT: u32 = 17;
const CODE_LENGTH_BITS: u32 = 3;
/// The most literal and distance codes a header may declare, less their base.
const MAX_CODE_COUNT: u128 = 29;
/// What the code lengths of a complete code add up to.
const COMPLETE_CODE: u32 = 128;

/// One texture's largest level, still block-compressed.
pub(super) struct TextureData
{
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) format: PixelFormat,
    pub(super) blocks: Vec<u8>,
}

/// Whether a resource with a dynamic deflate stream may start at `block`. The
/// stream's first code must be complete, which almost no other data is.
pub(super) fn starts_deflate_stream(block: &[u8]) -> bool
{
    let Some(head) = block
        .get(RESOURCE_HEADER..)
        .and_then(|bytes| return bytes.first_chunk::<16>())
    else
    {
        return false;
    };
    let bits = u128::from_le_bytes(*head);
    let field = |at: u32, mask: u128| return bits.checked_shr(at).unwrap_or(0) & mask;
    if field(1, 0b11) != DYNAMIC_BLOCK
        || field(3, 0x1f) > MAX_CODE_COUNT
        || field(8, 0x1f) > MAX_CODE_COUNT
    {
        return false;
    }
    let lengths = u32::try_from(field(13, 0xf)).unwrap_or(0).saturating_add(4);
    let mut used = 0u32;
    for index in 0..lengths
    {
        let at = FIRST_CODE_LENGTH_BIT.saturating_add(index.saturating_mul(CODE_LENGTH_BITS));
        let length = u32::try_from(field(at, 0b111)).unwrap_or(0);
        if length != 0
        {
            used = used.saturating_add(COMPLETE_CODE.checked_shr(length).unwrap_or(0));
        }
    }
    return used == COMPLETE_CODE;
}

/// Read the single texture of the dictionary at `block_at` when `wants` its
/// name. `None` for every other kind of data.
pub(super) fn read_texture(
    archive: &mut Archive<'_>,
    block_at: u64,
    wants: &mut dyn FnMut(&str) -> bool,
) -> Result<Option<TextureData>, CodecError>
{
    let stream_at = block_at.saturating_add(RESOURCE_HEADER as u64);
    let head = archive.read_up_to(stream_at, PAGE_INPUT)?;
    let Some(record) = TextureRecord::read_only_one(&inflate_prefix(&head, SYSTEM_PAGE)) else
    {
        return Ok(None);
    };
    if !wants(&record.name)
    {
        return Ok(None);
    }
    let refusal = |reason: &str| {
        return CodecError::usage(format!("map tile `{}` {reason}", record.name));
    };
    let data_bytes = record
        .data_bytes()
        .ok_or_else(|| return refusal("has a size or pixel format the map cannot use"))?;
    let limit = data_bytes.saturating_add(MAX_SYSTEM_BYTES);
    let packed = archive.read_up_to(stream_at, limit)?;
    let inflated = decompress_to_vec_with_limit(&packed, limit)
        .map_err(|_| return refusal("does not inflate to its declared size"))?;
    // The graphics segment holds nothing but the pixels and ends the resource.
    let system_bytes = inflated.len().checked_sub(data_bytes).filter(|bytes| {
        return *bytes >= SYSTEM_PAGE && bytes.checked_rem(SYSTEM_PAGE) == Some(0);
    });
    let blocks = system_bytes
        .and_then(|start| return inflated.get(start..))
        .ok_or_else(|| return refusal("does not inflate to its declared size"))?;
    return Ok(Some(TextureData {
        width: record.width,
        height: record.height,
        format: record.format,
        blocks: blocks.to_vec(),
    }));
}

/// Read the texture `name` of the dictionary at `block_at`, which may have others
/// beside it and smaller levels after the first. `None` for every other kind of
/// data, and for a dictionary without it.
pub(super) fn read_named_texture(
    archive: &mut Archive<'_>,
    block_at: u64,
    name: &str,
) -> Result<Option<TextureData>, CodecError>
{
    let stream_at = block_at.saturating_add(RESOURCE_HEADER as u64);
    let system = inflate_prefix(&archive.read_up_to(stream_at, PAGE_INPUT)?, SYSTEM_PAGE);
    let count = read_u16_le(&system, TEXTURE_COUNT).unwrap_or(0);
    let mut records = (0..usize::from(count)).filter_map(|index| return TextureRecord::read(&system, index));
    let Some(record) = records.find(|record| return record.name == name) else
    {
        return Ok(None);
    };
    let refusal = |reason: &str| {
        return CodecError::usage(format!("`{name}` in `{MAP_ARCHIVE}` {reason}"));
    };
    let place = record
        .first_level()
        .filter(|_| return has_one_system_page(&system))
        .ok_or_else(|| return refusal("has a size, place or pixel format the map cannot use"))?;
    let end = SYSTEM_PAGE.saturating_add(place.end);
    let packed = archive.read_up_to(stream_at, end.saturating_add(MAX_SYSTEM_BYTES))?;
    let inflated = inflate_prefix(&packed, end);
    let blocks = inflated
        .get(SYSTEM_PAGE.saturating_add(place.start)..end)
        .ok_or_else(|| return refusal("does not inflate to its declared size"))?;
    return Ok(Some(TextureData {
        width: record.width,
        height: record.height,
        format: record.format,
        blocks: blocks.to_vec(),
    }));
}

/// Whether the graphics segment follows the first page. A dictionary with a few
/// textures fits in it.
fn has_one_system_page(system: &[u8]) -> bool
{
    let pages = system_offset(system, PAGES_POINTER).and_then(|pages| return pages.checked_add(SYSTEM_PAGE_COUNT));
    return pages.and_then(|at| return system.get(at)) == Some(&1);
}

/// What a dictionary says about one of its textures.
struct TextureRecord
{
    name: String,
    width: usize,
    height: usize,
    format: PixelFormat,
    levels: u8,
    /// How many bytes of pixels the record speaks of.
    told_bytes: Option<usize>,
    data_pointer: u32,
}

impl TextureRecord
{
    /// The texture of a dictionary that has one.
    fn read_only_one(system: &[u8]) -> Option<Self>
    {
        if read_u16_le(system, TEXTURE_COUNT)? != 1
        {
            return None;
        }
        return Self::read(system, 0);
    }

    fn read(system: &[u8], index: usize) -> Option<Self>
    {
        system_offset(system, PAGES_POINTER)?;
        let entry = system_offset(system, TEXTURE_LIST)?.checked_add(index.checked_mul(TEXTURE_LIST_ENTRY)?)?;
        let record = system.get(system_offset(system, entry)?..)?;
        let name = system.get(system_offset(record, NAME_POINTER)?..)?;
        let name = name.split(|byte| return *byte == 0).next()?;
        let name = std::str::from_utf8(name).ok()?.to_ascii_lowercase();
        // A record of the older game has no format where the newer one keeps it.
        return match PixelFormat::from_code(record.get(FORMAT).copied()?)
        {
            Some(format) => Self::read_enhanced(record, name, format),
            None => Self::read_legacy(record, name),
        };
    }

    fn read_enhanced(record: &[u8], name: String, format: PixelFormat) -> Option<Self>
    {
        let count = usize::try_from(read_u32_le(record, PIXEL_BLOCK_COUNT)?).ok()?;
        let block_bytes = usize::try_from(read_u32_le(record, PIXEL_BLOCK_BYTES)?).ok()?;
        return Some(Self {
            name,
            width: usize::from(read_u16_le(record, WIDTH)?),
            height: usize::from(read_u16_le(record, HEIGHT)?),
            format,
            levels: record.get(LEVELS).copied()?,
            told_bytes: count.checked_mul(block_bytes),
            data_pointer: read_u32_le(record, DATA_POINTER)?,
        });
    }

    fn read_legacy(record: &[u8], name: String) -> Option<Self>
    {
        let letters = record.get(LEGACY_FORMAT..)?.first_chunk::<4>()?;
        let height = usize::from(read_u16_le(record, LEGACY_HEIGHT)?);
        let line_bytes = usize::from(read_u16_le(record, LEGACY_LINE_BYTES)?);
        return Some(Self {
            name,
            width: usize::from(read_u16_le(record, LEGACY_WIDTH)?),
            height,
            format: PixelFormat::from_letters(*letters)?,
            levels: record.get(LEGACY_LEVELS).copied()?,
            told_bytes: line_bytes.checked_mul(height),
            data_pointer: read_u32_le(record, LEGACY_DATA_POINTER)?,
        });
    }

    /// The size of the pixels, when the record describes a texture with one
    /// level at the start of the graphics segment.
    fn data_bytes(&self) -> Option<usize>
    {
        let bytes = self.first_level_bytes()?;
        if self.levels != 1 || self.data_pointer != GRAPHICS_START || self.told_bytes != Some(bytes)
        {
            return None;
        }
        return Some(bytes);
    }

    fn first_level_bytes(&self) -> Option<usize>
    {
        let blocks = blocks_along(self.width)?.checked_mul(blocks_along(self.height)?)?;
        return blocks.checked_mul(self.format.block_bytes());
    }

    /// Where in the graphics segment the pixels of the largest level lie. The
    /// smaller levels come after them.
    fn first_level(&self) -> Option<Range<usize>>
    {
        let bytes = self.first_level_bytes()?;
        if self.data_pointer >> 28 != GRAPHICS_SEGMENT || self.told_bytes? < bytes
        {
            return None;
        }
        let start = usize::try_from(self.data_pointer & OFFSET_IN_SEGMENT).ok()?;
        let end = start.checked_add(bytes).filter(|end| return *end <= MAX_SHEET_END)?;
        return Some(start..end);
    }
}

/// How many 4-pixel blocks lie along one side of a tile.
fn blocks_along(pixels: usize) -> Option<usize>
{
    if pixels == 0 || pixels > MAX_TILE_SIDE || pixels.checked_rem(4)? != 0
    {
        return None;
    }
    return pixels.checked_div(4);
}

/// The offset held by the 64-bit system pointer at `at`.
pub(super) fn system_offset(bytes: &[u8], at: usize) -> Option<usize>
{
    let pointer = read_u32_le(bytes, at)?;
    if pointer >> 28 != SYSTEM_SEGMENT || read_u32_le(bytes, at.checked_add(4)?)? != 0
    {
        return None;
    }
    return usize::try_from(pointer & OFFSET_IN_SEGMENT).ok();
}

/// Read the plain deflate stream of the resource on a 512-byte `block` and inflate it. The
/// stream is read in growing pieces, because asking for eight megabytes of every resource
/// copies the rest of the archive to the module for nothing: most streams are a few thousand
/// bytes packed. A piece that ends in the middle of the stream is tried again with a larger one.
pub(super) fn inflate_resource(read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>, block: u64) -> Option<Vec<u8>>
{
    const STEPS: [usize; 4] = [32 * 1024, 256 * 1024, 2 * 1024 * 1024, 8 * 1024 * 1024];
    const MOST_INFLATED: usize = 8 * 1024 * 1024;
    let start = block.checked_add(RESOURCE_HEADER as u64)?;
    for step in STEPS
    {
        let Some(packed) = read(start, step) else
        {
            return None;
        };
        if let Ok(bytes) = decompress_to_vec_with_limit(&packed, MOST_INFLATED)
        {
            return Some(bytes);
        }
        if packed.len() < step
        {
            break;
        }
    }
    return None;
}

/// The first `limit` bytes of a stream, fewer when it ends or breaks earlier.
pub(super) fn inflate_prefix(packed: &[u8], limit: usize) -> Vec<u8>
{
    return match decompress_to_vec_with_limit(packed, limit)
    {
        Ok(bytes) => bytes,
        Err(stopped) => stopped.output,
    };
}
