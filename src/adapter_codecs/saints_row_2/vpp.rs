//! Reading the effective game file from loose files and `.vpp_pc` archives.

use crate::prelude::*;

const VPP_MAGIC: &[u8; 4] = b"VPPC";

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
    let entries = archive_entries(install_root)?;
    return Ok(entries.get(&file_name.to_ascii_lowercase()).cloned());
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
    for name in archive_entries(install_root)?.keys()
    {
        names.insert(name.clone());
    }
    return Ok(names.into_iter().collect());
}

fn loose_candidates(install_root: &Path, file_name: &str) -> Vec<PathBuf>
{
    let mut candidates = Vec::new();
    candidates.push(install_root.join(file_name));
    let packfiles = install_root.join("packfiles").join("pc");
    candidates.push(packfiles.join(file_name));
    candidates.push(install_root.join("mods").join(file_name));
    return candidates;
}

fn loose_directories(install_root: &Path) -> Vec<PathBuf>
{
    return vec![
        install_root.to_path_buf(),
        install_root.join("packfiles").join("pc"),
        install_root.join("mods"),
    ];
}

fn archive_entries(install_root: &Path) -> Result<BTreeMap<String, Vec<u8>>, AppError>
{
    let directory = install_root.join("packfiles").join("pc");
    if !directory.is_dir()
    {
        return Ok(BTreeMap::new());
    }
    let mut archives: Vec<PathBuf> = fs::read_dir(&directory)
        .with_context(|| format!("read packfile directory {}", directory.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("vpp_pc"))
        })
        .collect();
    archives.sort_by_key(|path| {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().to_ascii_lowercase());
        return (name.contains("patch"), name);
    });
    let mut entries = BTreeMap::new();
    for archive in archives
    {
        let bytes = fs::read(&archive)
            .with_context(|| format!("read packfile {}", archive.display()))?;
        let parsed = parse_archive(&bytes)
            .map_err(|err| AppError::Usage(format!("parse packfile {}: {err}", archive.display())))?;
        for (name, data) in parsed
        {
            entries.insert(name.to_ascii_lowercase(), data);
        }
    }
    return Ok(entries);
}

/// Parse the simple `VPPC` packfile: magic, entry count, then
/// `u32 name_len, name, u32 data_len, data` records.
fn parse_archive(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String>
{
    if bytes.get(..4) != Some(VPP_MAGIC.as_slice())
    {
        return Err("not a VPPC archive".to_string());
    }
    let count = read_u32(bytes, 4).ok_or_else(|| "truncated packfile count".to_string())?;
    let mut position = 8usize;
    let mut entries = Vec::new();
    for _ in 0..count
    {
        let name_len = read_u32(bytes, position).ok_or_else(|| "truncated entry name length".to_string())?;
        let name_len = usize::try_from(name_len).map_err(|_| "entry name too long".to_string())?;
        position = position
            .checked_add(4)
            .ok_or_else(|| "packfile offset overflow".to_string())?;
        let name_bytes = take_bytes(bytes, position, name_len)?;
        position = position
            .checked_add(name_len)
            .ok_or_else(|| "packfile offset overflow".to_string())?;
        let data_len = read_u32(bytes, position).ok_or_else(|| "truncated entry data length".to_string())?;
        let data_len = usize::try_from(data_len).map_err(|_| "entry data too long".to_string())?;
        position = position
            .checked_add(4)
            .ok_or_else(|| "packfile offset overflow".to_string())?;
        let data = take_bytes(bytes, position, data_len)?;
        position = position
            .checked_add(data_len)
            .ok_or_else(|| "packfile offset overflow".to_string())?;
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        entries.push((name, data.to_vec()));
    }
    return Ok(entries);
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

fn take_bytes(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String>
{
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "packfile entry range overflow".to_string())?;
    return bytes
        .get(offset..end)
        .ok_or_else(|| "truncated packfile entry".to_string());
}
