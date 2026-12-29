//! The 64-bit VPP_PC version 6 layout of Saints Row: The Third Remastered.
//!
//! It carries the same version number as the original game's archives, with
//! wider fields in other places. `docs/formats/saints-row-3-packfiles.md` holds
//! the facts and their evidence.

use super::vpp::{Entry, Packing, c_string};
use crate::prelude::*;

/// Bytes of the header that hold fields.
const HEADER_BYTES: u64 = 0x188;
const FLAGS_OFFSET: usize = 0x14C;
/// The files of a packed archive follow each other without a gap. Without this
/// each starts at a multiple of [`ALIGN`].
const FLAG_CONDENSED: u32 = 0x2;
const COUNT_OFFSET: usize = 0x158;
const ARCHIVE_SIZE_OFFSET: usize = 0x160;
const INDEX_SIZE_OFFSET: usize = 0x168;
const NAMES_SIZE_OFFSET: usize = 0x170;
const COMPRESSED_SIZE_OFFSET: usize = 0x180;
/// Sections start at multiples of this; the index is the first.
const ALIGN: u64 = 0x1000;
const ROW_BYTES: usize = 48;
/// Fields of an index row.
const ROW_NAME: usize = 0;
const ROW_DATA_OFFSET: usize = 16;
const ROW_LENGTH: usize = 24;
const ROW_COMPRESSED_LENGTH: usize = 32;
/// Stored where a compressed size would be when nothing is compressed.
const NOT_COMPRESSED: u64 = u64::MAX;

const BLOCK_MAGIC: [u32; 2] = [0x0FEE_DBEE, 0x00BA_DBEE];
const BLOCK_HEADER_BYTES: usize = 16;

/// Read the index when the archive has this layout; `None` when it does not.
pub(super) fn read_index<R>(
    file_len: u64,
    read: &mut R,
) -> Result<Option<BTreeMap<String, Entry>>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    if file_len < HEADER_BYTES
    {
        return Ok(None);
    }
    let header = read(0, HEADER_BYTES)?;
    let field = |offset| read_u64(&header, offset).unwrap_or(0);
    let index_size = field(INDEX_SIZE_OFFSET);
    let expected = field(COUNT_OFFSET).checked_mul(u64::try_from(ROW_BYTES).unwrap_or(0));
    // An archive without files has no index that tells the layout, but this one
    // says how large it is.
    if index_size == 0 && field(COUNT_OFFSET) == 0 && field(ARCHIVE_SIZE_OFFSET) == file_len
    {
        return Ok(Some(BTreeMap::new()));
    }
    if index_size == 0 || Some(index_size) != expected
    {
        return Ok(None);
    }
    let table = read_section(file_len, ALIGN, index_size, read)?;
    let names_offset = next_section(ALIGN, index_size)?;
    let names_size = field(NAMES_SIZE_OFFSET);
    let names = read_section(file_len, names_offset, names_size, read)?;
    let mut stored_offset = next_section(names_offset, names_size)?;
    let data_offset = stored_offset;
    let is_compressed = field(COMPRESSED_SIZE_OFFSET) != NOT_COMPRESSED;
    let has_gaps = is_compressed && read_u32(&header, FLAGS_OFFSET).unwrap_or(0) & FLAG_CONDENSED == 0;
    let mut entries = BTreeMap::new();
    for row in table.as_chunks::<ROW_BYTES>().0
    {
        let field = |offset| read_u64(row, offset).unwrap_or(0);
        let name = c_string(&names, usize::try_from(field(ROW_NAME)).unwrap_or(usize::MAX))?;
        let length = field(ROW_LENGTH);
        let compressed_length = field(ROW_COMPRESSED_LENGTH);
        let is_packed = compressed_length != NOT_COMPRESSED;
        if is_packed && !is_compressed
        {
            return Err(format!("entry `{name}` is packed in an archive that is not"));
        }
        // A compressed archive stores its entries one after another. The offset
        // in the row counts unpacked bytes there. One that packing would not make
        // smaller, such as an empty file, stands between the others as it is.
        let entry = if is_compressed
        {
            Entry {
                offset: stored_offset,
                stored_length: if is_packed { compressed_length } else { length },
                packing: if is_packed { Packing::Blocks(length) } else { Packing::None },
            }
        }
        else
        {
            Entry {
                offset: data_offset
                    .checked_add(field(ROW_DATA_OFFSET))
                    .ok_or_else(overflow)?,
                stored_length: length,
                packing: Packing::None,
            }
        };
        stored_offset = entry
            .offset
            .checked_add(entry.stored_length)
            .ok_or_else(overflow)?;
        if stored_offset > file_len
        {
            return Err(format!("entry `{name}` lies past the end of the file"));
        }
        if has_gaps
        {
            stored_offset = stored_offset.checked_next_multiple_of(ALIGN).ok_or_else(overflow)?;
        }
        entries.insert(name.to_ascii_lowercase(), entry);
    }
    return Ok(Some(entries));
}

/// Unpack a compressed entry: one LZ4 block behind a header that repeats its
/// packed and unpacked sizes.
pub(super) fn unpack(stored: &[u8], length: u64) -> Result<Vec<u8>, String>
{
    let magic = [read_u32(stored, 0), read_u32(stored, 4)];
    let packed_size = read_u32(stored, 8).and_then(|size| usize::try_from(size).ok());
    let unpacked_size = read_u32(stored, 12);
    let block = stored.get(BLOCK_HEADER_BYTES..).unwrap_or(&[]);
    if magic != BLOCK_MAGIC.map(Some)
        || packed_size != Some(block.len())
        || unpacked_size.map(u64::from) != Some(length)
    {
        return Err("the compressed data is not one LZ4 block of the expected size".to_string());
    }
    let length = usize::try_from(length).map_err(|_| "entry too large".to_string())?;
    return sa_mod_manager_lz4_block::decode(block, length);
}

fn read_section<R>(file_len: u64, offset: u64, size: u64, read: &mut R) -> Result<Vec<u8>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    if offset.checked_add(size).is_none_or(|end| end > file_len)
    {
        return Err("the archive index lies past the end of the file".to_string());
    }
    return read(offset, size);
}

/// Where the section after one of `size` bytes at `offset` starts.
fn next_section(offset: u64, size: u64) -> Result<u64, String>
{
    return offset
        .checked_add(size)
        .and_then(|end| end.checked_next_multiple_of(ALIGN))
        .ok_or_else(overflow);
}

fn overflow() -> String
{
    return "packfile offset overflow".to_string();
}

fn read_u64(bytes: &[u8], offset: usize) -> Option<u64>
{
    let slice = bytes.get(offset..offset.checked_add(8)?)?;
    return Some(u64::from_le_bytes(slice.try_into().ok()?));
}
