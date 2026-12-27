//! The table of contents of a version 7 package: reading it, and writing it
//! with one row changed.

use std::io::{Read, Seek};

use sa_mod_manager_archive_plan::{RangeReader, read_u32};

use super::{BLOCK, MAX_BLOCKS, OVERSIZED, RESOURCE_HEADER_BYTES, RowFields, too_large};

const HEADER_BYTES: usize = 16;
const ROW_BYTES: usize = 16;
/// The header field naming the table's encryption, and its values.
const ENCRYPTION_AT: usize = 12;
const NOT_ENCRYPTED: u32 = 0;
/// `OPEN`, which mod tools write for a package without encryption.
const MARKED_OPEN: u32 = 0x4E45_504F;
const ENCRYPTED_AES: u32 = 0x0FFF_FFF9;
const ENCRYPTED_NG: u32 = 0x0FEF_FFFF;
/// The second field of a folder's row.
const FOLDER_MARK: u32 = 0x7FFF_FF00;
const RESOURCE_BIT: u64 = 1 << 23;

/// How a file is stored: as a game resource with an RSC7 header, or plainly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StoredKind
{
    Plain,
    Resource,
}

pub(super) struct StoredFile
{
    /// The full path in the package, folders separated by `/`.
    pub(super) path: String,
    pub(super) kind: StoredKind,
    pub(super) offset: u64,
    /// The bytes stored, compressed or not.
    pub(super) length: u64,
    /// Whether those bytes are compressed or encrypted. A resource file is its
    /// own format, so its bytes are the file.
    pub(super) packed: bool,
    row: usize,
}

/// A package's table of contents and the files it names.
pub(super) struct Contents
{
    /// The header, rows and names as stored.
    table: Vec<u8>,
    pub(super) files: Vec<StoredFile>,
}

impl Contents
{
    pub(super) fn read<R: Read + Seek>(reader: &mut RangeReader<R>) -> Result<Self, String>
    {
        let header = reader.read(0, HEADER_BYTES as u64)?;
        refuse_encrypted(read_u32(&header, ENCRYPTION_AT)?)?;
        let rows = usize::try_from(read_u32(&header, 4)?).map_err(|_| return too_large())?;
        let names_bytes = read_u32(&header, 8)?;
        if names_bytes >> 28 != 0
        {
            return Err("the RPF package has unknown bits in its name table size; it is not read".to_string());
        }
        let names_at = rows
            .checked_mul(ROW_BYTES)
            .and_then(|bytes| return bytes.checked_add(HEADER_BYTES))
            .ok_or_else(too_large)?;
        let table_bytes = u64::try_from(names_at)
            .ok()
            .and_then(|start| return start.checked_add(u64::from(names_bytes)))
            .ok_or_else(too_large)?;
        let table = reader.read(0, table_bytes)?;
        let names = table.get(names_at..).unwrap_or_default();
        let mut walk = FolderWalk { table: &table, names, seen: vec![false; rows], files: Vec::new() };
        walk.root()?;
        let mut files = walk.files;
        for file in &mut files
        {
            measure(reader, file)?;
            let end = file.offset.saturating_add(file.length);
            if file.length > 0 && (file.offset < table_bytes || end > reader.length())
            {
                return Err(format!("the data of `{}` lies outside the RPF package", file.path));
            }
        }
        return Ok(Self { table, files });
    }

    pub(super) fn table_bytes(&self) -> u64
    {
        return self.table.len() as u64;
    }

    /// The header, rows and names as stored.
    pub(super) fn table(&self) -> &[u8]
    {
        return &self.table;
    }

    /// Describe one file's data anew, at `offset`, in a copy of the table.
    pub(super) fn write_row(
        &self,
        table: &mut [u8],
        file: &StoredFile,
        offset: u64,
        fields: &RowFields,
    ) -> Result<(), String>
    {
        let block = offset.checked_div(BLOCK).filter(|block| return *block < MAX_BLOCKS);
        let Some(block) = block.filter(|_| return offset.is_multiple_of(BLOCK)) else
        {
            return Err(format!(
                "the RPF package has no room left for `{}`: a package addresses at most 4 GiB",
                file.path
            ));
        };
        let row_at = row_start(file.row)?;
        let name = u64::from(read_u32(&self.table, row_at)? & 0xFFFF);
        let resource = if fields.kind == StoredKind::Resource { RESOURCE_BIT } else { 0 };
        let packed = name | (fields.stored_bytes << 16) | ((block | resource) << 40);
        let mut row = [0u8; ROW_BYTES];
        let [first, second] = fields.second_half;
        let parts = packed
            .to_le_bytes()
            .into_iter()
            .chain(first.to_le_bytes())
            .chain(second.to_le_bytes());
        for (byte, value) in row.iter_mut().zip(parts)
        {
            *byte = value;
        }
        row_at
            .checked_add(ROW_BYTES)
            .and_then(|end| return table.get_mut(row_at..end))
            .ok_or_else(|| return "a row lies outside the RPF package's table".to_string())?
            .copy_from_slice(&row);
        return Ok(());
    }
}

fn refuse_encrypted(encryption: u32) -> Result<(), String>
{
    return match encryption
    {
        NOT_ENCRYPTED | MARKED_OPEN => Ok(()),
        ENCRYPTED_AES | ENCRYPTED_NG => Err(
            "the RPF package's table of contents is encrypted, as in the game's own packages; an encrypted package is neither listed nor rewritten"
                .to_string(),
        ),
        other => Err(format!("the RPF package names an unknown encryption {other:#010x}; it is not read")),
    };
}

