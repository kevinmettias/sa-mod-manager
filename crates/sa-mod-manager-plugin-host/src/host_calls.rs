//! The file calls a module may import, each kept inside the folder opened for it.

mod recent_streams;
mod surveys;
mod unpacked_range;

use crate::SandboxHost;
use crate::limits::MAX_MEMORY_BYTES;
use crate::open_folder::{LaidEntry, OpenFolder, OpenedFile};
use sa_mod_manager_plugin_contract::host_files;
use sha2::Digest as _;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use wasmtime::{Caller, Engine, Extern, FuncType, Linker, ValType};

/// Give back the memory of what was unpacked lately. Whoever reads a lot with many calls says
/// so when that is over.
pub fn forget_unpacked()
{
    unpacked_range::RECENT.forget();
}

/// Offer every file call to a module.
pub(crate) fn define(linker: &mut Linker<SandboxHost>) -> Result<(), String>
{
    let module = host_files::MODULE;
    let defined = linker
        .func_wrap(module, host_files::READ_FILE, host_read_file)
        .and_then(|linker| return linker.func_wrap(module, host_files::FILE_SIZE, host_file_size))
        .and_then(|linker| return linker.func_wrap(module, host_files::READ_FILE_RANGE, host_read_file_range))
        .and_then(|linker| return linker.func_wrap(module, host_files::READ_UNPACKED_RANGE, unpacked_range::host_read_unpacked_range))
        .and_then(|linker| return linker.func_wrap(module, host_files::READ_DEFLATE_RANGE, unpacked_range::host_read_deflate_range))
        .and_then(|linker| return linker.func_wrap(module, host_files::READ_LZ4_RANGE, unpacked_range::host_read_lz4_range))
        .and_then(|linker| return linker.func_wrap(module, host_files::LIST_DIRECTORY, host_list_directory))
        .and_then(|linker| return linker.func_wrap(module, host_files::SHA256_FILE, host_sha256_file))
        .and_then(|linker| return linker.func_wrap(module, host_files::FIND_SHA256_WINDOW, host_find_sha256_window))
        .and_then(|linker| return linker.func_wrap(module, host_files::READ_SURVEY, surveys::host_read_survey));
    // What is offered here is listed in `offered` as well.
    return defined
        .map(|_| return ())
        .map_err(|reason| return format!("cannot offer the file calls: {reason}"));
}

