//! Sandboxed execution of package-declared executable codec modules (contract 1.0).
//!
//! A module is a WebAssembly 1.0 binary exporting:
//! - `memory`: linear memory;
//! - `alloc(len: i32) -> i32`: allocate at least `len` bytes in `memory`;
//! - `run(input_ptr: i32, input_len: i32) -> i64`: read a UTF-8 JSON request and
//!   return `(output_ptr << 32) | output_len` for a UTF-8 JSON response in the
//!   same memory.
//!
//! Modules may optionally import read-only filesystem calls:
//! - `host.read_file(path_ptr: i32, path_len: i32, out_ptr: i32, out_cap: i32)
//!   -> i32` reads a whole contained file up to `MAX_FILE_BYTES`;
//! - `host.file_size(path_ptr: i32, path_len: i32) -> i64` returns a contained
//!   file's byte length (or a negative error code);
//! - `host.read_file_range(path_ptr: i32, path_len: i32, offset: i64,
//!   out_ptr: i32, out_cap: i32) -> i32` reads at most `out_cap` bytes from
//!   `offset` in a contained file, returning the count read (or negative);
//! - `host.list_directory(path_ptr: i32, path_len: i32, out_ptr: i32,
//!   out_cap: i32) -> i32` writes a JSON array of `{"name":"...","dir":bool}`
//!   entries for a contained directory (`"."` is the install root);
//! - `host.sha256_file(path_ptr: i32, path_len: i32, out_ptr: i32,
//!   out_cap: i32) -> i32` writes the contained file's `sha256:<hex>` digest;
//! - `host.find_sha256_window(path_ptr: i32, path_len: i32, start: i64,
//!   end: i64, fingerprint_ptr: i32, step: i32) -> i64` scans a contained file
//!   range for the first `step`-aligned 32-byte window whose SHA-256 equals the
//!   32-byte fingerprint in guest memory, returning the absolute file offset.
//!
//! The host validates every path stays inside the install root and never
//! exposes filesystem writes, processes or network access. Execution is
//! fuel-limited and memory-limited.
//!
//! Requests carry `{contract, codec_id, operation, ...}`. Operations and their
//! response fields:
//! - `source_identity`: `bytes?`/none -> `{"identity": string | null}`
//! - `map_image`: `grid?`, `name?` -> `{"image": {"width", "height", "rgba_hex"} | null}`
//! - `decrypt_save`: `bytes_hex` -> `{"bytes_hex": string | null}`
//! - `item_names`: `file`, `prefix` -> `{"items": [[key, name], ...] | null}`
//! - `marker_positions`: none -> `{"positions": [[x, y], ...] | null}`

//! Package-declared executable plugin host: sandboxed WebAssembly codec and
//! host-operation modules (contract 1.0).

use serde::{Deserialize, Serialize};
use sha2::Digest as _;
use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};
use wasmi::{
    Caller, Config, Engine, Extern, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
};

pub const EXTERNAL_CODEC_CONTRACT: &str = "1.0";
pub const EXTERNAL_PLUGIN_CONTRACT: &str = "1.0";

#[derive(Clone, Debug)]
pub struct ExternalCodec
{
    pub codec_id: String,
    pub module_path: PathBuf,
    pub contract: String,
}

/// A host-compiled plugin that speaks the same JSON operation contract as a
/// sandboxed WebAssembly plugin module, with the host enforcing its contract
/// version and request/response validation.
pub trait NativePlugin
{
    fn invoke(
        &self,
        request: &serde_json::Value,
        install_root: &Path,
    ) -> Result<serde_json::Value, PluginError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginError
{
    Usage(String),
}

impl std::fmt::Display for PluginError
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        return match self
        {
            PluginError::Usage(message) => formatter.write_str(message),
        };
    }
}

impl std::error::Error for PluginError {}
/// Adds a user-readable reason to a plugin sandbox failure.
impl PluginError
{
    pub fn usage(message: impl Into<String>) -> Self
    {
        return Self::Usage(message.into());
    }
}

/// Largest WebAssembly module file the sandbox loads.
const MAX_MODULE_BYTES: u64 = 32 * 1024 * 1024;
/// Largest file `host.read_file` returns to a module.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Largest module linear memory.
const MAX_MEMORY_BYTES: usize = 64 * 1024 * 1024;
/// Host stack given to one sandboxed module execution. Rust guests compiled to
/// WebAssembly can call deeply through JSON/formatting helpers; wasmi executes
/// those calls on the host stack.
const WASM_SANDBOX_STACK_BYTES: usize = 64 * 1024 * 1024;
/// Fuel granted to one module invocation.
const SANDBOX_FUEL: u64 = 5_000_000_000;
/// Largest contained file range `host.find_sha256_window` reads.
const MAX_WINDOW_SCAN_BYTES: u64 = 512 * 1024 * 1024;

const READ_FILE_NOT_FOUND: i32 = -1;
const READ_FILE_DENIED: i32 = -2;
const READ_FILE_TOO_LARGE: i32 = -3;
const READ_FILE_BUFFER_TOO_SMALL: i32 = -4;
const READ_FILE_UNAVAILABLE: i32 = -5;
const READ_FILE_INVALID_RANGE: i32 = -6;

