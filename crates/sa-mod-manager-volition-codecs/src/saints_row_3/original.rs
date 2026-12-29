//! The 32-bit VPP_PC version 6 layout of the original Saints Row: The Third, which packs
//! with zlib (`docs/formats/saints-row-3-packfiles.md`, "The original's 32-bit layout").

use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

use super::vpp::{Entry, Packing, c_string, read_u32};
use crate::prelude::*;

const MAGIC: u32 = 0x5189_0ace;
const VERSION: u32 = 6;
const HEADER_BYTES: u64 = 0x180;
const FLAGS_OFFSET: usize = 0x14c;
/// The files of a packed archive are one stream. Without this each is a stream of its own
/// and starts at a multiple of [`ALIGN`].
const FLAG_CONDENSED: u32 = 0x2;
const TABLE_OFFSET: u64 = 0x800;
const ENTRY_SIZE: usize = 24;
const ALIGN: u64 = 0x800;
/// Stored where a packed size would be when nothing is packed.
const NOT_PACKED: u32 = u32::MAX;

/// The entries of an archive, by their names in lower case.
pub(super) fn read_index<R>(file_len: u64, read: &mut R) -> Result<BTreeMap<String, Entry>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    let header = read(0, HEADER_BYTES)?;
    let magic = read_u32(&header, 0).unwrap_or(0);
    if magic != MAGIC
    {
        return Err("not a VPP_PC archive".to_string());
    }
    let version = read_u32(&header, 4).unwrap_or(0);
    if version != VERSION
    {
        return Err(format!("unsupported VPP_PC version {version}; expected 6"));
    }
    let count = read_u32(&header, 0x154).ok_or_else(|| return "truncated header".to_string())?;
    let index_size = u64::from(read_u32(&header, 0x15c).unwrap_or(0));
    let names_size = u64::from(read_u32(&header, 0x160).unwrap_or(0));
    let is_packed = read_u32(&header, 0x168).unwrap_or(0) != NOT_PACKED;
    let is_one_stream = read_u32(&header, FLAGS_OFFSET).unwrap_or(0) & FLAG_CONDENSED != 0;
    let row_bytes = u64::try_from(ENTRY_SIZE).unwrap_or(0);
    if u64::from(count).checked_mul(row_bytes) != Some(index_size)
    {
        return Err(format!("index size {index_size} does not match {count} entries"));
    }
    let table = read(TABLE_OFFSET, index_size)?;
    let names_offset = next_section(TABLE_OFFSET, index_size)?;
    let names = read(names_offset, names_size)?;
    let data_offset = next_section(names_offset, names_size)?;
    let mut stored_offset = data_offset;
    let mut entries = BTreeMap::new();
    for row in table.as_chunks::<ENTRY_SIZE>().0
    {
        let field = |offset| return read_u32(row, offset).unwrap_or(0);
        let name = c_string(&names, usize::try_from(field(0)).unwrap_or(0))?;
        let (offset, length) = (u64::from(field(8)), u64::from(field(12)));
        let packed_length = Some(field(16)).filter(|length| return *length != NOT_PACKED).map(u64::from);
        let entry = match (is_packed, packed_length)
        {
            (false, None) => Entry {
                offset: data_offset.checked_add(offset).ok_or_else(overflow)?,
                stored_length: length,
                packing: Packing::None,
            },
            (false, Some(_)) => return Err(format!("entry `{name}` is packed in an archive that is not")),
            // What packing would not make smaller, such as an empty file.
            (true, None) => Entry { offset: stored_offset, stored_length: length, packing: Packing::None },
            // Only the start of the stream tells what follows, so all of it up to here is needed.
            (true, Some(packed)) if is_one_stream => Entry {
                offset: data_offset,
                stored_length: stored_offset.saturating_sub(data_offset).checked_add(packed).ok_or_else(overflow)?,
                packing: Packing::Stream { before: offset, length },
            },
            (true, Some(packed)) => Entry {
                offset: stored_offset,
                stored_length: packed,
                packing: Packing::Stream { before: 0, length },
            },
        };
        let end = entry.offset.checked_add(entry.stored_length).ok_or_else(overflow)?;
        if end > file_len
        {
            return Err(format!("entry `{name}` lies past the end of the file"));
        }
        stored_offset = end;
        if is_packed && !is_one_stream
        {
            stored_offset = end.checked_next_multiple_of(ALIGN).ok_or_else(overflow)?;
        }
        entries.insert(name.to_ascii_lowercase(), entry);
    }
    return Ok(entries);
}

/// Unpack a zlib stream as far as a file in it goes, without what is before the file.
pub(super) fn unpack(stored: &[u8], before: u64, length: u64) -> Result<Vec<u8>, String>
{
    let too_large = || return "it is too large".to_string();
    let end = before.checked_add(length).and_then(|end| return usize::try_from(end).ok()).ok_or_else(too_large)?;
    let before = usize::try_from(before).map_err(|_| return too_large())?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(end).map_err(|_| return too_large())?;
    bytes.resize(end, 0);
    let mut state = InflateState::new_boxed(DataFormat::Zlib);
    let (mut used, mut filled) = (0_usize, 0_usize);
    while filled < end
    {
        let input = stored.get(used..).unwrap_or_default();
        let output = bytes.get_mut(filled..).unwrap_or_default();
        let result = inflate(&mut state, input, output, MZFlush::None);
        used = used.saturating_add(result.bytes_consumed);
        filled = filled.saturating_add(result.bytes_written);
        match result.status
        {
            Ok(MZStatus::Ok) if result.bytes_consumed > 0 || result.bytes_written > 0 => {}
            Ok(MZStatus::StreamEnd) if filled == end => {}
            Ok(_) | Err(MZError::Buf) => return Err("its packed bytes end too early".to_string()),
            Err(err) => return Err(format!("its packed bytes do not unpack: {err:?}")),
        }
    }
    bytes.drain(..before);
    return Ok(bytes);
}