/// What [`define`] offers: each call with its parameters and result.
pub(crate) fn offered(engine: &Engine) -> [(&'static str, FuncType); 10]
{
    use ValType::{I32, I64};
    return [
        (host_files::READ_FILE, FuncType::new(engine, [I32, I32, I32, I32], [I32])),
        (host_files::FILE_SIZE, FuncType::new(engine, [I32, I32], [I64])),
        (host_files::READ_FILE_RANGE, FuncType::new(engine, [I32, I32, I64, I32, I32], [I32])),
        (host_files::READ_UNPACKED_RANGE, FuncType::new(engine, [I32, I32, I64, I64, I32, I32], [I32])),
        (host_files::READ_DEFLATE_RANGE, FuncType::new(engine, [I32, I32, I64, I64, I64, I32, I32], [I32])),
        (host_files::READ_LZ4_RANGE, FuncType::new(engine, [I32, I32, I64, I64, I64, I32, I32], [I32])),
        (host_files::LIST_DIRECTORY, FuncType::new(engine, [I32, I32, I32, I32], [I32])),
        (host_files::SHA256_FILE, FuncType::new(engine, [I32, I32, I32, I32], [I32])),
        (host_files::FIND_SHA256_WINDOW, FuncType::new(engine, [I32, I32, I64, I64, I32, I32], [I64])),
        (host_files::READ_SURVEY, FuncType::new(engine, [I32, I64, I32, I32], [I32])),
    ];
}

#[derive(Debug)]
pub(crate) enum ReadFileError
{
    NotFound,
    Denied,
    TooLarge,
}

/// Where a file is that the module asks for, and the note that it did.
fn contained_entry_path(folder: &OpenFolder, relative: &str) -> Result<PathBuf, ReadFileError>
{
    let place = entry_path(folder, relative, false);
    folder.looks.borrow_mut().at(relative, &place);
    return place;
}

/// The place of a path in the folder, which itself is one with `allow_root`.
pub(crate) fn entry_path(
    folder: &OpenFolder,
    relative: &str,
    allow_root: bool,
) -> Result<PathBuf, ReadFileError>
{
    let Some(root) = folder.root.as_deref() else
    {
        return Err(ReadFileError::NotFound);
    };
    if allow_root && (relative.is_empty() || relative == ".")
    {
        return Ok(root.to_path_buf());
    }
    if relative.is_empty() || relative.contains('\\')
    {
        return Err(ReadFileError::Denied);
    }
    let mut has_normal = false;
    for component in Path::new(relative).components()
    {
        match component
        {
            Component::Normal(_) => has_normal = true,
            _ => return Err(ReadFileError::Denied),
        }
    }
    if !has_normal
    {
        return Err(ReadFileError::Denied);
    }
    if let Some(source) = folder.laid_over.source_of(relative)
    {
        return Ok(source.to_path_buf());
    }
    let canonical = root
        .join(relative)
        .canonicalize()
        .map_err(|_| ReadFileError::NotFound)?;
    if !canonical.starts_with(root)
    {
        return Err(ReadFileError::Denied);
    }
    return Ok(canonical);
}

fn read_contained_file(folder: &OpenFolder, relative: &str) -> Result<Vec<u8>, ReadFileError>
{
    let canonical = contained_entry_path(folder, relative)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    if metadata.len() > host_files::MAX_FILE_BYTES
    {
        return Err(ReadFileError::TooLarge);
    }
    let bytes = fs::read(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if u64::try_from(bytes.len()).map_or(true, |len| len > host_files::MAX_FILE_BYTES)
    {
        return Err(ReadFileError::TooLarge);
    }
    return Ok(bytes);
}

fn contained_file_size(folder: &OpenFolder, relative: &str) -> Result<u64, ReadFileError>
{
    let canonical = contained_entry_path(folder, relative)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    return Ok(metadata.len());
}

fn sha256_contained_file(
    folder: &OpenFolder,
    relative: &str,
) -> Result<String, ReadFileError>
{
    let canonical = contained_entry_path(folder, relative)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    return sa_mod_manager_content_identity::sha256_file(&canonical)
        .map_err(|_| ReadFileError::NotFound);
}

fn find_contained_sha256_window(
    folder: &OpenFolder,
    relative: &str,
    start: u64,
    end: u64,
    fingerprint: &[u8; 32],
    step: usize,
) -> Result<Option<u64>, ReadFileError>
{
    if step == 0 || end < start
    {
        return Err(ReadFileError::Denied);
    }
    let canonical = contained_entry_path(folder, relative)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    if end > metadata.len()
    {
        return Err(ReadFileError::Denied);
    }
    let length = end.saturating_sub(start);
    if length > host_files::MAX_WINDOW_SCAN_BYTES
    {
        return Err(ReadFileError::TooLarge);
    }
    if length < 32
    {
        return Ok(None);
    }
    let length = usize::try_from(length).map_err(|_| ReadFileError::Denied)?;
    let mut file = fs::File::open(&canonical).map_err(|_| ReadFileError::NotFound)?;
    {
        use std::io::{Seek, SeekFrom};
        file.seek(SeekFrom::Start(start))
            .map_err(|_| ReadFileError::NotFound)?;
    }
    let mut bytes = vec![0u8; length];
    {
        use std::io::Read;
        file.read_exact(&mut bytes)
            .map_err(|_| ReadFileError::NotFound)?;
    }
    let last_start = length.saturating_sub(32);
    let mut offset = 0usize;
    while offset <= last_start
    {
        let Some(candidate) = bytes.get(offset..offset.saturating_add(32)) else
        {
            break;
        };
        let digest = sha2::Sha256::digest(candidate);
        if digest.as_slice() == fingerprint.as_slice()
        {
            return Ok(Some(start.saturating_add(u64::try_from(offset).unwrap_or(0))));
        }
        offset = offset.saturating_add(step);
    }
    return Ok(None);
}

/// A file of the folder that is read in parts. It stays open until the module has answered.
pub(super) fn opened_file(folder: &OpenFolder, relative: &str) -> Result<Arc<OpenedFile>, ReadFileError>
{
    return folder.opened(relative, || {
        let canonical = contained_entry_path(folder, relative)?;
        let file = fs::File::open(&canonical).map_err(|_| return ReadFileError::NotFound)?;
        let metadata = file.metadata().map_err(|_| return ReadFileError::NotFound)?;
        return if metadata.is_file() { Ok(OpenedFile { file, length: metadata.len(), place: canonical, changed: metadata.modified().ok() }) } else { Err(ReadFileError::NotFound) };
    });
}

fn read_contained_range(
    folder: &OpenFolder,
    relative: &str,
    offset: i64,
    capacity: usize,
) -> Result<Vec<u8>, ReadFileError>
{
    if offset < 0 || capacity > MAX_MEMORY_BYTES
    {
        return Err(ReadFileError::Denied);
    }
    let opened = opened_file(folder, relative)?;
    let offset = u64::try_from(offset).map_err(|_| ReadFileError::Denied)?;
    if offset >= opened.length || capacity == 0
    {
        return Ok(Vec::new());
    }
    let remaining = opened.length.saturating_sub(offset);
    let wanted = remaining.min(u64::try_from(capacity).unwrap_or(u64::MAX));
    let wanted = usize::try_from(wanted).map_err(|_| ReadFileError::Denied)?;
    let mut file = &opened.file;
    {
        use std::io::{Seek, SeekFrom};
        file.seek(SeekFrom::Start(offset))
            .map_err(|_| ReadFileError::NotFound)?;
    }
    let mut bytes = vec![0u8; wanted];
    {
        use std::io::Read;
        file.read_exact(&mut bytes)
            .map_err(|_| ReadFileError::NotFound)?;
    }
    return Ok(bytes);
}

/// What is in a folder that the module asks for, and the note that it did.
fn list_contained_directory(
    folder: &OpenFolder,
    relative: &str,
) -> Result<Vec<u8>, ReadFileError>
{
    let listing = listing_of(folder, relative);
    folder.looks.borrow_mut().listed(relative, listing.as_deref().ok());
    return listing;
}

pub(crate) fn listing_of(folder: &OpenFolder, relative: &str) -> Result<Vec<u8>, ReadFileError>
{
    let laid = folder.laid_over.entries_of(relative);
    let listing = match entry_path(folder, relative, true)
    {
        Ok(canonical) if canonical.is_dir() => Some(fs::read_dir(&canonical).map_err(|_| ReadFileError::NotFound)?),
        // A folder that is only laid over the other one.
        Ok(_) | Err(ReadFileError::NotFound) if !laid.is_empty() => None,
        Ok(_) => return Err(ReadFileError::NotFound),
        Err(error) => return Err(error),
    };
    let mut entries: Vec<serde_json::Value> = Vec::new();
    for (name, entry) in &laid
    {
        let (is_dir, metadata) = match entry
        {
            LaidEntry::Folder => (true, None),
            LaidEntry::File(source) => (false, fs::metadata(source).ok()),
        };
        entries.push(listed_entry(name, is_dir, metadata.as_ref()));
    }
    for entry in listing.into_iter().flatten()
    {
        let entry = entry.map_err(|_| ReadFileError::NotFound)?;
        let name = entry.file_name().to_string_lossy().to_string();
        if laid.iter().any(|(laid, _)| return laid.to_lowercase() == name.to_lowercase())
        {
            continue;
        }
        let is_dir = entry
            .file_type()
            .map(|kind| kind.is_dir())
            .unwrap_or(false);
        entries.push(listed_entry(&name, is_dir, entry.metadata().ok().as_ref()));
    }
    entries.sort_by(|left, right| {
        let left = left.get("name").and_then(serde_json::Value::as_str).unwrap_or("");
        let right = right.get("name").and_then(serde_json::Value::as_str).unwrap_or("");
        return left.cmp(right);
    });
    let bytes = serde_json::to_vec(&entries)
        .map_err(|_| ReadFileError::NotFound)?;
    return Ok(bytes);
}

/// One entry of a folder, as a module is told about it.
fn listed_entry(name: &str, is_dir: bool, metadata: Option<&fs::Metadata>) -> serde_json::Value
{
    let modified_unix = metadata
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_secs());
    return serde_json::json!({
        "name": name,
        "dir": is_dir,
        "len": metadata.map_or(0, |metadata| metadata.len()),
        "modified_unix": modified_unix,
    });
}

fn host_read_file(
    mut caller: Caller<'_, SandboxHost>,
    path_ptr: i32,
    path_len: i32,
    out_ptr: i32,
    out_cap: i32,
) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return host_files::DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return host_files::DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return host_files::DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return host_files::DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return host_files::DENIED;
        };
        text.to_string()
    };
    let bytes = match read_contained_file(&caller.data().folder, &relative)
    {
        Ok(bytes) => bytes,
        Err(ReadFileError::NotFound) => return host_files::NOT_FOUND,
        Err(ReadFileError::Denied) => return host_files::DENIED,
        Err(ReadFileError::TooLarge) => return host_files::TOO_LARGE,
    };
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return host_files::UNAVAILABLE;
    };
    if bytes.len() > out_capacity
    {
        return host_files::BUFFER_TOO_SMALL;
    }
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return host_files::UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return host_files::UNAVAILABLE;
    };
    target.copy_from_slice(&bytes);
    return i32::try_from(bytes.len()).unwrap_or(host_files::TOO_LARGE);
}