#[derive(Serialize)]
struct SandboxRequest<'a>
{
    contract: &'a str,
    codec_id: &'a str,
    operation: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prefix: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    grid: Option<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

#[derive(Deserialize)]
struct SourceIdentityResponse
{
    #[serde(default)]
    identity: Option<String>,
}

#[derive(Deserialize)]
struct MapImageResponse
{
    #[serde(default)]
    image: Option<MapImagePayload>,
}

#[derive(Deserialize)]
struct MapImagePayload
{
    width: u32,
    height: u32,
    rgba_hex: String,
}

#[derive(Deserialize)]
struct SaveBytesResponse
{
    #[serde(default)]
    bytes_hex: Option<String>,
}

#[derive(Deserialize)]
struct ItemNamesResponse
{
    #[serde(default)]
    items: Option<Vec<[String; 2]>>,
}

#[derive(Deserialize)]
struct MarkerPositionsResponse
{
    #[serde(default)]
    positions: Option<Vec<[f64; 2]>>,
}

struct SandboxHost
{
    install_root: Option<PathBuf>,
    limits: StoreLimits,
}

#[derive(Debug)]
enum ReadFileError
{
    NotFound,
    Denied,
    TooLarge,
}

fn sandbox_error(codec: &ExternalCodec, message: impl std::fmt::Display) -> PluginError
{
    return PluginError::Usage(format!(
        "codec `{}` sandbox: {message}",
        codec.codec_id
    ));
}

fn module_error(label: &str, message: impl std::fmt::Display) -> PluginError
{
    return PluginError::Usage(format!("{label} sandbox: {message}"));
}

fn response_error(codec: &ExternalCodec, operation: &str, error: impl std::fmt::Display) -> PluginError
{
    return sandbox_error(
        codec,
        format!("`{operation}` returned an invalid response: {error}"),
    );
}

pub fn encode_hex(bytes: &[u8]) -> String
{
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes
    {
        let _ = write!(&mut text, "{byte:02x}");
    }
    return text;
}

fn hex_value(byte: u8) -> Option<u8>
{
    return match byte
    {
        b'0'..=b'9' => byte.checked_sub(b'0'),
        b'a'..=b'f' => byte
            .checked_sub(b'a')
            .and_then(|value| value.checked_add(10)),
        b'A'..=b'F' => byte
            .checked_sub(b'A')
            .and_then(|value| value.checked_add(10)),
        _ => None,
    };
}

pub fn decode_hex(text: &str) -> Result<Vec<u8>, String>
{
    let bytes = text.as_bytes();
    let (pairs, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty()
    {
        return Err("hex string has odd length".to_string());
    }
    let mut output = Vec::with_capacity(pairs.len());
    for [high_byte, low_byte] in pairs
    {
        let high = hex_value(*high_byte).ok_or_else(|| "hex string has a non-hex digit".to_string())?;
        let low = hex_value(*low_byte).ok_or_else(|| "hex string has a non-hex digit".to_string())?;
        let value = high
            .checked_mul(16)
            .and_then(|value| value.checked_add(low))
            .ok_or_else(|| "hex string has a non-hex digit".to_string())?;
        output.push(value);
    }
    return Ok(output);
}

fn contained_entry_path(
    install_root: Option<&Path>,
    relative: &str,
    allow_root: bool,
) -> Result<PathBuf, ReadFileError>
{
    let Some(root) = install_root else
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

fn read_contained_file(install_root: Option<&Path>, relative: &str) -> Result<Vec<u8>, ReadFileError>
{
    let canonical = contained_entry_path(install_root, relative, false)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    if metadata.len() > MAX_FILE_BYTES
    {
        return Err(ReadFileError::TooLarge);
    }
    let bytes = fs::read(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if u64::try_from(bytes.len()).map_or(true, |len| len > MAX_FILE_BYTES)
    {
        return Err(ReadFileError::TooLarge);
    }
    return Ok(bytes);
}

fn contained_file_size(install_root: Option<&Path>, relative: &str) -> Result<u64, ReadFileError>
{
    let canonical = contained_entry_path(install_root, relative, false)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    return Ok(metadata.len());
}

fn sha256_contained_file(
    install_root: Option<&Path>,
    relative: &str,
) -> Result<String, ReadFileError>
{
    let canonical = contained_entry_path(install_root, relative, false)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    return sa_mod_manager_content_identity::sha256_file(&canonical)
        .map_err(|_| ReadFileError::NotFound);
}

fn find_contained_sha256_window(
    install_root: Option<&Path>,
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
    let canonical = contained_entry_path(install_root, relative, false)?;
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
    if length > MAX_WINDOW_SCAN_BYTES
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

fn read_contained_range(
    install_root: Option<&Path>,
    relative: &str,
    offset: i64,
    capacity: usize,
) -> Result<Vec<u8>, ReadFileError>
{
    if offset < 0 || capacity > MAX_MEMORY_BYTES
    {
        return Err(ReadFileError::Denied);
    }
    let canonical = contained_entry_path(install_root, relative, false)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_file()
    {
        return Err(ReadFileError::NotFound);
    }
    let offset = u64::try_from(offset).map_err(|_| ReadFileError::Denied)?;
    if offset >= metadata.len() || capacity == 0
    {
        return Ok(Vec::new());
    }
    let remaining = metadata.len().saturating_sub(offset);
    let wanted = remaining.min(u64::try_from(capacity).unwrap_or(u64::MAX));
    let wanted = usize::try_from(wanted).map_err(|_| ReadFileError::Denied)?;
    let mut file = fs::File::open(&canonical).map_err(|_| ReadFileError::NotFound)?;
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

fn list_contained_directory(
    install_root: Option<&Path>,
    relative: &str,
) -> Result<Vec<u8>, ReadFileError>
{
    let canonical = contained_entry_path(install_root, relative, true)?;
    let metadata = fs::metadata(&canonical).map_err(|_| ReadFileError::NotFound)?;
    if !metadata.is_dir()
    {
        return Err(ReadFileError::NotFound);
    }
    let listing = fs::read_dir(&canonical).map_err(|_| ReadFileError::NotFound)?;
    let mut entries: Vec<serde_json::Value> = Vec::new();
    for entry in listing
    {
        let entry = entry.map_err(|_| ReadFileError::NotFound)?;
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry
            .file_type()
            .map(|kind| kind.is_dir())
            .unwrap_or(false);
        let metadata = entry.metadata().ok();
        let len = metadata.as_ref().map_or(0, |metadata| metadata.len());
        let modified_unix = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_secs());
        entries.push(serde_json::json!({
            "name": name,
            "dir": is_dir,
            "len": len,
            "modified_unix": modified_unix,
        }));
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
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return READ_FILE_DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return READ_FILE_DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return READ_FILE_DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return READ_FILE_DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return READ_FILE_DENIED;
        };
        text.to_string()
    };
    let bytes = match read_contained_file(caller.data().install_root.as_deref(), &relative)
    {
        Ok(bytes) => bytes,
        Err(ReadFileError::NotFound) => return READ_FILE_NOT_FOUND,
        Err(ReadFileError::Denied) => return READ_FILE_DENIED,
        Err(ReadFileError::TooLarge) => return READ_FILE_TOO_LARGE,
    };
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    if bytes.len() > out_capacity
    {
        return READ_FILE_BUFFER_TOO_SMALL;
    }
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    target.copy_from_slice(&bytes);
    return i32::try_from(bytes.len()).unwrap_or(READ_FILE_TOO_LARGE);
}

fn read_file_error_code(error: ReadFileError) -> i32
{
    return match error
    {
        ReadFileError::NotFound => READ_FILE_NOT_FOUND,
        ReadFileError::Denied => READ_FILE_DENIED,
        ReadFileError::TooLarge => READ_FILE_TOO_LARGE,
    };
}

fn host_file_size(
    caller: Caller<'_, SandboxHost>,
    path_ptr: i32,
    path_len: i32,
) -> i64
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return i64::from(READ_FILE_UNAVAILABLE);
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return i64::from(READ_FILE_DENIED);
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return i64::from(READ_FILE_DENIED);
        };
        text.to_string()
    };
    return match contained_file_size(caller.data().install_root.as_deref(), &relative)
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
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return READ_FILE_DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return READ_FILE_DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return READ_FILE_DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return READ_FILE_DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return READ_FILE_DENIED;
        };
        text.to_string()
    };
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let bytes = match read_contained_range(
        caller.data().install_root.as_deref(),
        &relative,
        offset,
        out_capacity,
    )
    {
        Ok(bytes) => bytes,
        Err(ReadFileError::NotFound) => return READ_FILE_NOT_FOUND,
        Err(ReadFileError::Denied) =>
        {
            return if offset < 0 { READ_FILE_INVALID_RANGE } else { READ_FILE_DENIED };
        }
        Err(ReadFileError::TooLarge) => return READ_FILE_TOO_LARGE,
    };
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    target.copy_from_slice(&bytes);
    return i32::try_from(bytes.len()).unwrap_or(READ_FILE_TOO_LARGE);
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
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return READ_FILE_DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return READ_FILE_DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return READ_FILE_DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return READ_FILE_DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return READ_FILE_DENIED;
        };
        text.to_string()
    };
    let bytes = match list_contained_directory(caller.data().install_root.as_deref(), &relative)
    {
        Ok(bytes) => bytes,
        Err(error) => return read_file_error_code(error),
    };
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    if bytes.len() > out_capacity
    {
        return READ_FILE_BUFFER_TOO_SMALL;
    }
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    target.copy_from_slice(&bytes);
    return i32::try_from(bytes.len()).unwrap_or(READ_FILE_TOO_LARGE);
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
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return READ_FILE_DENIED;
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return READ_FILE_DENIED;
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return READ_FILE_DENIED;
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return READ_FILE_DENIED;
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return READ_FILE_DENIED;
        };
        text.to_string()
    };
    let digest = match sha256_contained_file(caller.data().install_root.as_deref(), &relative)
    {
        Ok(digest) => digest,
        Err(error) => return read_file_error_code(error),
    };
    let bytes = digest.as_bytes();
    let Ok(out_start) = usize::try_from(out_ptr) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Ok(out_capacity) = usize::try_from(out_cap) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    if bytes.len() > out_capacity
    {
        return READ_FILE_BUFFER_TOO_SMALL;
    }
    let Some(out_end) = out_start.checked_add(bytes.len()) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    let Some(target) = memory.data_mut(&mut caller).get_mut(out_start..out_end) else
    {
        return READ_FILE_UNAVAILABLE;
    };
    target.copy_from_slice(bytes);
    return i32::try_from(bytes.len()).unwrap_or(READ_FILE_TOO_LARGE);
}

