//! Reading the effective game file from loose files and `.vpp_pc` archives.
//!
//! Real Saints Row 2 archives use the Volition `VPP_PC` v4 format (magic
//! `0x51890ACE`, entry table at `0x800`, 0x800-aligned sections).

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

const REAL_MAGIC: u32 = 0x5189_0ACE;
const REAL_HEADER_OFFSET: u64 = 0x154;
const REAL_TABLE_OFFSET: u64 = 0x800;
const REAL_ENTRY_SIZE: usize = 28;
const REAL_ALIGN: u64 = 0x800;

struct Archive
{
    path: PathBuf,
    entries: BTreeMap<String, (u64, u64)>,
}

/// Read one effective file: loose files override archives, and a patch archive
/// overrides base archives.
pub(super) fn read_effective_file(
    install_root: &Path,
    file_name: &str,
) -> Result<Option<Vec<u8>>, AppError>
{
    for candidate in loose_candidates(install_root, file_name)
    {
        if candidate.is_file()
        {
            return fs::read(&candidate)
                .map(Some)
                .with_context(|| format!("read loose file {}", candidate.display()));
        }
    }
    let key = file_name.to_ascii_lowercase();
    let mut archives = discover_archives(install_root)?;
    archives.reverse();
    for archive in archives
    {
        let Some(&(offset, length)) = archive.entries.get(&key) else
        {
            continue;
        };
        let bytes = read_range(&archive.path, offset, length)?;
        return Ok(Some(bytes));
    }
    return Ok(None);
}

/// Describe where one effective file is read from, for diagnostics.
pub(super) fn effective_file_source(
    install_root: &Path,
    file_name: &str,
) -> Result<Option<String>, AppError>
{
    for candidate in loose_candidates(install_root, file_name)
    {
        if candidate.is_file()
        {
            let bytes = fs::read(&candidate)
                .with_context(|| format!("read loose file {}", candidate.display()))?;
            let sha = sa_mod_manager_content_identity::sha256_bytes(&bytes);
            return Ok(Some(format!("Mods\\{file_name} ({sha})")));
        }
    }
    let key = file_name.to_ascii_lowercase();
    let mut archives = discover_archives(install_root)?;
    archives.reverse();
    for archive in archives
    {
        if archive.entries.contains_key(&key)
        {
            let name = archive
                .path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            return Ok(Some(name));
        }
    }
    return Ok(None);
}