/// Where the section after one of `size` bytes at `offset` starts.
fn next_section(offset: u64, size: u64) -> Result<u64, String>
{
    return offset.checked_add(size).and_then(|end| return end.checked_next_multiple_of(ALIGN)).ok_or_else(overflow);
}

fn overflow() -> String
{
    return "packfile offset overflow".to_string();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::vpp::read_nested_entry;
    use miniz_oxide::deflate::core::{CompressorOxide, TDEFLFlush, TDEFLStatus, compress};

    /// How an archive keeps its files.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Keeping
    {
        Plain,
        OneStream,
        Spaced,
    }

    const FILES: [(&str, &[u8]); 4] =
        [("First.czn_pc", b"the first file, the first file"), ("empty.xtbl", b""), ("second.xtbl", &[7; 3000]), ("third.xtbl", b"3")];
    const SECTION: usize = 0x800;

    fn word(number: usize) -> [u8; 4]
    {
        return u32::try_from(number).expect("a small archive").to_le_bytes();
    }

    /// Packs the next file of a stream up to a place where it can be cut.
    fn pack(stream: &mut CompressorOxide, bytes: &[u8]) -> Vec<u8>
    {
        let mut out = vec![0; bytes.len().saturating_add(200)];
        let (status, _, written) = compress(stream, bytes, &mut out, TDEFLFlush::Sync);
        assert_eq!(status, TDEFLStatus::Okay);
        out.truncate(written);
        return out;
    }

    fn archive_of(files: &[(&str, &[u8])], keeping: Keeping) -> Vec<u8>
    {
        let (mut index, mut names, mut data) = (Vec::new(), Vec::new(), Vec::new());
        let (mut stream, mut before) = (CompressorOxide::default(), 0_usize);
        for (name, bytes) in files
        {
            let is_packed = keeping != Keeping::Plain && !bytes.is_empty();
            if keeping == Keeping::Spaced
            {
                stream = CompressorOxide::default();
            }
            let stored = if is_packed { pack(&mut stream, bytes) } else { bytes.to_vec() };
            let packed_length = if is_packed { word(stored.len()) } else { NOT_PACKED.to_le_bytes() };
            index.extend([word(names.len()), word(0), word(before), word(bytes.len()), packed_length, word(0)].concat());
            names.extend(name.bytes().chain([0]));
            data.extend(stored);
            before = before.saturating_add(bytes.len());
            if keeping == Keeping::Spaced
            {
                data.resize(data.len().next_multiple_of(SECTION), 0);
            }
        }
        let names_at = SECTION.saturating_add(index.len()).next_multiple_of(SECTION);
        let data_at = names_at.saturating_add(names.len()).next_multiple_of(SECTION);
        let (flags, packed_size) = match keeping
        {
            Keeping::Plain => (0, NOT_PACKED.to_le_bytes()),
            Keeping::OneStream => (0x4803, word(data.len())),
            Keeping::Spaced => (0x4801, word(data.len())),
        };
        let mut archive = [MAGIC.to_le_bytes(), VERSION.to_le_bytes()].concat();
        archive.resize(FLAGS_OFFSET, 0);
        archive.extend(word(flags));
        archive.resize(0x154, 0);
        let size = data_at.saturating_add(data.len());
        archive.extend([word(files.len()), word(size), word(index.len()), word(names.len()), word(before), packed_size].concat());
        for (start, section) in [(SECTION, index), (names_at, names), (data_at, data)]
        {
            archive.resize(start, 0);
            archive.extend(section);
        }
        return archive;
    }

    #[test]
    fn every_file_is_found_however_the_archive_keeps_them()
    {
        for keeping in [Keeping::Plain, Keeping::OneStream, Keeping::Spaced]
        {
            let archive = archive_of(&FILES, keeping);
            for (name, bytes) in FILES
            {
                assert_eq!(read_nested_entry(&archive, name).expect("the archive reads").as_deref(), Some(bytes), "{name}");
            }
        }
    }

    #[test]
    fn a_stream_that_is_cut_off_or_spoiled_is_an_error()
    {
        let packed = pack(&mut CompressorOxide::default(), &[5; 400]);
        assert_eq!(unpack(&packed, 100, 300).expect("the whole stream"), vec![5; 300]);
        assert!(unpack(packed.get(..5).expect("its start"), 0, 400).expect_err("only its start").contains("too early"));
        assert!(unpack(&[0xFF; 40], 0, 400).expect_err("no stream").contains("do not unpack"));
    }

    #[test]
    fn a_packed_file_in_an_archive_that_packs_none_is_refused()
    {
        let mut archive = archive_of(&FILES, Keeping::Plain);
        archive.splice(SECTION.saturating_add(16)..SECTION.saturating_add(20), word(9));
        assert!(read_nested_entry(&archive, "third.xtbl").expect_err("it cannot be right").contains("packed in an archive that is not"));
    }
}