fn host_find_sha256_window(
    caller: Caller<'_, SandboxHost>,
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
        return i64::from(READ_FILE_UNAVAILABLE);
    };
    let Ok(path_start) = usize::try_from(path_ptr) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let Ok(path_length) = usize::try_from(path_len) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let Some(path_end) = path_start.checked_add(path_length) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let relative = {
        let Some(slice) = memory.data(&caller).get(path_start..path_end) else
        {
            return i64::from(READ_FILE_DENIED);
        };
        let Ok(text) = std::str::from_utf8(slice) else
        {
            return i64::from(READ_FILE_DENIED);
        };
        text.to_string()
    };
    let Ok(fingerprint_start) = usize::try_from(fingerprint_ptr) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let Some(fingerprint_end) = fingerprint_start.checked_add(32) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let fingerprint: [u8; 32] = {
        let Some(slice) = memory.data(&caller).get(fingerprint_start..fingerprint_end) else
        {
            return i64::from(READ_FILE_DENIED);
        };
        let Ok(array) = <[u8; 32]>::try_from(slice) else
        {
            return i64::from(READ_FILE_DENIED);
        };
        array
    };
    let Ok(start) = u64::try_from(start) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let Ok(end) = u64::try_from(end) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    let Ok(step) = usize::try_from(step) else
    {
        return i64::from(READ_FILE_DENIED);
    };
    return match find_contained_sha256_window(
        caller.data().install_root.as_deref(),
        &relative,
        start,
        end,
        &fingerprint,
        step,
    )
    {
        Ok(Some(offset)) => i64::try_from(offset).unwrap_or(i64::MAX),
        Ok(None) => i64::from(READ_FILE_NOT_FOUND),
        Err(error) => i64::from(read_file_error_code(error)),
    };
}

