//! The contained files of the game folder, read through the host's imports.
//!
//! Every path is relative to the folder the host opened for this operation.
//! Built for the host itself, for tests, there is no such folder and every
//! read answers `None`.

#[cfg(target_arch = "wasm32")]
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
use sa_mod_manager_plugin_contract::host_files::{BUFFER_TOO_SMALL, MAX_FILE_BYTES};

#[cfg(target_arch = "wasm32")]
const INITIAL_READ_CAPACITY: usize = 1024 * 1024;
/// The host reads no larger file.
#[cfg(target_arch = "wasm32")]
const MAX_READ_CAPACITY: usize = MAX_FILE_BYTES as usize;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "host")]
unsafe extern "C"
{
    fn read_file(
        path_ptr: *const u8,
        path_len: i32,
        out_ptr: *mut u8,
        out_cap: i32,
    ) -> i32;
    fn file_size(path_ptr: *const u8, path_len: i32) -> i64;
    fn read_file_range(
        path_ptr: *const u8,
        path_len: i32,
        offset: i64,
        out_ptr: *mut u8,
        out_cap: i32,
    ) -> i32;
    fn read_unpacked_range(
        path_ptr: *const u8,
        path_len: i32,
        offset: i64,
        length: i64,
        out_ptr: *mut u8,
        out_cap: i32,
    ) -> i32;
    fn read_lz4_range(
        path_ptr: *const u8,
        path_len: i32,
        offset: i64,
        length: i64,
        skip: i64,
        out_ptr: *mut u8,
        out_cap: i32,
    ) -> i32;
    fn list_directory(
        path_ptr: *const u8,
        path_len: i32,
        out_ptr: *mut u8,
        out_cap: i32,
    ) -> i32;
    fn sha256_file(
        path_ptr: *const u8,
        path_len: i32,
        out_ptr: *mut u8,
        out_cap: i32,
    ) -> i32;
    fn find_sha256_window(
        path_ptr: *const u8,
        path_len: i32,
        start: i64,
        end: i64,
        fingerprint_ptr: *const u8,
        step: i32,
    ) -> i64;
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_relative_file(_relative: &str) -> Option<Vec<u8>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn read_relative_file(relative: &str) -> Option<Vec<u8>>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let mut capacity = INITIAL_READ_CAPACITY;
    // unbounded-loop: allow: grows geometrically and exits at MAX_READ_CAPACITY
    loop
    {
        if capacity > MAX_READ_CAPACITY
        {
            return None;
        }
        let mut buffer = vec![0u8; capacity];
        let out_cap = i32::try_from(capacity).ok()?;
        let result = unsafe
        {
            read_file(
                path.as_ptr(),
                path_len,
                buffer.as_mut_ptr(),
                out_cap,
            )
        };
        if result >= 0
        {
            let length = usize::try_from(result).ok()?;
            if length > buffer.len()
            {
                return None;
            }
            buffer.truncate(length);
            // A codec may hold many small files at once.
            buffer.shrink_to_fit();
            return Some(buffer);
        }
        if result == BUFFER_TOO_SMALL
        {
            capacity = capacity.checked_mul(2)?;
            continue;
        }
        return None;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn contained_file_size(_relative: &str) -> Option<u64>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn contained_file_size(relative: &str) -> Option<u64>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let size = unsafe { file_size(path.as_ptr(), path_len) };
    return u64::try_from(size).ok();
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_contained_range(_relative: &str, _offset: u64, _length: usize) -> Option<Vec<u8>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn read_contained_range(relative: &str, offset: u64, length: usize) -> Option<Vec<u8>>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let offset = i64::try_from(offset).ok()?;
    let out_cap = i32::try_from(length).ok()?;
    let mut buffer = vec![0u8; length];
    let result = unsafe
    {
        read_file_range(
            path.as_ptr(),
            path_len,
            offset,
            buffer.as_mut_ptr(),
            out_cap,
        )
    };
    let read = usize::try_from(result).ok()?;
    if read > buffer.len()
    {
        return None;
    }
    buffer.truncate(read);
    return Some(buffer);
}

/// What comes out of the zlib stream in these `length` bytes from `offset`, at most
/// `unpacked` bytes of it. The host does that many times faster than a module.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_unpacked(_relative: &str, _offset: u64, _length: u64, _unpacked: usize) -> Option<Vec<u8>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn read_unpacked(relative: &str, offset: u64, length: u64, unpacked: usize) -> Option<Vec<u8>>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let (offset, length) = (i64::try_from(offset).ok()?, i64::try_from(length).ok()?);
    let out_cap = i32::try_from(unpacked).ok()?;
    let mut buffer = vec![0u8; unpacked];
    let result = unsafe
    {
        read_unpacked_range(path.as_ptr(), path_len, offset, length, buffer.as_mut_ptr(), out_cap)
    };
    buffer.truncate(usize::try_from(result).ok()?);
    return Some(buffer);
}