/// Visits every folder from the root, which names every file exactly once.
struct FolderWalk<'a>
{
    table: &'a [u8],
    names: &'a [u8],
    seen: Vec<bool>,
    files: Vec<StoredFile>,
}

impl FolderWalk<'_>
{
    fn root(&mut self) -> Result<(), String>
    {
        self.mark(0)?;
        let mut folders = vec![(self.folder(0)?, String::new())];
        while let Some((children, path)) = folders.pop()
        {
            for row in children
            {
                self.mark(row)?;
                let row_at = row_start(row)?;
                let is_folder = read_u32(self.table, row_at.saturating_add(4))? == FOLDER_MARK;
                let name_at = read_u32(self.table, row_at)?;
                let name = self.name(if is_folder { name_at } else { name_at & 0xFFFF })?;
                let full = if path.is_empty() { name } else { format!("{path}/{name}") };
                if is_folder
                {
                    folders.push((self.folder(row)?, full));
                }
                else
                {
                    let file = self.file(row, full)?;
                    self.files.push(file);
                }
            }
        }
        let unnamed = self.seen.iter().filter(|seen| return !**seen).count();
        if unnamed > 0
        {
            return Err(format!("{unnamed} rows of the RPF package's table belong to no folder"));
        }
        return Ok(());
    }

    /// Claim a row, so a folder cannot contain itself or share a file.
    fn mark(&mut self, row: usize) -> Result<(), String>
    {
        return match self.seen.get_mut(row)
        {
            Some(seen) if !*seen =>
            {
                *seen = true;
                Ok(())
            }
            Some(_) => Err("two folders of the RPF package claim one row".to_string()),
            None => Err("a folder of the RPF package names rows past its table".to_string()),
        };
    }

    fn folder(&self, row: usize) -> Result<std::ops::Range<usize>, String>
    {
        let row_at = row_start(row)?;
        if read_u32(self.table, row_at.saturating_add(4))? != FOLDER_MARK
        {
            return Err("the RPF package's table does not start with its root folder".to_string());
        }
        let first = usize::try_from(read_u32(self.table, row_at.saturating_add(8))?).map_err(|_| return too_large())?;
        let count = usize::try_from(read_u32(self.table, row_at.saturating_add(12))?).map_err(|_| return too_large())?;
        let end = first.checked_add(count).ok_or_else(too_large)?;
        if end > self.seen.len()
        {
            return Err("a folder of the RPF package names rows past its table".to_string());
        }
        return Ok(first..end);
    }

    fn file(&self, row: usize, path: String) -> Result<StoredFile, String>
    {
        let row_at = row_start(row)?;
        let low = u64::from(read_u32(self.table, row_at)?);
        let high = u64::from(read_u32(self.table, row_at.saturating_add(4))?);
        let packed = low | (high << 32);
        let stored = (packed >> 16) & OVERSIZED;
        let place = packed >> 40;
        let offset = (place & !RESOURCE_BIT).saturating_mul(BLOCK);
        if place & RESOURCE_BIT != 0
        {
            return Ok(StoredFile { path, kind: StoredKind::Resource, offset, length: stored, packed: false, row });
        }
        let encryption = read_u32(self.table, row_at.saturating_add(12))?;
        if encryption > 1
        {
            return Err(format!("`{path}` has an unknown encryption {encryption}; the RPF package is not read"));
        }
        let plain_bytes = u64::from(read_u32(self.table, row_at.saturating_add(8))?);
        let length = if stored == 0 { plain_bytes } else { stored };
        let packed = stored != 0 || encryption != 0;
        return Ok(StoredFile { path, kind: StoredKind::Plain, offset, length, packed, row });
    }

    fn name(&self, offset: u32) -> Result<String, String>
    {
        let rest = usize::try_from(offset)
            .ok()
            .and_then(|offset| return self.names.get(offset..))
            .ok_or_else(|| return "a name lies outside the RPF package's name table".to_string())?;
        let name = rest
            .iter()
            .position(|byte| return *byte == 0)
            .and_then(|end| return rest.get(..end))
            .and_then(|name| return std::str::from_utf8(name).ok())
            .ok_or_else(|| return "a name in the RPF package is damaged".to_string())?;
        if name.is_empty() || name.contains(['/', '\\'])
        {
            return Err(format!("the RPF package has a file named `{name}`, which is not a file name"));
        }
        return Ok(name.to_string());
    }
}

/// A resource too large for its row keeps its size in four bytes of its own
/// header. Checked against packages whose resources end exactly where the next
/// file's block starts.
fn measure<R: Read + Seek>(reader: &mut RangeReader<R>, file: &mut StoredFile) -> Result<(), String>
{
    if file.kind != StoredKind::Resource || file.length != OVERSIZED
    {
        return Ok(());
    }
    let header = reader.read(file.offset, RESOURCE_HEADER_BYTES)?;
    let byte = |index: usize| return header.get(index).copied().unwrap_or_default();
    file.length = u64::from(u32::from_le_bytes([byte(7), byte(14), byte(5), byte(2)]));
    if file.length < OVERSIZED
    {
        return Err(format!("the size of `{}` in the RPF package is damaged", file.path));
    }
    return Ok(());
}

fn row_start(row: usize) -> Result<usize, String>
{
    return row
        .checked_mul(ROW_BYTES)
        .and_then(|offset| return offset.checked_add(HEADER_BYTES))
        .ok_or_else(too_large);
}