fn execute(codec: &ExternalCodec, install_root: &Path, request: &SandboxRequest<'_>) -> Result<String, PluginError>
{
    let input = serde_json::to_string(request)
        .map_err(|err| sandbox_error(codec, format!("cannot encode request: {err}")))?;
    return execute_module(
        &codec.module_path,
        &codec.contract,
        EXTERNAL_CODEC_CONTRACT,
        &format!("codec `{}`", codec.codec_id),
        install_root,
        &input,
    );
}

pub fn invoke_plugin(
    plugin_id: &str,
    module_path: &Path,
    contract: &str,
    install_root: &Path,
    operation: &str,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, PluginError>
{
    let host_contract = EXTERNAL_PLUGIN_CONTRACT;
    let mut object = serde_json::Map::new();
    object.insert("contract".to_string(), serde_json::Value::String(host_contract.to_string()));
    object.insert(
        "plugin_id".to_string(),
        serde_json::Value::String(plugin_id.to_string()),
    );
    object.insert(
        "operation".to_string(),
        serde_json::Value::String(operation.to_string()),
    );
    if let Some(entries) = payload.as_object()
    {
        for (key, value) in entries
        {
            object.insert(key.clone(), value.clone());
        }
    }
    let input = serde_json::to_string(&serde_json::Value::Object(object)).map_err(|err| {
        module_error(&format!("plugin `{plugin_id}`"), format!("cannot encode request: {err}"))
    })?;
    let label = format!("plugin `{plugin_id}`");
    let output = execute_module(
        module_path,
        contract,
        host_contract,
        &label,
        install_root,
        &input,
    )?;
    return serde_json::from_str(&output)
        .map_err(|err| module_error(&label, format!("returned invalid JSON: {err}")));
}

/// Execute an embedded WebAssembly module with the same contract checks,
/// filesystem confinement and instruction/memory limits as module files.
pub fn invoke_embedded_module(
    module_bytes: &[u8],
    contract: &str,
    install_root: &Path,
    input: &str,
) -> Result<String, PluginError>
{
    let label = "embedded codec";
    if contract != EXTERNAL_CODEC_CONTRACT
    {
        return Err(module_error(
            label,
            format!(
                "module contract `{contract}` is not supported (host contract is `{EXTERNAL_CODEC_CONTRACT}`)"
            ),
        ));
    }
    if u64::try_from(module_bytes.len()).map_or(true, |len| len > MAX_MODULE_BYTES)
    {
        return Err(module_error(label, "embedded module is too large"));
    }
    return execute_wasm_module(module_bytes, label, install_root, input);
}

fn execute_module(
    module_path: &Path,
    contract: &str,
    expected_contract: &str,
    label: &str,
    install_root: &Path,
    input: &str,
) -> Result<String, PluginError>
{
    if contract != expected_contract
    {
        return Err(module_error(
            label,
            format!(
                "module contract `{contract}` is not supported (host contract is `{expected_contract}`)"
            ),
        ));
    }
    let metadata = fs::metadata(module_path).map_err(|err| {
        module_error(
            label,
            format!("cannot read module {}: {err}", module_path.display()),
        )
    })?;
    if metadata.len() > MAX_MODULE_BYTES
    {
        return Err(module_error(label, "module file is too large"));
    }
    let wasm = fs::read(module_path).map_err(|err| {
        module_error(
            label,
            format!("cannot read module {}: {err}", module_path.display()),
        )
    })?;
    return execute_wasm_module(&wasm, label, install_root, input);
}

fn execute_wasm_module(
    wasm: &[u8],
    label: &str,
    install_root: &Path,
    input: &str,
) -> Result<String, PluginError>
{
    return std::thread::scope(|scope| {
        let handle = std::thread::Builder::new()
            .name("wasm-sandbox".to_string())
            .stack_size(WASM_SANDBOX_STACK_BYTES)
            .spawn_scoped(scope, || {
                return execute_wasm_module_on_stack(wasm, label, install_root, input);
            })
            .map_err(|err| module_error(label, format!("cannot start sandbox worker: {err}")))?;
        return match handle.join()
        {
            Ok(result) => result,
            Err(_) => Err(module_error(label, "sandbox worker panicked")),
        };
    });
}

fn execute_wasm_module_on_stack(
    wasm: &[u8],
    label: &str,
    install_root: &Path,
    input: &str,
) -> Result<String, PluginError>
{
    let mut config = Config::default();
    config.consume_fuel(true);
    config.wasm_multi_memory(false);
    config.wasm_tail_call(false);
    config.wasm_extended_const(false);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, wasm).map_err(|err| {
        module_error(label, format!("module failed validation: {err}"))
    })?;
    let limits = StoreLimitsBuilder::new()
        .memory_size(MAX_MEMORY_BYTES)
        .table_elements(10_000)
        .instances(1)
        .tables(4)
        .memories(1)
        .build();
    let mut store = Store::new(
        &engine,
        SandboxHost {
            install_root: install_root.canonicalize().ok(),
            limits,
        },
    );
    store.limiter(|host| &mut host.limits);
    store
        .set_fuel(SANDBOX_FUEL)
        .map_err(|err| module_error(label, format!("cannot configure sandbox fuel: {err}")))?;
    let mut linker = Linker::new(&engine);
    linker
        .func_wrap("host", "read_file", host_read_file)
        .map_err(|err| module_error(label, format!("cannot define host.read_file: {err}")))?;
    linker
        .func_wrap("host", "file_size", host_file_size)
        .map_err(|err| module_error(label, format!("cannot define host.file_size: {err}")))?;
    linker
        .func_wrap("host", "read_file_range", host_read_file_range)
        .map_err(|err| module_error(label, format!("cannot define host.read_file_range: {err}")))?;
    linker
        .func_wrap("host", "list_directory", host_list_directory)
        .map_err(|err| module_error(label, format!("cannot define host.list_directory: {err}")))?;
    linker
        .func_wrap("host", "sha256_file", host_sha256_file)
        .map_err(|err| module_error(label, format!("cannot define host.sha256_file: {err}")))?;
    linker
        .func_wrap("host", "find_sha256_window", host_find_sha256_window)
        .map_err(|err| module_error(label, format!("cannot define host.find_sha256_window: {err}")))?;
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|err| module_error(label, format!("instantiation failed: {err}")))?;
    let input_len = i32::try_from(input.len())
        .map_err(|_| module_error(label, "request is too large"))?;
    let alloc: TypedFunc<i32, i32> = instance
        .get_typed_func(&store, "alloc")
        .map_err(|err| module_error(label, format!("module has no `alloc` export: {err}")))?;
    let memory = instance
        .get_memory(&store, "memory")
        .ok_or_else(|| module_error(label, "module has no `memory` export"))?;
    let input_ptr = alloc
        .call(&mut store, input_len)
        .map_err(|err| module_error(label, format!("`alloc` failed: {err}")))?;
    let input_start = usize::try_from(input_ptr)
        .map_err(|_| module_error(label, "`alloc` returned a negative pointer"))?;
    let input_end = input_start
        .checked_add(input.len())
        .ok_or_else(|| module_error(label, "`alloc` returned an overflowing pointer"))?;
    if memory.data(&store).len() > MAX_MEMORY_BYTES
    {
        return Err(module_error(label, "module memory exceeds the sandbox limit"));
    }
    let Some(target) = memory.data_mut(&mut store).get_mut(input_start..input_end) else
    {
        return Err(module_error(label, "`alloc` returned a buffer outside memory"));
    };
    target.copy_from_slice(input.as_bytes());
    let run: TypedFunc<(i32, i32), i64> = instance
        .get_typed_func(&store, "run")
        .map_err(|err| module_error(label, format!("module has no `run` export: {err}")))?;
    let packed = run
        .call(&mut store, (input_ptr, input_len))
        .map_err(|err| module_error(label, format!("execution failed: {err}")))?;
    let packed_u64 = u64::from_ne_bytes(packed.to_ne_bytes());
    let packed_bytes = packed_u64.to_be_bytes();
    let (ptr_bytes, len_bytes) = packed_bytes.split_at(4);
    let ptr_value = u32::from_be_bytes(
        ptr_bytes
            .try_into()
            .map_err(|_| module_error(label, "`run` returned an invalid result pointer"))?,
    );
    let len_value = u32::from_be_bytes(
        len_bytes
            .try_into()
            .map_err(|_| module_error(label, "`run` returned an invalid result length"))?,
    );
    let output_start = usize::try_from(ptr_value)
        .map_err(|_| module_error(label, "`run` returned an invalid result pointer"))?;
    let output_len = usize::try_from(len_value)
        .map_err(|_| module_error(label, "`run` returned an invalid result length"))?;
    if output_len > MAX_MEMORY_BYTES
    {
        return Err(module_error(label, "`run` returned an oversized result"));
    }
    let output_end = output_start
        .checked_add(output_len)
        .ok_or_else(|| module_error(label, "`run` returned an overflowing result"))?;
    let output = {
        let Some(slice) = memory.data(&store).get(output_start..output_end) else
        {
            return Err(module_error(label, "`run` returned a result outside memory"));
        };
        slice.to_vec()
    };
    return String::from_utf8(output).map_err(|_| module_error(label, "`run` returned non-UTF-8 JSON"));
}