fn read_file_error_code(error: ReadFileError) -> i32
{
    return match error
    {
        ReadFileError::NotFound => host_files::NOT_FOUND,
        ReadFileError::Denied => host_files::DENIED,
        ReadFileError::TooLarge => host_files::TOO_LARGE,
    };
}

fn host_file_size(
    mut caller: Caller<'_, SandboxHost>,
    path_ptr: i32,
    path_len: i32,
) -> i64
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return i64::from(host_files::UNAVAILABLE);
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return i64::from(host_files::DENIED);
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return i64::from(host_files::DENIED);
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return i64::from(host_files::DENIED);
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return i64::from(host_files::DENIED);
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return i64::from(host_files::DENIED);
        };
        text.to_string()
    };
    return match contained_file_size(&caller.data().folder, &relative)
    {
        Ok(size) => i64::try_from(size).unwrap_or(i64::MAX),
        Err(error) => i64::from(read_file_error_code(error)),
    };
}

fn host_read_file_range(
    mut caller: Caller<'_, SandboxHost>,
    path_ptr: i32,
    path_len: i32,
    offset: i64,
    out_ptr: i32,
    out_cap: i32,
) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return host_files::DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return host_files::DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return host_files::DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return host_files::DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return host_files::DENIED;
        };
        text.to_string()
    };
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return host_files::UNAVAILABLE;
    };
    let bytes = match read_contained_range(
        &caller.data().folder,
        &relative,
        offset,
        out_capacity,
    )
    {
        Ok(bytes) => bytes,
        Err(ReadFileError::NotFound) => return host_files::NOT_FOUND,
        Err(ReadFileError::Denied) =>
        {
            return if offset < 0 { host_files::INVALID_RANGE } else { host_files::DENIED };
        }
        Err(ReadFileError::TooLarge) => return host_files::TOO_LARGE,
    };
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return host_files::UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return host_files::UNAVAILABLE;
    };
    target.copy_from_slice(&bytes);
    return i32::try_from(bytes.len()).unwrap_or(host_files::TOO_LARGE);
}

