//! Reading uncompressed VPP_PC version 6 packfiles used by Saints Row: The Third.

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

const MAGIC: u32 = 0x5189_0ace;
const VERSION: u32 = 6;
const HEADER_OFFSET: u64 = 0x154;
const TABLE_OFFSET: u64 = 0x800;
const ENTRY_SIZE: usize = 24;
const ALIGN: u64 = 0x800;

pub(super) struct Archive
{
    path: PathBuf,
    entries: BTreeMap<String, (u64, u64)>,
}

pub(super) fn open_archive(path: &Path) -> Result<Archive, AppError>
{
    let context = || format!("parse packfile {}", path.display());
    let mut file = fs::File::open(path).with_context(context)?;
    let file_len = file.metadata().with_context(context)?.len();
    let mut header = vec![0u8; 0x180];
    file.read_exact(&mut header).with_context(context)?;
    let magic = read_u32(&header, 0).unwrap_or(0);
    if magic != MAGIC
    {
        return Err(AppError::Usage(format!(
            "parse packfile {}: not a VPP_PC archive",
            path.display()
        )));
    }
    let version = read_u32(&header, 4).unwrap_or(0);
    if version != VERSION
    {
        return Err(AppError::Usage(format!(
            "parse packfile {}: unsupported VPP_PC version {version}; expected 6",
            path.display()
        )));
    }
    let count = read_u32(&header, 0x154).ok_or_else(|| {
        AppError::Usage(format!("parse packfile {}: truncated header", path.display()))
    })?;
    let count = usize::try_from(count).map_err(|_| {
        AppError::Usage(format!("parse packfile {}: entry count too large", path.display()))
    })?;
    let index_size = u64::from(read_u32(&header, 0x15c).unwrap_or(0));
    let names_size = u64::from(read_u32(&header, 0x160).unwrap_or(0));
    let compressed_size = read_u32(&header, 0x168).unwrap_or(0);
    if compressed_size != u32::MAX
    {
        return Err(AppError::Usage(format!(
            "parse packfile {}: compressed archives are not supported",
            path.display()
        )));
    }
    let expected_index = u64::try_from(count)
        .ok()
        .and_then(|value| value.checked_mul(u64::try_from(ENTRY_SIZE).ok()?))
        .ok_or_else(|| {
            AppError::Usage(format!("parse packfile {}: index size overflows", path.display()))
        })?;
    if index_size != expected_index
    {
        return Err(AppError::Usage(format!(
            "parse packfile {}: index size {index_size} does not match {count} entries",
            path.display()
        )));
    }
    let table = read_range_from(&mut file, TABLE_OFFSET, index_size)
        .map_err(|reason| AppError::Usage(format!("parse packfile {}: {reason}", path.display())))?;
    let names_offset = align_up(
        TABLE_OFFSET
            .checked_add(index_size)
            .ok_or_else(|| AppError::Usage("packfile offset overflow".to_string()))?,
    )?;
    let names = read_range_from(&mut file, names_offset, names_size)
        .map_err(|reason| AppError::Usage(format!("parse packfile {}: {reason}", path.display())))?;
    let data_offset = align_up(
        names_offset
            .checked_add(names_size)
            .ok_or_else(|| AppError::Usage("packfile offset overflow".to_string()))?,
    )?;
    let mut entries = BTreeMap::new();
    for row in table.as_chunks::<ENTRY_SIZE>().0
    {
        let name_offset = usize::try_from(read_u32(row, 0).unwrap_or(0)).unwrap_or(0);
        let body_offset = u64::from(read_u32(row, 8).unwrap_or(0));
        let body_len = u64::from(read_u32(row, 12).unwrap_or(0));
        let compressed_len = read_u32(row, 16).unwrap_or(0);
        let name = c_string(&names, name_offset)?;
        if compressed_len != u32::MAX
        {
            return Err(AppError::Usage(format!(
                "parse packfile {}: compressed entry `{name}` is not supported",
                path.display()
            )));
        }
        let absolute = data_offset
            .checked_add(body_offset)
            .ok_or_else(|| AppError::Usage("packfile entry offset overflow".to_string()))?;
        let end = absolute
            .checked_add(body_len)
            .ok_or_else(|| AppError::Usage("packfile entry range overflow".to_string()))?;
        if end > file_len
        {
            return Err(AppError::Usage(format!(
                "parse packfile {}: entry `{name}` lies past the end of the file",
                path.display()
            )));
        }
        entries.insert(name.to_ascii_lowercase(), (absolute, body_len));
    }
    return Ok(Archive {
        path: path.to_path_buf(),
        entries,
    });
}

impl Archive
{
    pub(super) fn read_entry(&self, name: &str) -> Result<Option<Vec<u8>>, AppError>
    {
        let key = name.to_ascii_lowercase();
        let Some(&(offset, length)) = self.entries.get(&key) else
        {
            return Ok(None);
        };
        let mut file = fs::File::open(&self.path)
            .with_context(|| format!("open packfile {}", self.path.display()))?;
        let bytes = read_range_from(&mut file, offset, length).map_err(|reason| {
            AppError::Usage(format!("read packfile {}: {reason}", self.path.display()))
        })?;
        return Ok(Some(bytes));
    }

}

fn align_up(value: u64) -> Result<u64, AppError>
{
    let mask = ALIGN.checked_sub(1).ok_or_else(|| AppError::Tool("alignment underflow".to_string()))?;
    let rounded = value
        .checked_add(mask)
        .ok_or_else(|| AppError::Usage("packfile alignment overflows".to_string()))?;
    return rounded
        .checked_div(ALIGN)
        .and_then(|blocks| blocks.checked_mul(ALIGN))
        .ok_or_else(|| AppError::Usage("packfile alignment overflows".to_string()));
}

fn read_range_from(file: &mut fs::File, offset: u64, length: u64) -> Result<Vec<u8>, String>
{
    let length = usize::try_from(length).map_err(|_| "range length too large".to_string())?;
    let mut out = vec![0u8; length];
    file.seek(SeekFrom::Start(offset))
        .map_err(|err| format!("seek failed: {err}"))?;
    file.read_exact(&mut out)
        .map_err(|err| format!("truncated range: {err}"))?;
    return Ok(out);
}

fn c_string(bytes: &[u8], offset: usize) -> Result<String, AppError>
{
    let Some(rest) = bytes.get(offset..) else
    {
        return Err(AppError::Usage("packfile name offset lies past the names table".to_string()));
    };
    let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    let value = rest
        .get(..end)
        .ok_or_else(|| AppError::Usage("packfile name range invalid".to_string()))?;
    return Ok(String::from_utf8_lossy(value).into_owned());
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}