fn base_request<'a>(codec: &'a ExternalCodec, operation: &'a str) -> SandboxRequest<'a>
{
    return SandboxRequest {
        contract: EXTERNAL_CODEC_CONTRACT,
        codec_id: codec.codec_id.as_str(),
        operation,
        bytes_hex: None,
        file: None,
        prefix: None,
        grid: None,
        name: None,
    };
}

fn execute_native(
    plugin: &dyn NativePlugin,
    codec: &ExternalCodec,
    install_root: &Path,
    request: &SandboxRequest<'_>,
) -> Result<String, PluginError>
{
    if codec.contract != EXTERNAL_CODEC_CONTRACT
    {
        return Err(sandbox_error(
            codec,
            format!(
                "module contract `{}` is not supported (host contract is `{EXTERNAL_CODEC_CONTRACT}`)",
                codec.contract
            ),
        ));
    }
    let payload = serde_json::to_value(request)
        .map_err(|err| sandbox_error(codec, format!("cannot encode request: {err}")))?;
    let response = plugin.invoke(&payload, install_root)?;
    return serde_json::to_string(&response)
        .map_err(|err| sandbox_error(codec, format!("cannot encode response: {err}")));
}

fn parse_item_names(
    codec: &ExternalCodec,
    text: &str,
) -> Result<Option<Vec<(String, String)>>, PluginError>
{
    let response: ItemNamesResponse =
        serde_json::from_str(text).map_err(|err| response_error(codec, "item_names", err))?;
    let Some(items) = response.items else
    {
        return Ok(None);
    };
    let mut names = Vec::with_capacity(items.len());
    for pair in items
    {
        let [key, name] = pair;
        names.push((key, name));
    }
    return Ok(Some(names));
}