fn host_list_directory(
    mut caller: Caller<'_, SandboxHost>,
    path_ptr: i32,
    path_len: i32,
    out_ptr: i32,
    out_cap: i32,
) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return host_files::DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return host_files::DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return host_files::DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return host_files::DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return host_files::DENIED;
        };
        text.to_string()
    };
    let bytes = match list_contained_directory(&caller.data().folder, &relative)
    {
        Ok(bytes) => bytes,
        Err(error) => return read_file_error_code(error),
    };
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return host_files::UNAVAILABLE;
    };
    if bytes.len() > out_capacity
    {
        return host_files::BUFFER_TOO_SMALL;
    }
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return host_files::UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return host_files::UNAVAILABLE;
    };
    target.copy_from_slice(&bytes);
    return i32::try_from(bytes.len()).unwrap_or(host_files::TOO_LARGE);
}

fn host_sha256_file(
    mut caller: Caller<'_, SandboxHost>,
    path_ptr: i32,
    path_len: i32,
    out_ptr: i32,
    out_cap: i32,
) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return host_files::DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return host_files::DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return host_files::DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return host_files::DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return host_files::DENIED;
        };
        text.to_string()
    };
    let digest = match sha256_contained_file(&caller.data().folder, &relative)
    {
        Ok(digest) => digest,
        Err(error) => return read_file_error_code(error),
    };
    let bytes = digest.as_bytes();
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return host_files::UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return host_files::UNAVAILABLE;
    };
    if bytes.len() > out_capacity
    {
        return host_files::BUFFER_TOO_SMALL;
    }
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return host_files::UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return host_files::UNAVAILABLE;
    };
    target.copy_from_slice(bytes);
    return i32::try_from(bytes.len()).unwrap_or(host_files::TOO_LARGE);
}

