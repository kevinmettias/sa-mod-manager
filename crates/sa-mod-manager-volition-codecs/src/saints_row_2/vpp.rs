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

/// File access needed to resolve effective files, implemented by the host
/// filesystem and by the sandboxed guest through host imports.
pub trait FileSource
{
    fn read_loose(&self, file_name: &str) -> Option<Result<Vec<u8>, String>>;

    fn list_root_archives(&self) -> Result<Vec<String>, String>;

    fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>;

    fn read_archive_range(
        &self,
        archive: &str,
        offset: u64,
        length: u64,
    ) -> Result<Vec<u8>, String>;

    /// What the LZ4 block in these bytes of an archive (from where on, and how many) holds
    /// from `skip` on, at most `unpacked` bytes. A source that can do it faster does it itself.
    fn read_lz4(&self, archive: &str, (offset, length): (u64, u64), skip: u64, unpacked: usize) -> Result<Vec<u8>, String>
    {
        let packed = self.read_archive_range(archive, offset, length)?;
        let mut out = vec![0; unpacked];
        let written = sa_mod_manager_lz4_block::unpack_part(&mut packed.as_slice(), skip, &mut out)?;
        out.truncate(written);
        return Ok(out);
    }

    /// The first `unpacked` bytes of the zlib stream that begins in these bytes of an archive.
    /// What follows them does no harm. A source that can do it faster does it itself.
    fn read_zlib(&self, archive: &str, (offset, length): (u64, u64), unpacked: usize) -> Result<Vec<u8>, String>
    {
        let packed = self.read_archive_range(archive, offset, length)?;
        return crate::saints_row_3::unpack_zlib(&packed, unpacked);
    }
}

/// Parse a VPP_PC v4 archive index into lowercase entry names mapped to
/// absolute archive range and length.
pub fn parse_vpp_index<R>(
    file_len: u64,
    read: R,
) -> Result<BTreeMap<String, (u64, u64)>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    let mut entries = BTreeMap::new();
    visit_vpp_index(file_len, read, |entry| {
        entries.insert(entry.full_name().to_ascii_lowercase(), entry.range);
    })?;
    return Ok(entries);
}

/// Absolute range and length of one entry, checked like a full index parse but
/// without building the index: the archives hold tens of thousands of entries.
fn find_vpp_entry<R>(
    file_len: u64,
    file_name: &str,
    read: R,
) -> Result<Option<(u64, u64)>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    let mut found = None;
    visit_vpp_index(file_len, read, |entry| {
        if entry.is_named(file_name.as_bytes())
        {
            found = Some(entry.range);
        }
    })?;
    return Ok(found);
}

/// One index row: its name parts and its absolute archive range.
struct IndexEntry<'a>
{
    name: &'a [u8],
    extension: &'a [u8],
    range: (u64, u64),
}

impl IndexEntry<'_>
{
    fn full_name(&self) -> String
    {
        let name = String::from_utf8_lossy(self.name);
        if self.extension.is_empty()
        {
            return name.into_owned();
        }
        return format!("{name}.{}", String::from_utf8_lossy(self.extension));
    }

    fn is_named(&self, file_name: &[u8]) -> bool
    {
        let Some((name, rest)) = file_name.split_at_checked(self.name.len()) else
        {
            return false;
        };
        let extension = match rest.split_first()
        {
            None => &[],
            Some((b'.', extension)) if !extension.is_empty() => extension,
            Some(_) => return false,
        };
        return extension.eq_ignore_ascii_case(self.extension)
            && name.eq_ignore_ascii_case(self.name);
    }
}

