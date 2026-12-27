//! Reading a packfile's header and tables, refusing any layout the rewriter
//! does not reproduce, and writing them again for new entry sizes.

use std::io::{Read, Seek};

use sa_mod_manager_archive_plan::{RangeReader, read_u32};

use super::format_version::{FormatVersion, MAGIC};

const BLOCK: u64 = 0x800;
const HEADER_BYTES: u64 = BLOCK;
const TABLE_AT: usize = 0x800;
const VERSION_AT: usize = 0x4;
const FLAGS_AT: usize = 0x14C;
const RESERVED_AT: usize = 0x150;
const COUNT_AT: usize = 0x154;
const FILE_SIZE_AT: usize = 0x158;
const TABLE_SIZE_AT: usize = 0x15C;
const NAMES_SIZE_AT: usize = 0x160;
const EXTENSIONS_SIZE_AT: usize = 0x164;
const FLAG_COMPRESSED: u32 = 0x1;
const FLAG_CONDENSED: u32 = 0x2;
/// A compressed size of "none".
const NOT_COMPRESSED: u32 = u32::MAX;

/// One entry, with its data's place counted from the start of the data section.
pub(super) struct PackedEntry
{
    pub(super) name: String,
    pub(super) offset: u64,
    pub(super) length: u64,
    /// Where the entry's table row starts in the prefix.
    row_at: usize,
}

/// A packfile laid out exactly as this crate writes one.
pub(super) struct PackfileLayout
{
    pub(super) version: &'static FormatVersion,
    /// Everything before the data section, as stored.
    prefix: Vec<u8>,
    pub(super) data_offset: u64,
    /// In table order, which is also the order of the data.
    pub(super) entries: Vec<PackedEntry>,
}

impl PackfileLayout
{
    pub(super) fn read<R: Read + Seek>(reader: &mut RangeReader<R>) -> Result<Self, String>
    {
        let header = reader.read(0, HEADER_BYTES)?;
        if read_u32(&header, 0)? != MAGIC
        {
            return Err("the file is not a VPP_PC packfile".to_string());
        }
        let version = FormatVersion::from_number(read_u32(&header, VERSION_AT)?)?;
        refuse_unwritable(version, &header)?;
        let file_size = u64::from(read_u32(&header, FILE_SIZE_AT)?);
        if file_size != reader.length()
        {
            return Err(format!(
                "the packfile records {file_size} bytes and has {}",
                reader.length()
            ));
        }
        let sections = Sections::read(version, &header)?;
        let prefix = reader.read(0, sections.data_offset)?;
        let entries = read_entries(version, &prefix, &sections)?;
        let layout = Self { version, prefix, data_offset: sections.data_offset, entries };
        layout.ensure_reproducible(file_size)?;
        return Ok(layout);
    }

    /// The header and tables for entries of these sizes, in table order, and
    /// where the last entry then ends in the data section.
    pub(super) fn prefix_for(&self, lengths: &[u64]) -> Result<(Vec<u8>, u64), String>
    {
        let mut prefix = self.prefix.clone();
        let mut data_end = 0u64;
        for (entry, &length) in self.entries.iter().zip(lengths)
        {
            let offset = align_up(data_end)?;
            data_end = offset.checked_add(length).ok_or_else(too_large)?;
            write_u32(&mut prefix, field_at(entry.row_at, self.version.offset_at)?, offset)?;
            write_u32(&mut prefix, field_at(entry.row_at, self.version.length_at)?, length)?;
        }
        let file_size = self
            .data_offset
            .checked_add(self.version.file_end(data_end)?)
            .ok_or_else(too_large)?;
        if file_size > self.version.largest_file
        {
            return Err(format!(
                "the packfile would grow to {file_size} bytes; version {} is not known to work past {}",
                self.version.number, self.version.largest_file
            ));
        }
        write_u32(&mut prefix, self.version.data_size_at, data_end)?;
        write_u32(&mut prefix, FILE_SIZE_AT, file_size)?;
        return Ok((prefix, data_end));
    }

    /// Writing the entries again at their present sizes must give the header
    /// and tables the archive has. That is the proof the layout is understood:
    /// an archive packed any other way fails here instead of after the write.
    fn ensure_reproducible(&self, file_size: u64) -> Result<(), String>
    {
        let lengths: Vec<u64> = self.entries.iter().map(|entry| return entry.length).collect();
        let (rewritten, data_end) = self.prefix_for(&lengths)?;
        let end = self.data_offset.saturating_add(self.version.file_end(data_end)?);
        if rewritten == self.prefix && end == file_size
        {
            return Ok(());
        }
        return Err(
            "the packfile's entries are not packed in table order on 2048-byte boundaries; rewriting this layout is not supported"
                .to_string(),
        );
    }
}

/// Refuse the variants whose data is not stored entry by entry, naming which.
fn refuse_unwritable(version: &FormatVersion, header: &[u8]) -> Result<(), String>
{
    let flags = read_u32(header, FLAGS_AT)?;
    let compressed_size = read_u32(header, version.compressed_size_at)?;
    if flags & FLAG_COMPRESSED != 0 || compressed_size != NOT_COMPRESSED
    {
        return Err("the packfile is compressed; rewriting a compressed packfile is not supported".to_string());
    }
    if flags & FLAG_CONDENSED != 0
    {
        return Err(
            "the packfile is condensed (its entries are packed without 2048-byte boundaries); a condensed packfile is neither listed nor rewritten"
                .to_string(),
        );
    }
    let reserved = read_u32(header, RESERVED_AT)?;
    if flags != 0 || reserved != 0
    {
        return Err(format!(
            "the packfile has unknown header flags ({flags:#x}, {reserved:#x}); it is not rewritten"
        ));
    }
    return Ok(());
}