fn host_find_sha256_window(
    mut caller: Caller<'_, SandboxHost>,
    path_ptr: i32,
    path_len: i32,
    start: i64,
    end: i64,
    fingerprint_ptr: i32,
    step: i32,
) -> i64
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return i64::from(host_files::UNAVAILABLE);
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return i64::from(host_files::DENIED);
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return i64::from(host_files::DENIED);
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return i64::from(host_files::DENIED);
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return i64::from(host_files::DENIED);
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return i64::from(host_files::DENIED);
        };
        text.to_string()
    };
    let Ok(fingerprint_start) = usize::try_from(fingerprint_ptr) else
    {
        return i64::from(host_files::DENIED);
    };
    let Some(fingerprint_end) = fingerprint_start.checked_add(32) else
    {
        return i64::from(host_files::DENIED);
    };
    let fingerprint: [u8; 32] = {
        let Some(slice) = memory.data(&caller).get(fingerprint_start..fingerprint_end) else
        {
            return i64::from(host_files::DENIED);
        };
        let Ok(array) = <[u8; 32]>::try_from(slice) else
        {
            return i64::from(host_files::DENIED);
        };
        array
    };
    let Ok(start) = u64::try_from(start) else
    {
        return i64::from(host_files::DENIED);
    };
    let Ok(end) = u64::try_from(end) else
    {
        return i64::from(host_files::DENIED);
    };
    let Ok(step) = usize::try_from(step) else
    {
        return i64::from(host_files::DENIED);
    };
    return match find_contained_sha256_window(
        &caller.data().folder,
        &relative,
        start,
        end,
        &fingerprint,
        step,
    )
    {
        Ok(Some(offset)) => i64::try_from(offset).unwrap_or(i64::MAX),
        Ok(None) => i64::from(host_files::NOT_FOUND),
        Err(error) => i64::from(read_file_error_code(error)),
    };
}

#[cfg(test)]
mod tests;