/// Read and check a VPP_PC v4 archive index, handing over every entry in order.
fn visit_vpp_index<R, V>(file_len: u64, read: R, visit: V) -> Result<(), String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
    V: FnMut(&IndexEntry<'_>),
{
    return visit_vpp_entries(file_len, read, |_| return true, visit);
}

/// Whether a name begins with one of these, whatever the case of its letters.
fn begins_with(name: &[u8], beginnings: &[&str]) -> bool
{
    let has = |beginning: &[u8]| return name.get(..beginning.len()).is_some_and(|own| return own.eq_ignore_ascii_case(beginning));
    return beginnings.iter().any(|beginning| return has(beginning.as_bytes()));
}

/// Visit the entries for which `is_looked_at` says so of the bytes from the start of their
/// name on. An archive has some ten thousand of them, and most calls want a few.
fn visit_vpp_entries<R, V>(file_len: u64, mut read: R, is_looked_at: impl Fn(&[u8]) -> bool, mut visit: V) -> Result<(), String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
    V: FnMut(&IndexEntry<'_>),
{
    let head = read(0, 8)?;
    let magic = read_u32(&head, 0).ok_or_else(|| "truncated header".to_string())?;
    if magic != REAL_MAGIC
    {
        return Err("not a VPP_PC archive".to_string());
    }
    let version = read_u32(&head, 4).ok_or_else(|| "truncated header".to_string())?;
    if version != 4
    {
        return Err(format!("unsupported VPP_PC version {version}"));
    }
    let header = read(REAL_HEADER_OFFSET, 28)?;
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
    let table = read(REAL_TABLE_OFFSET, offsets_len)?;
    let names_offset = align_up(
        REAL_TABLE_OFFSET
            .checked_add(offsets_len)
            .ok_or_else(|| "section offset overflows".to_string())?,
    )?;
    let names = read(names_offset, names_len)?;
    let extensions_offset = align_up(
        names_offset
            .checked_add(names_len)
            .ok_or_else(|| "section offset overflows".to_string())?,
    )?;
    let extensions = read(extensions_offset, extensions_len)?;
    let data_offset = align_up(
        extensions_offset
            .checked_add(extensions_len)
            .ok_or_else(|| "section offset overflows".to_string())?,
    )?;
    for row in table.as_chunks::<REAL_ENTRY_SIZE>().0
    {
        let parse = |offset: usize| {
            read_u32(row, offset).ok_or_else(|| "truncated entry".to_string())
        };
        let name_offset = usize::try_from(parse(0)?).map_err(|_| "name offset too large".to_string())?;
        if names.get(name_offset..).is_some_and(|name| return !is_looked_at(name))
        {
            continue;
        }
        let extension_offset = usize::try_from(parse(4)?).map_err(|_| "extension offset too large".to_string())?;
        let body_offset = u64::from(parse(12)?);
        let body_len = u64::from(parse(16)?);
        let compressed_len = parse(20)?;
        let mut entry = IndexEntry {
            name: c_string(&names, name_offset)?,
            extension: c_string(&extensions, extension_offset)?,
            range: (0, body_len),
        };
        if compressed_len != u32::MAX
        {
            return Err(format!("compressed entry `{}` is not supported", entry.full_name()));
        }
        let absolute = data_offset
            .checked_add(body_offset)
            .ok_or_else(|| "entry offset overflows".to_string())?;
        let end = absolute
            .checked_add(body_len)
            .ok_or_else(|| "entry range overflows".to_string())?;
        if end > file_len
        {
            return Err(format!(
                "entry `{}` lies past the end of the archive",
                entry.full_name()
            ));
        }
        entry.range = (absolute, body_len);
        visit(&entry);
    }
    return Ok(());
}

/// Read one effective file from any source: loose files override archives, and
/// a patch archive overrides base archives.
pub fn read_effective_file_from<S: FileSource>(
    source: &S,
    file_name: &str,
) -> Result<Option<Vec<u8>>, String>
{
    if let Some(bytes) = source.read_loose(file_name)
    {
        return bytes.map(Some);
    }
    for archive in archives_by_rank(source)?.into_iter().rev()
    {
        let Some(file_len) = source.archive_len(&archive)? else
        {
            continue;
        };
        let found = find_vpp_entry(file_len, file_name, |offset, length| {
            source.read_archive_range(&archive, offset, length)
        })
        .map_err(|reason| format!("parse packfile {archive}: {reason}"))?;
        let Some((offset, length)) = found else
        {
            continue;
        };
        let bytes = source.read_archive_range(&archive, offset, length)?;
        return Ok(Some(bytes));
    }
    return Ok(None);
}

/// Where a file is among the archives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePlace
{
    pub archive: String,
    pub offset: u64,
    pub length: u64,
}

/// Some files of the game, found in one go: going through all archives takes longer than
/// reading a small file out of one of them.
pub struct EffectiveFiles<'source, S>
{
    source: &'source S,
    places: BTreeMap<String, FilePlace>,
}

impl<'source, S: FileSource> EffectiveFiles<'source, S>
{
    /// Find the files whose names `is_wanted` accepts. The names are in lowercase.
    pub fn find(source: &'source S, is_wanted: impl Fn(&str) -> bool) -> Result<Self, String>
    {
        return Self::find_among(source, |_| return true, is_wanted);
    }

    /// The same for files whose names all begin with one of `beginnings`, which is found much
    /// sooner.
    pub fn find_beginning(source: &'source S, beginnings: &[&str], is_wanted: impl Fn(&str) -> bool) -> Result<Self, String>
    {
        return Self::find_among(source, |name| return begins_with(name, beginnings), is_wanted);
    }

    fn find_among(source: &'source S, is_looked_at: impl Fn(&[u8]) -> bool, is_wanted: impl Fn(&str) -> bool) -> Result<Self, String>
    {
        let mut places = BTreeMap::new();
        for archive in archives_by_rank(source)?
        {
            let Some(file_len) = source.archive_len(&archive)? else
            {
                continue;
            };
            let read = |offset, length| return source.read_archive_range(&archive, offset, length);
            visit_vpp_entries(file_len, read, &is_looked_at, |entry| {
                let name = entry.full_name().to_ascii_lowercase();
                if is_wanted(&name)
                {
                    let (offset, length) = entry.range;
                    places.insert(name, FilePlace { archive: archive.clone(), offset, length });
                }
            })
            .map_err(|reason| return format!("parse packfile {archive}: {reason}"))?;
        }
        return Ok(Self { source, places });
    }

    /// Where the files are among the archives, by their names.
    pub fn places(&self) -> &BTreeMap<String, FilePlace>
    {
        return &self.places;
    }

    /// The bytes of a file that was found, or of the loose one that lies over it.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String>
    {
        if let Some(bytes) = self.source.read_loose(name)
        {
            return bytes;
        }
        let Some(place) = self.places.get(name) else
        {
            return Err(format!("`{name}` is not in Mods or in a .vpp_pc archive of the game folder"));
        };
        return self.source.read_archive_range(&place.archive, place.offset, place.length);
    }
}

/// The archives, the one that counts most at the end: the patch comes after the others.
fn archives_by_rank<S: FileSource>(source: &S) -> Result<Vec<String>, String>
{
    let mut archives = source.list_root_archives()?;
    archives.sort_by_key(|name| {
        let lower = name.to_ascii_lowercase();
        return (lower.contains("patch"), lower);
    });
    return Ok(archives);
}

struct HostFileSource<'a>
{
    install_root: &'a Path,
}

impl FileSource for HostFileSource<'_>
{
    fn read_loose(&self, file_name: &str) -> Option<Result<Vec<u8>, String>>
    {
        for candidate in loose_candidates(self.install_root, file_name)
        {
            if candidate.is_file()
            {
                return Some(
                    fs::read(&candidate)
                        .map_err(|err| format!("read loose file {}: {err}", candidate.display())),
                );
            }
        }
        return None;
    }

    fn list_root_archives(&self) -> Result<Vec<String>, String>
    {
        let mut names = Vec::new();
        for directory in archive_directories(self.install_root)
        {
            if !directory.is_dir()
            {
                continue;
            }
            let entries = fs::read_dir(&directory)
                .map_err(|err| format!("read packfile directory {}: {err}", directory.display()))?;
            for entry in entries
            {
                let entry = entry.map_err(|err| format!("read packfile entry: {err}"))?;
                let path = entry.path();
                let is_vpp = path.is_file()
                    && path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("vpp_pc"));
                if is_vpp
                {
                    names.push(path.file_name().map_or_else(String::new, |name| {
                        name.to_string_lossy().into_owned()
                    }));
                }
            }
        }
        return Ok(names);
    }

    fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>
    {
        let path = self.install_root.join(archive);
        match fs::metadata(&path)
        {
            Ok(metadata) => return Ok(Some(metadata.len())),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("stat packfile {}: {err}", path.display())),
        }
    }

    fn read_archive_range(
        &self,
        archive: &str,
        offset: u64,
        length: u64,
    ) -> Result<Vec<u8>, String>
    {
        let path = self.install_root.join(archive);
        return read_range(&path, offset, length)
            .map_err(|err| match err
            {
                AppError::Usage(reason) | AppError::Tool(reason) => reason,
            });
    }
}

/// Read one effective file: loose files override archives, and a patch archive
/// overrides base archives.
pub(super) fn read_effective_file(
    install_root: &Path,
    file_name: &str,
) -> Result<Option<Vec<u8>>, AppError>
{
    let source = HostFileSource { install_root };
    return read_effective_file_from(&source, file_name)
        .map_err(AppError::Usage);
}

/// Describe where one effective file is read from, for diagnostics.
pub fn effective_file_source(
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
    let entries = parse_vpp_index(file_len, |offset, length| {
        read_range_from(&mut file, offset, length)
    })
    .map_err(|reason| {
        AppError::Usage(format!("parse packfile {}: {reason}", path.display()))
    })?;
    return Ok(Archive {
        path: path.to_path_buf(),
        entries,
    });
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

fn c_string(bytes: &[u8], offset: usize) -> Result<&[u8], String>
{
    let Some(rest) = bytes.get(offset..) else
    {
        return Err("string offset lies past the string table".to_string());
    };
    let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    return rest
        .get(..end)
        .ok_or_else(|| "string range invalid".to_string());
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

#[cfg(test)]
mod tests;