fn parse_source_identity(
    codec: &ExternalCodec,
    text: &str,
) -> Result<Option<String>, PluginError>
{
    let response: SourceIdentityResponse =
        serde_json::from_str(text).map_err(|err| response_error(codec, "source_identity", err))?;
    return Ok(response.identity);
}

fn parse_map_image(
    codec: &ExternalCodec,
    text: &str,
) -> Result<Option<MapImage>, PluginError>
{
    let response: MapImageResponse =
        serde_json::from_str(text).map_err(|err| response_error(codec, "map_image", err))?;
    let Some(payload) = response.image else
    {
        return Ok(None);
    };
    let rgba = decode_hex(&payload.rgba_hex)
        .map_err(|err| response_error(codec, "map_image", format!("invalid rgba_hex: {err}")))?;
    let width = usize::try_from(payload.width).map_err(|_| {
        response_error(codec, "map_image", "image width does not fit this host")
    })?;
    let height = usize::try_from(payload.height).map_err(|_| {
        response_error(codec, "map_image", "image height does not fit this host")
    })?;
    let expected = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| response_error(codec, "map_image", "image dimensions overflow"))?;
    if rgba.len() != expected
    {
        return Err(response_error(
            codec,
            "map_image",
            format!(
                "rgba has {} bytes, expected {expected}",
                rgba.len()
            ),
        ));
    }
    return Ok(Some(MapImage {
        width: payload.width,
        height: payload.height,
        rgba,
    }));
}

fn parse_decrypt_save(
    codec: &ExternalCodec,
    text: &str,
) -> Result<Option<Vec<u8>>, PluginError>
{
    let response: SaveBytesResponse =
        serde_json::from_str(text).map_err(|err| response_error(codec, "decrypt_save", err))?;
    let Some(bytes_hex) = response.bytes_hex else
    {
        return Ok(None);
    };
    let decoded = decode_hex(&bytes_hex)
        .map_err(|err| response_error(codec, "decrypt_save", format!("invalid bytes_hex: {err}")))?;
    return Ok(Some(decoded));
}

fn parse_marker_positions(
    codec: &ExternalCodec,
    text: &str,
) -> Result<Option<Vec<[f64; 2]>>, PluginError>
{
    let response: MarkerPositionsResponse =
        serde_json::from_str(text).map_err(|err| response_error(codec, "marker_positions", err))?;
    let Some(positions) = response.positions else
    {
        return Ok(None);
    };
    if positions
        .iter()
        .flatten()
        .any(|value| !value.is_finite())
    {
        return Err(response_error(
            codec,
            "marker_positions",
            "positions must be finite numbers",
        ));
    }
    return Ok(Some(positions));
}

pub fn item_names(
    codec: &ExternalCodec,
    install_root: &Path,
    file: &str,
    prefix: &str,
) -> Result<Option<Vec<(String, String)>>, PluginError>
{
    let mut request = base_request(codec, "item_names");
    request.file = Some(file);
    request.prefix = Some(prefix);
    let text = execute(codec, install_root, &request)?;
    return parse_item_names(codec, &text);
}

pub fn native_item_names(
    plugin: &dyn NativePlugin,
    codec: &ExternalCodec,
    install_root: &Path,
    file: &str,
    prefix: &str,
) -> Result<Option<Vec<(String, String)>>, PluginError>
{
    let mut request = base_request(codec, "item_names");
    request.file = Some(file);
    request.prefix = Some(prefix);
    let text = execute_native(plugin, codec, install_root, &request)?;
    return parse_item_names(codec, &text);
}