/// What the LZ4 block in these `length` bytes from `offset` holds from `skip` on, at most
/// `unpacked` bytes of it.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_lz4(_relative: &str, _place: (u64, u64), _skip: u64, _unpacked: usize) -> Option<Vec<u8>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn read_lz4(relative: &str, (offset, length): (u64, u64), skip: u64, unpacked: usize) -> Option<Vec<u8>>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let (offset, length, skip) = (i64::try_from(offset).ok()?, i64::try_from(length).ok()?, i64::try_from(skip).ok()?);
    let out_cap = i32::try_from(unpacked).ok()?;
    let mut buffer = vec![0u8; unpacked];
    let result = unsafe
    {
        read_lz4_range(path.as_ptr(), path_len, offset, length, skip, buffer.as_mut_ptr(), out_cap)
    };
    buffer.truncate(usize::try_from(result).ok()?);
    return Some(buffer);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn contained_directory_entries(_relative: &str) -> Option<Vec<(String, bool)>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn contained_directory_entries(relative: &str) -> Option<Vec<(String, bool)>>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let mut capacity = INITIAL_READ_CAPACITY;
    // unbounded-loop: allow: grows geometrically and exits at MAX_READ_CAPACITY
    loop
    {
        if capacity > MAX_READ_CAPACITY
        {
            return None;
        }
        let mut buffer = vec![0u8; capacity];
        let out_cap = i32::try_from(capacity).ok()?;
        let result = unsafe
        {
            list_directory(path.as_ptr(), path_len, buffer.as_mut_ptr(), out_cap)
        };
        if result >= 0
        {
            let length = usize::try_from(result).ok()?;
            if length > buffer.len()
            {
                return None;
            }
            buffer.truncate(length);
            let entries = serde_json::from_slice::<Value>(&buffer).ok()?;
            let mut names = Vec::new();
            for entry in entries.as_array()?
            {
                let name = entry.get("name")?.as_str()?.to_string();
                let is_dir = entry.get("dir").and_then(Value::as_bool).unwrap_or(false);
                names.push((name, is_dir));
            }
            return Some(names);
        }
        if result == BUFFER_TOO_SMALL
        {
            capacity = capacity.checked_mul(2)?;
            continue;
        }
        return None;
    }
}

pub fn read_range_exact(relative: &str, offset: u64, length: usize) -> Option<Vec<u8>>
{
    let bytes = read_contained_range(relative, offset, length)?;
    if bytes.len() != length
    {
        return None;
    }
    return Some(bytes);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn contained_file_sha256(_relative: &str) -> Option<String>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn contained_file_sha256(relative: &str) -> Option<String>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let mut buffer = vec![0u8; 128];
    let out_cap = i32::try_from(buffer.len()).ok()?;
    let result = unsafe
    {
        sha256_file(path.as_ptr(), path_len, buffer.as_mut_ptr(), out_cap)
    };
    let length = usize::try_from(result).ok()?;
    if length > buffer.len()
    {
        return None;
    }
    buffer.truncate(length);
    return String::from_utf8(buffer).ok();
}

#[cfg(not(target_arch = "wasm32"))]
pub fn contained_find_sha256_window(
    _relative: &str,
    _start: u64,
    _end: u64,
    _fingerprint: &[u8; 32],
    _step: i32,
) -> Option<u64>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
pub fn contained_find_sha256_window(
    relative: &str,
    start: u64,
    end: u64,
    fingerprint: &[u8; 32],
    step: i32,
) -> Option<u64>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let start = i64::try_from(start).ok()?;
    let end = i64::try_from(end).ok()?;
    let result = unsafe
    {
        find_sha256_window(
            path.as_ptr(),
            path_len,
            start,
            end,
            fingerprint.as_ptr(),
            step,
        )
    };
    return u64::try_from(result).ok();
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "host")]
unsafe extern "C"
{
    fn read_deflate_range(path_ptr: *const u8, path_len: i32, offset: i64, length: i64, skip: i64, out_ptr: *mut u8, out_cap: i32) -> i32;
    fn read_survey(number: i32, offset: i64, out_ptr: *mut u8, out_cap: i32) -> i32;
}

/// A survey that this module made for the answer it is asked for now.
#[cfg(target_arch = "wasm32")]
pub fn survey(number: usize) -> Option<Vec<u8>>
{
    let number = i32::try_from(number).ok()?;
    // SAFETY: the host writes at most as many bytes as it is told there is room for.
    let asked = |bytes: &mut [u8]| return usize::try_from(unsafe { read_survey(number, 0, bytes.as_mut_ptr(), i32::try_from(bytes.len()).unwrap_or(0)) }).ok();
    let mut bytes = vec![0; asked(&mut [])?];
    return (asked(&mut bytes)? == bytes.len()).then_some(bytes);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn survey(_number: usize) -> Option<Vec<u8>>
{
    return None;
}

/// A complete raw DEFLATE stream that begins at `offset` of a file and is packed in at most
/// `length` bytes, from `skip` on: as much of it as there is room for, and how much there is
/// altogether from there on. The host remembers the stream, so it can be asked for part by part.
#[cfg(target_arch = "wasm32")]
pub fn read_deflate(relative: &str, (offset, length): (u64, u64), skip: usize, buffer: &mut [u8]) -> Option<usize>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let (offset, length, skip) = (i64::try_from(offset).ok()?, i64::try_from(length).ok()?, i64::try_from(skip).ok()?);
    let out_cap = i32::try_from(buffer.len()).ok()?;
    // SAFETY: the host writes at most as many bytes as it is told there is room for.
    let result = unsafe { read_deflate_range(path.as_ptr(), path_len, offset, length, skip, buffer.as_mut_ptr(), out_cap) };
    return usize::try_from(result).ok();
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_deflate(_relative: &str, _packed: (u64, u64), _skip: usize, _buffer: &mut [u8]) -> Option<usize>
{
    return None;
}