/// Where a packfile's tables lie.
struct Sections
{
    count: usize,
    names_at: usize,
    names_bytes: usize,
    extensions_at: usize,
    extensions_bytes: usize,
    data_offset: u64,
}

impl Sections
{
    fn read(version: &FormatVersion, header: &[u8]) -> Result<Self, String>
    {
        let count = usize::try_from(read_u32(header, COUNT_AT)?).map_err(|_| return too_large())?;
        let table_bytes = u64::from(read_u32(header, TABLE_SIZE_AT)?);
        let expected = count
            .checked_mul(version.row_bytes)
            .and_then(|bytes| return u64::try_from(bytes).ok())
            .ok_or_else(too_large)?;
        if table_bytes != expected
        {
            return Err(format!(
                "the packfile's table is {table_bytes} bytes, not the {expected} that {count} entries take"
            ));
        }
        let names_bytes = u64::from(read_u32(header, NAMES_SIZE_AT)?);
        let extensions_bytes = match version.extension_at
        {
            Some(_) => u64::from(read_u32(header, EXTENSIONS_SIZE_AT)?),
            None => 0,
        };
        let names_at = section_after(HEADER_BYTES, table_bytes)?;
        let extensions_at = section_after(names_at, names_bytes)?;
        let data_offset = section_after(extensions_at, extensions_bytes)?;
        return Ok(Self {
            count,
            names_at: to_usize(names_at)?,
            names_bytes: to_usize(names_bytes)?,
            extensions_at: to_usize(extensions_at)?,
            extensions_bytes: to_usize(extensions_bytes)?,
            data_offset,
        });
    }
}

fn read_entries(
    version: &FormatVersion,
    prefix: &[u8],
    sections: &Sections,
) -> Result<Vec<PackedEntry>, String>
{
    let names = table_text(prefix, sections.names_at, sections.names_bytes)?;
    let extensions = table_text(prefix, sections.extensions_at, sections.extensions_bytes)?;
    let mut entries = Vec::with_capacity(sections.count);
    let mut row_at = TABLE_AT;
    for _ in 0..sections.count
    {
        let mut name = terminated_text(names, read_u32(prefix, row_at)?)?;
        if let Some(extension_at) = version.extension_at
        {
            let extension = terminated_text(extensions, read_u32(prefix, field_at(row_at, extension_at)?)?)?;
            if !extension.is_empty()
            {
                name = format!("{name}.{extension}");
            }
        }
        if read_u32(prefix, field_at(row_at, version.compressed_at)?)? != NOT_COMPRESSED
        {
            return Err(format!(
                "packfile entry `{name}` is compressed; rewriting a packfile with compressed entries is not supported"
            ));
        }
        for &zero_at in version.zero_at
        {
            if read_u32(prefix, field_at(row_at, zero_at)?)? != 0
            {
                return Err(format!(
                    "packfile entry `{name}` uses a field that is unused in the known layout; it is not rewritten"
                ));
            }
        }
        entries.push(PackedEntry {
            name,
            offset: u64::from(read_u32(prefix, field_at(row_at, version.offset_at)?)?),
            length: u64::from(read_u32(prefix, field_at(row_at, version.length_at)?)?),
            row_at,
        });
        row_at = field_at(row_at, version.row_bytes)?;
    }
    return Ok(entries);
}

pub(super) fn align_up(value: u64) -> Result<u64, String>
{
    return value.checked_next_multiple_of(BLOCK).ok_or_else(too_large);
}

fn section_after(start: u64, length: u64) -> Result<u64, String>
{
    return align_up(start.checked_add(length).ok_or_else(too_large)?);
}

fn field_at(row_at: usize, field: usize) -> Result<usize, String>
{
    return row_at.checked_add(field).ok_or_else(too_large);
}

fn to_usize(value: u64) -> Result<usize, String>
{
    return usize::try_from(value).map_err(|_| return too_large());
}

fn too_large() -> String
{
    return "the packfile's sizes are too large to address".to_string();
}

fn table_text(prefix: &[u8], start: usize, length: usize) -> Result<&[u8], String>
{
    return start
        .checked_add(length)
        .and_then(|end| return prefix.get(start..end))
        .ok_or_else(|| return "the packfile's name table is cut off".to_string());
}

fn terminated_text(table: &[u8], offset: u32) -> Result<String, String>
{
    let rest = usize::try_from(offset)
        .ok()
        .and_then(|offset| return table.get(offset..))
        .ok_or_else(|| return "a packfile name lies outside the name table".to_string())?;
    let text = rest
        .iter()
        .position(|byte| return *byte == 0)
        .and_then(|end| return rest.get(..end))
        .ok_or_else(|| return "a packfile name has no end".to_string())?;
    return std::str::from_utf8(text)
        .map(str::to_string)
        .map_err(|_| return "a packfile name is not plain text".to_string());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u64) -> Result<(), String>
{
    let value = u32::try_from(value).map_err(|_| return too_large())?;
    let field = offset
        .checked_add(4)
        .and_then(|end| return bytes.get_mut(offset..end))
        .ok_or_else(|| return "a packfile field lies outside its header".to_string())?;
    field.copy_from_slice(&value.to_le_bytes());
    return Ok(());
}