pub fn source_identity(
    codec: &ExternalCodec,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<String>, PluginError>
{
    let mut request = base_request(codec, "source_identity");
    request.grid = grid;
    request.name = name;
    let text = execute(codec, install_root, &request)?;
    return parse_source_identity(codec, &text);
}

pub fn native_source_identity(
    plugin: &dyn NativePlugin,
    codec: &ExternalCodec,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<String>, PluginError>
{
    let mut request = base_request(codec, "source_identity");
    request.grid = grid;
    request.name = name;
    let text = execute_native(plugin, codec, install_root, &request)?;
    return parse_source_identity(codec, &text);
}

pub fn map_image(
    codec: &ExternalCodec,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<MapImage>, PluginError>
{
    let mut request = base_request(codec, "map_image");
    request.grid = grid;
    request.name = name;
    let text = execute(codec, install_root, &request)?;
    return parse_map_image(codec, &text);
}

pub fn native_map_image(
    plugin: &dyn NativePlugin,
    codec: &ExternalCodec,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<MapImage>, PluginError>
{
    let mut request = base_request(codec, "map_image");
    request.grid = grid;
    request.name = name;
    let text = execute_native(plugin, codec, install_root, &request)?;
    return parse_map_image(codec, &text);
}

pub fn decrypt_save(
    codec: &ExternalCodec,
    install_root: &Path,
    bytes: &[u8],
) -> Result<Option<Vec<u8>>, PluginError>
{
    let mut request = base_request(codec, "decrypt_save");
    request.bytes_hex = Some(encode_hex(bytes));
    let text = execute(codec, install_root, &request)?;
    return parse_decrypt_save(codec, &text);
}

pub fn native_decrypt_save(
    plugin: &dyn NativePlugin,
    codec: &ExternalCodec,
    install_root: &Path,
    bytes: &[u8],
) -> Result<Option<Vec<u8>>, PluginError>
{
    let mut request = base_request(codec, "decrypt_save");
    request.bytes_hex = Some(encode_hex(bytes));
    let text = execute_native(plugin, codec, install_root, &request)?;
    return parse_decrypt_save(codec, &text);
}

pub fn marker_positions(
    codec: &ExternalCodec,
    install_root: &Path,
) -> Result<Option<Vec<[f64; 2]>>, PluginError>
{
    let request = base_request(codec, "marker_positions");
    let text = execute(codec, install_root, &request)?;
    return parse_marker_positions(codec, &text);
}

pub fn native_marker_positions(
    plugin: &dyn NativePlugin,
    codec: &ExternalCodec,
    install_root: &Path,
) -> Result<Option<Vec<[f64; 2]>>, PluginError>
{
    let request = base_request(codec, "marker_positions");
    let text = execute_native(plugin, codec, install_root, &request)?;
    return parse_marker_positions(codec, &text);
}

#[cfg(test)]
mod tests
{
    use super::*;

    struct FixedPlugin
    {
        response: serde_json::Value,
    }

    impl NativePlugin for FixedPlugin
    {
        fn invoke(
            &self,
            request: &serde_json::Value,
            _install_root: &Path,
        ) -> Result<serde_json::Value, PluginError>
        {
            assert_eq!(
                request.get("operation").and_then(serde_json::Value::as_str),
                Some("item_names")
            );
            return Ok(self.response.clone());
        }
    }

    fn codec(contract: &str) -> ExternalCodec
    {
        return ExternalCodec {
            codec_id: "seventh.items".to_string(),
            module_path: PathBuf::new(),
            contract: contract.to_string(),
        };
    }

    #[test]
    fn a_native_plugin_uses_the_codec_contract_and_response_validation()
    {
        let plugin = FixedPlugin {
            response: serde_json::json!({ "items": [["key", "Name"]] }),
        };
        let names = native_item_names(
            &plugin,
            &codec(EXTERNAL_CODEC_CONTRACT),
            Path::new("."),
            "items.dat",
            "prefix",
        )
        .expect("native response passes the shared parser");
        assert_eq!(
            names,
            Some(vec![("key".to_string(), "Name".to_string())])
        );

        let error = native_item_names(
            &plugin,
            &codec("2.0"),
            Path::new("."),
            "items.dat",
            "prefix",
        )
        .expect_err("native plugins enforce the same contract version");
        assert!(
            error.to_string().contains("not supported") && error.to_string().contains("2.0"),
            "{error}"
        );

        let bad = FixedPlugin {
            response: serde_json::json!({ "items": "not pairs" }),
        };
        let error = native_item_names(
            &bad,
            &codec(EXTERNAL_CODEC_CONTRACT),
            Path::new("."),
            "items.dat",
            "prefix",
        )
        .expect_err("native responses pass the same validation");
        assert!(error.to_string().contains("invalid response"), "{error}");
    }

    #[test]
    fn sandbox_filesystem_helpers_are_contained_and_bounded()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-plugin-host-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("folder")).expect("create fixture folder");
        std::fs::write(root.join("data.bin"), b"0123456789").expect("write fixture file");
        std::fs::write(root.join("folder").join("a.txt"), b"a").expect("write nested fixture");
        std::fs::write(root.join("folder").join("b.txt"), b"b").expect("write nested fixture");
        let root = root.canonicalize().expect("canonical fixture root");
        assert_eq!(
            contained_file_size(Some(&root), "data.bin").expect("fixture size"),
            10
        );
        assert_eq!(
            read_contained_range(Some(&root), "data.bin", 3, 4).expect("fixture range"),
            b"3456"
        );
        assert!(
            read_contained_range(Some(&root), "data.bin", 100, 4)
                .expect("range past EOF is empty")
                .is_empty()
        );
        assert!(matches!(
            read_contained_range(Some(&root), "data.bin", -1, 4),
            Err(ReadFileError::Denied)
        ));
        assert!(matches!(
            contained_file_size(Some(&root), "../outside"),
            Err(ReadFileError::Denied) | Err(ReadFileError::NotFound)
        ));
        let listing = list_contained_directory(Some(&root), ".").expect("fixture listing");
        let entries: Vec<serde_json::Value> =
            serde_json::from_slice(&listing).expect("listing is JSON");
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries.first().and_then(|entry| entry.get("name")).and_then(serde_json::Value::as_str),
            Some("data.bin")
        );
        assert_eq!(
            entries.get(1).and_then(|entry| entry.get("dir")).and_then(serde_json::Value::as_bool),
            Some(true)
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn sandboxed_modules_can_use_range_reads_sizes_and_directory_listing()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-plugin-host-abi-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        std::fs::write(root.join("data.bin"), b"0123456789").expect("write fixture file");
        let response = r#"{"identity":"ok"}"#;
        let escaped = response.replace('"', "\\\"");
        let wat = format!(
            r#"(module
                (import "host" "file_size" (func $file_size (param i32 i32) (result i64)))
                (import "host" "read_file_range"
                    (func $read_range (param i32 i32 i64 i32 i32) (result i32)))
                (import "host" "list_directory"
                    (func $list_dir (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (data (i32.const 256) "data.bin")
                (data (i32.const 300) ".")
                (data (i32.const 0) "{escaped}")
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (func (export "run") (param i32 i32) (result i64)
                    (local $size i64)
                    (local $read i32)
                    (local $listed i32)
                    (local.set $size (call $file_size (i32.const 256) (i32.const 8)))
                    (if (i64.ne (local.get $size) (i64.const 10))
                        (then (unreachable)))
                    (local.set $read (call $read_range
                        (i32.const 256) (i32.const 8) (i64.const 3)
                        (i32.const 2048) (i32.const 4)))
                    (if (i32.ne (local.get $read) (i32.const 4))
                        (then (unreachable)))
                    (local.set $listed (call $list_dir
                        (i32.const 300) (i32.const 1) (i32.const 1024) (i32.const 1000)))
                    (if (i32.le_s (local.get $listed) (i32.const 0))
                        (then (unreachable)))
                    (i64.const {})))"#,
            response.len()
        );
        let module_path = root.join("abi.wasm");
        std::fs::write(&module_path, wat::parse_str(&wat).expect("compile fixture module"))
            .expect("write fixture module");
        let output = execute_module(
            &module_path,
            EXTERNAL_CODEC_CONTRACT,
            EXTERNAL_CODEC_CONTRACT,
            "test codec",
            &root,
            "{}",
        )
        .expect("sandboxed filesystem calls execute");
        assert_eq!(output, response);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn sha256_window_scan_finds_a_step_aligned_preimage()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-plugin-host-scan-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let mut contents = vec![0u8; 64];
        let key = [7u8; 32];
        contents[16..48].copy_from_slice(&key);
        std::fs::write(root.join("game.bin"), &contents).expect("write fixture file");
        let canonical_root = root.canonicalize().expect("canonical root");
        let fingerprint: [u8; 32] = sha2::Sha256::digest(key).into();
        let found = find_contained_sha256_window(
            Some(&canonical_root),
            "game.bin",
            0,
            64,
            &fingerprint,
            4,
        )
        .expect("scan succeeds");
        assert_eq!(found, Some(16));
        let missing = [9u8; 32];
        let absent = find_contained_sha256_window(
            Some(&canonical_root),
            "game.bin",
            0,
            64,
            &missing,
            1,
        )
        .expect("scan succeeds");
        assert_eq!(absent, None);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn sandboxed_modules_can_hash_files_and_scan_sha256_windows()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-plugin-host-scan-abi-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let mut contents = vec![0u8; 64];
        let key = [7u8; 32];
        contents[16..48].copy_from_slice(&key);
        std::fs::write(root.join("game.bin"), &contents).expect("write fixture file");
        let fingerprint: [u8; 32] = sha2::Sha256::digest(key).into();
        let escaped_fingerprint: String = fingerprint
            .iter()
            .map(|byte| format!("\\{byte:02x}"))
            .collect();
        let response = r#"{"identity":"ok"}"#;
        let escaped = response.replace('"', "\\\"");
        let wat = format!(
            r#"(module
                (import "host" "find_sha256_window"
                    (func $find (param i32 i32 i64 i64 i32 i32) (result i64)))
                (import "host" "sha256_file"
                    (func $sha (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (data (i32.const 256) "game.bin")
                (data (i32.const 512) "{escaped_fingerprint}")
                (data (i32.const 0) "{escaped}")
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (func (export "run") (param i32 i32) (result i64)
                    (local $found i64)
                    (local $hashed i32)
                    (local.set $found (call $find
                        (i32.const 256) (i32.const 8) (i64.const 0) (i64.const 64)
                        (i32.const 512) (i32.const 4)))
                    (if (i64.ne (local.get $found) (i64.const 16))
                        (then (unreachable)))
                    (local.set $hashed (call $sha
                        (i32.const 256) (i32.const 8) (i32.const 1024) (i32.const 128)))
                    (if (i32.ne (local.get $hashed) (i32.const 71))
                        (then (unreachable)))
                    (i64.const {})))"#,
            response.len()
        );
        let module_path = root.join("scan-abi.wasm");
        std::fs::write(&module_path, wat::parse_str(&wat).expect("compile fixture module"))
            .expect("write fixture module");
        let output = execute_module(
            &module_path,
            EXTERNAL_CODEC_CONTRACT,
            EXTERNAL_CODEC_CONTRACT,
            "test codec",
            &root,
            "{}",
        )
        .expect("sandboxed hash calls execute");
        assert_eq!(output, response);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