/// Every effective file name visible to the codecs.
pub(super) fn effective_file_names(install_root: &Path) -> Result<Vec<String>, AppError>
{
    let mut names = BTreeSet::new();
    for directory in loose_directories(install_root)
    {
        if !directory.is_dir()
        {
            continue;
        }
        let entries = fs::read_dir(&directory)
            .with_context(|| format!("read directory {}", directory.display()))?;
        for entry in entries
        {
            let entry = entry?;
            if entry.metadata()?.is_file()
            {
                names.insert(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    for archive in discover_archives(install_root)?
    {
        for name in archive.entries.keys()
        {
            names.insert(name.clone());
        }
    }
    return Ok(names.into_iter().collect());
}

fn loose_candidates(install_root: &Path, file_name: &str) -> Vec<PathBuf>
{
    return vec![install_root.join("Mods").join(file_name)];
}

fn loose_directories(install_root: &Path) -> Vec<PathBuf>
{
    return vec![install_root.join("Mods")];
}

fn archive_directories(install_root: &Path) -> Vec<PathBuf>
{
    return vec![install_root.to_path_buf()];
}

fn discover_archives(install_root: &Path) -> Result<Vec<Archive>, AppError>
{
    let mut paths = Vec::new();
    for directory in archive_directories(install_root)
    {
        if !directory.is_dir()
        {
            continue;
        }
        let entries = fs::read_dir(&directory)
            .with_context(|| format!("read packfile directory {}", directory.display()))?;
        for entry in entries
        {
            let entry = entry?;
            let path = entry.path();
            let is_vpp = path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("vpp_pc"));
            if is_vpp
            {
                paths.push(path);
            }
        }
    }
    paths.sort_by_key(|path| {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().to_ascii_lowercase());
        return (name.contains("patch"), name);
    });
    let mut archives = Vec::with_capacity(paths.len());
    for path in paths
    {
        archives.push(open_archive(&path)?);
    }
    return Ok(archives);
}

fn open_archive(path: &Path) -> Result<Archive, AppError>
{
    let context = || format!("parse packfile {}", path.display());
    let mut file = fs::File::open(path).with_context(context)?;
    let file_len = file.metadata().with_context(context)?.len();
    let mut head = [0u8; 8];
    file.read_exact(&mut head).with_context(context)?;
    let magic = u32::from_le_bytes(
        head.get(..4)
            .and_then(|slice| slice.try_into().ok())
            .unwrap_or([0; 4]),
    );
    if magic != REAL_MAGIC
    {
        return Err(AppError::Usage(format!(
            "parse packfile {}: not a VPP_PC archive",
            path.display()
        )));
    }
    let version = u32::from_le_bytes(
        head.get(4..8)
            .and_then(|slice| slice.try_into().ok())
            .unwrap_or([0; 4]),
    );
    if version != 4
    {
        return Err(AppError::Usage(format!(
            "parse packfile {}: unsupported VPP_PC version {version}",
            path.display()
        )));
    }
    let entries = parse_real(&mut file, file_len).map_err(|reason| {
        AppError::Usage(format!("parse packfile {}: {reason}", path.display()))
    })?;
    return Ok(Archive {
        path: path.to_path_buf(),
        entries,
    });
}

fn parse_real(file: &mut fs::File, file_len: u64) -> Result<BTreeMap<String, (u64, u64)>, String>
{
    let header = read_range_from(file, REAL_HEADER_OFFSET, 28)?;
    let count = read_u32(&header, 0).ok_or_else(|| "truncated header".to_string())?;
    let count = usize::try_from(count).map_err(|_| "entry count too large".to_string())?;
    let table_len = count
        .checked_mul(REAL_ENTRY_SIZE)
        .ok_or_else(|| "entry table size overflows".to_string())?;
    let offsets_len = u64::from(read_u32(&header, 8).ok_or_else(|| "truncated header".to_string())?);
    let names_len = u64::from(read_u32(&header, 12).ok_or_else(|| "truncated header".to_string())?);
    let extensions_len = u64::from(read_u32(&header, 16).ok_or_else(|| "truncated header".to_string())?);
    let compressed_size = read_u32(&header, 24).ok_or_else(|| "truncated header".to_string())?;
    if compressed_size != u32::MAX
    {
        return Err("compressed archives are not supported".to_string());
    }
    let table_bytes = u64::try_from(table_len).map_err(|_| "entry table too large".to_string())?;
    if offsets_len != table_bytes
    {
        return Err(format!(
            "entry table length {offsets_len} does not match {count} entries"
        ));
    }
    let table = read_range_from(file, REAL_TABLE_OFFSET, offsets_len)?;
    let names_offset = align_up(
        REAL_TABLE_OFFSET
            .checked_add(offsets_len)
            .ok_or_else(|| "section offset overflows".to_string())?,
    )?;
    let names = read_range_from(file, names_offset, names_len)?;
    let extensions_offset = align_up(
        names_offset
            .checked_add(names_len)
            .ok_or_else(|| "section offset overflows".to_string())?,
    )?;
    let extensions = read_range_from(file, extensions_offset, extensions_len)?;
    let data_offset = align_up(
        extensions_offset
            .checked_add(extensions_len)
            .ok_or_else(|| "section offset overflows".to_string())?,
    )?;
    let mut entries = BTreeMap::new();
    for row in table.as_chunks::<REAL_ENTRY_SIZE>().0
    {
        let parse = |offset: usize| {
            read_u32(row, offset).ok_or_else(|| "truncated entry".to_string())
        };
        let name_offset = usize::try_from(parse(0)?).map_err(|_| "name offset too large".to_string())?;
        let extension_offset = usize::try_from(parse(4)?).map_err(|_| "extension offset too large".to_string())?;
        let body_offset = u64::from(parse(12)?);
        let body_len = u64::from(parse(16)?);
        let compressed_len = parse(20)?;
        let name = c_string(&names, name_offset)?;
        let extension = c_string(&extensions, extension_offset)?;
        let full_name = if extension.is_empty()
        {
            name
        }
        else
        {
            format!("{name}.{extension}")
        };
        if compressed_len != u32::MAX
        {
            return Err(format!("compressed entry `{full_name}` is not supported"));
        }
        let absolute = data_offset
            .checked_add(body_offset)
            .ok_or_else(|| "entry offset overflows".to_string())?;
        let end = absolute
            .checked_add(body_len)
            .ok_or_else(|| "entry range overflows".to_string())?;
        if end > file_len
        {
            return Err(format!("entry `{full_name}` lies past the end of the archive"));
        }
        entries.insert(full_name.to_ascii_lowercase(), (absolute, body_len));
    }
    return Ok(entries);
}

fn align_up(value: u64) -> Result<u64, String>
{
    let mask = REAL_ALIGN.checked_sub(1).ok_or_else(|| "alignment underflow".to_string())?;
    let rounded = value
        .checked_add(mask)
        .ok_or_else(|| "alignment overflows".to_string())?;
    return rounded
        .checked_div(REAL_ALIGN)
        .and_then(|blocks| blocks.checked_mul(REAL_ALIGN))
        .ok_or_else(|| "alignment overflows".to_string());
}

fn read_range(path: &Path, offset: u64, length: u64) -> Result<Vec<u8>, AppError>
{
    let mut file = fs::File::open(path)
        .with_context(|| format!("open packfile {}", path.display()))?;
    return read_range_from(&mut file, offset, length)
        .map_err(|reason| AppError::Usage(format!("read packfile {}: {reason}", path.display())));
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

fn c_string(bytes: &[u8], offset: usize) -> Result<String, String>
{
    let Some(rest) = bytes.get(offset..) else
    {
        return Err("string offset lies past the string table".to_string());
    };
    let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    let value = rest
        .get(..end)
        .ok_or_else(|| "string range invalid".to_string())?;
    return Ok(String::from_utf8_lossy(value).into_owned());
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

