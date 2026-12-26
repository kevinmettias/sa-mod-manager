//! Guest entry points for official codecs compiled to WebAssembly.
//!
//! The host allocates request bytes through `alloc`, calls `run(ptr, len)` and
//! reads the returned `(output_ptr << 32) | output_len` JSON response from the
//! module's exported memory. When an operation cannot answer, the module traps
//! and `failure` returns why. Files are read only through the contained host
//! imports.

use serde_json::{Value, json};

mod failure;
mod map_texture;
mod pictures;
mod positions;
mod radar_tiles;
mod modloader_ini;
mod domain_plugins;
mod save_codec;
mod archive_format;
mod img_archive;
mod game_doctors;

use failure::refuse;

/// The file the navpoint codec's identity stands for when none is named.
const SAINTS_ROW_2_CDS_FILE: &str = "cds_sr2_city.cts";
const GTA_V_HEADER_BYTES: usize = 0x4000;
#[cfg(target_arch = "wasm32")]
const READ_FILE_BUFFER_TOO_SMALL: i32 = -4;
#[cfg(target_arch = "wasm32")]
const INITIAL_READ_CAPACITY: usize = 1024 * 1024;
#[cfg(target_arch = "wasm32")]
const MAX_READ_CAPACITY: usize = 64 * 1024 * 1024;
const MAX_EFFECTIVE_FILE_BYTES: i64 = 32 * 1024 * 1024;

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
fn read_relative_file(_relative: &str) -> Option<Vec<u8>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
fn read_relative_file(relative: &str) -> Option<Vec<u8>>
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
            return Some(buffer);
        }
        if result == READ_FILE_BUFFER_TOO_SMALL
        {
            capacity = capacity.checked_mul(2)?;
            continue;
        }
        return None;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn contained_file_size(_relative: &str) -> Option<u64>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
fn contained_file_size(relative: &str) -> Option<u64>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let size = unsafe { file_size(path.as_ptr(), path_len) };
    return u64::try_from(size).ok();
}

#[cfg(not(target_arch = "wasm32"))]
fn read_contained_range(_relative: &str, _offset: u64, _length: usize) -> Option<Vec<u8>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
fn read_contained_range(relative: &str, offset: u64, length: usize) -> Option<Vec<u8>>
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

#[cfg(not(target_arch = "wasm32"))]
fn contained_directory_entries(_relative: &str) -> Option<Vec<(String, bool)>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
fn contained_directory_entries(relative: &str) -> Option<Vec<(String, bool)>>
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
        if result == READ_FILE_BUFFER_TOO_SMALL
        {
            capacity = capacity.checked_mul(2)?;
            continue;
        }
        return None;
    }
}

fn read_range_exact(relative: &str, offset: u64, length: usize) -> Option<Vec<u8>>
{
    let bytes = read_contained_range(relative, offset, length)?;
    if bytes.len() != length
    {
        return None;
    }
    return Some(bytes);
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

#[cfg(not(target_arch = "wasm32"))]
fn contained_file_sha256(_relative: &str) -> Option<String>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
fn contained_file_sha256(relative: &str) -> Option<String>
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
fn contained_find_sha256_window(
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
fn contained_find_sha256_window(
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

fn decode_hex(text: &str) -> Option<Vec<u8>>
{
    let bytes = text.as_bytes();
    if bytes.len().rem_euclid(2) != 0
    {
        return None;
    }
    let nibble = |byte: u8| -> Option<u8>
    {
        return match byte
        {
            b'0'..=b'9' => Some(byte.saturating_sub(b'0')),
            b'a'..=b'f' => Some(byte.saturating_sub(b'a').saturating_add(10)),
            b'A'..=b'F' => Some(byte.saturating_sub(b'A').saturating_add(10)),
            _ => None,
        };
    };
    let mut out = Vec::with_capacity(bytes.len().checked_div(2)?);
    for pair in bytes.chunks_exact(2)
    {
        let high = nibble(*pair.first()?)?;
        let low = nibble(*pair.get(1)?)?;
        out.push(high.checked_shl(4)? | low);
    }
    return Some(out);
}

fn gta_v_data_section_range(executable: &str, file_len: u64) -> Option<(u64, u64)>
{
    let header_len = usize::try_from(
        file_len.min(u64::try_from(GTA_V_HEADER_BYTES).unwrap_or(0)),
    )
    .ok()?;
    let bytes = read_range_exact(executable, 0, header_len)?;
    let pe_value = read_u32(&bytes, 0x3c)?;
    let pe_offset = usize::try_from(pe_value).ok()?;
    let signature_end = pe_offset.checked_add(4)?;
    if bytes.get(pe_offset..signature_end) != Some(b"PE\0\0".as_slice())
    {
        return None;
    }
    let coff = signature_end;
    let section_count = usize::from(read_u16(&bytes, coff.checked_add(2)?)?);
    let optional_size = usize::from(read_u16(&bytes, coff.checked_add(16)?)?);
    let table = coff.checked_add(20)?.checked_add(optional_size)?;
    for index in 0..section_count
    {
        let header = table.checked_add(index.checked_mul(40)?)?;
        let name_end = header.checked_add(8)?;
        let name = bytes.get(header..name_end)?;
        let trimmed = name.split(|byte| *byte == 0).next().unwrap_or(&[]);
        if trimmed != b".data"
        {
            continue;
        }
        let size = u64::from(read_u32(&bytes, header.checked_add(16)?)?);
        let pointer = u64::from(read_u32(&bytes, header.checked_add(20)?)?);
        let end = pointer.checked_add(size)?;
        if end <= file_len
        {
            return Some((pointer, end));
        }
    }
    return None;
}

fn derive_gta_v_save_key() -> [u8; 32]
{
    for name in ["GTA5.exe", "GTA5_Enhanced.exe"]
    {
        let Some(file_len) = contained_file_size(name) else
        {
            continue;
        };
        let (start, end) = gta_v_data_section_range(name, file_len)
            .unwrap_or((0, file_len));
        for step in [4i32, 1i32]
        {
            let Some(offset) = contained_find_sha256_window(
                name,
                start,
                end,
                &sa_mod_manager_gta_v_codec::KEY_FINGERPRINT,
                step,
            ) else
            {
                continue;
            };
            let key_bytes = read_range_exact(
                name,
                offset,
                sa_mod_manager_gta_v_codec::KEY_FINGERPRINT.len(),
            )
            .unwrap_or_else(|| refuse(format!("cannot read the save key from `{name}`")));
            let Ok(key) = <[u8; 32]>::try_from(key_bytes.as_slice()) else
            {
                refuse("the save key has an unexpected length");
            };
            return key;
        }
    }
    refuse("the save key was not found in GTA5.exe or GTA5_Enhanced.exe in the game folder");
}

fn decrypt_gta_v_save(bytes: &[u8]) -> Vec<u8>
{
    let header_size = sa_mod_manager_gta_v_codec::HEADER_SIZE;
    let magic_end = header_size.saturating_add(sa_mod_manager_gta_v_codec::PSIN_MAGIC.len());
    let already_plain = bytes
        .get(header_size..magic_end)
        == Some(sa_mod_manager_gta_v_codec::PSIN_MAGIC.as_slice());
    let key = if already_plain
    {
        [0u8; 32]
    }
    else
    {
        derive_gta_v_save_key()
    };
    return sa_mod_manager_gta_v_codec::decrypt_save_with_key(bytes, &key)
        .unwrap_or_else(|reason| refuse(reason));
}

/// The game folder as the format readers see it.
struct GuestFileSource;

impl sa_mod_manager_rage_codecs::FileSource for GuestFileSource
{
    fn file_len(&self, path: &str) -> Result<Option<u64>, String>
    {
        return Ok(contained_file_size(path));
    }

    fn read_range(&self, path: &str, offset: u64, length: usize) -> Result<Vec<u8>, String>
    {
        return read_range_exact(path, offset, length)
            .ok_or_else(|| format!("read {length} bytes at {offset} of `{path}` failed"));
    }

    fn find_sha256_window(
        &self,
        path: &str,
        range: std::ops::Range<u64>,
        fingerprint: &[u8; 32],
        step: u32,
    ) -> Result<Option<u64>, String>
    {
        let step = i32::try_from(step).map_err(|_| format!("search step {step} is too large"))?;
        return Ok(contained_find_sha256_window(path, range.start, range.end, fingerprint, step));
    }
}

impl sa_mod_manager_volition_codecs::saints_row_2::FileSource for GuestFileSource
{
    fn read_loose(&self, file_name: &str) -> Option<Result<Vec<u8>, String>>
    {
        let loose = format!("Mods/{file_name}");
        let size = contained_file_size(&loose)?;
        if size > u64::try_from(MAX_EFFECTIVE_FILE_BYTES).unwrap_or(0)
        {
            return Some(Err("loose file exceeds maximum effective file size".to_string()));
        }
        let size = usize::try_from(size)
            .map_err(|_| "loose file size too large".to_string());
        return Some(size.and_then(|size| {
            read_range_exact(&loose, 0, size)
                .ok_or_else(|| format!("read loose file `{loose}` failed"))
        }));
    }

    fn list_root_archives(&self) -> Result<Vec<String>, String>
    {
        let Some(entries) = contained_directory_entries(".") else
        {
            return Ok(Vec::new());
        };
        let mut archives = Vec::new();
        for (name, is_dir) in entries
        {
            if is_dir || !name.to_ascii_lowercase().ends_with(".vpp_pc")
            {
                continue;
            }
            archives.push(name);
        }
        return Ok(archives);
    }

    fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>
    {
        return Ok(contained_file_size(archive));
    }

    fn read_archive_range(
        &self,
        archive: &str,
        offset: u64,
        length: u64,
    ) -> Result<Vec<u8>, String>
    {
        let length = usize::try_from(length)
            .map_err(|_| "archive range length too large".to_string())?;
        return read_range_exact(archive, offset, length)
            .ok_or_else(|| format!("read archive range {offset}+{length} from `{archive}` failed"));
    }
}

/// The effective copy of a game file: loose in `Mods`, else from the archives.
fn read_effective_file(file_name: &str) -> Vec<u8>
{
    let result = sa_mod_manager_volition_codecs::saints_row_2::read_effective_file_from(
        &GuestFileSource,
        file_name,
    );
    return match result
    {
        Ok(Some(bytes)) => bytes,
        Ok(None) => refuse(format!(
            "`{file_name}` is not in Mods or in a .vpp_pc archive of the game folder"
        )),
        Err(reason) => refuse(reason),
    };
}

fn request_grid(request: &Value) -> Option<[usize; 2]>
{
    let value = request.get("grid")?;
    if value.is_null()
    {
        return None;
    }
    let sizes: Option<Vec<usize>> = value.as_array().and_then(|sizes| {
        return sizes
            .iter()
            .map(|size| size.as_u64().and_then(|size| usize::try_from(size).ok()))
            .collect();
    });
    let Some(&[columns, rows]) = sizes.as_deref() else
    {
        refuse("`grid` must be two whole numbers, [columns, rows]");
    };
    return Some([columns, rows]);
}

/// A text field the operation cannot run without.
fn required_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| refuse(format!("the request has no `{key}`")));
}

fn unknown_operation(codec_id: &str, operation: &str) -> !
{
    refuse(format!("codec `{codec_id}` has no operation `{operation}`"));
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16>
{
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 2] = slice.try_into().ok()?;
    return Some(u16::from_le_bytes(array));
}

fn encode_hex(bytes: &[u8]) -> String
{
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes
    {
        let high = usize::from(byte >> 4);
        let low = usize::from(byte & 0x0f);
        if let (Some(&high_char), Some(&low_char)) = (DIGITS.get(high), DIGITS.get(low))
        {
            text.push(char::from(high_char));
            text.push(char::from(low_char));
        }
    }
    return text;
}

/// Leave bytes in this module's memory for the host to read and return their
/// place as `(ptr << 32) | len`. The host drops the whole module afterwards.
#[allow(clippy::arithmetic_side_effects, unsafe_code)]
fn leak_to_host(mut bytes: Vec<u8>) -> i64
{
    let ptr = bytes.as_mut_ptr();
    let len = bytes.len();
    std::mem::forget(bytes);
    let ptr = ptr as usize as u32;
    let len = u32::try_from(len).unwrap_or(0);
    let packed = (u64::from(ptr) << 32) | u64::from(len);
    return packed as i64;
}

/// The names of a navpoint file's entries, as checklist ids and names.
fn navpoint_names(request: &Value) -> Value
{
    let file = required_text(request, "file");
    let prefix = required_text(request, "prefix");
    let bytes = read_effective_file(file);
    let items: Vec<Value> =
        sa_mod_manager_volition_codecs::saints_row_2::parse_navpoints(&bytes, prefix)
            .into_iter()
            .map(|navpoint| json!([navpoint.name, navpoint.name]))
            .collect();
    if items.is_empty()
    {
        refuse(format!("`{file}` has no navpoint whose name starts with `{prefix}`"));
    }
    return json!({ "items": items });
}

fn handle(request: &Value) -> Value
{
    let codec_id = request
        .get("codec_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let operation = request
        .get("operation")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if operation == "modloader_ini" // plugin-operation: allow: guest-side sandbox wire operation dispatch
    {
        return modloader_ini::handle(request);
    }
    if operation == "save_codec" // plugin-operation: allow: guest-side sandbox wire operation dispatch
    {
        return save_codec::handle(request);
    }
    if operation == "img_archive" // plugin-operation: allow: guest-side sandbox wire operation dispatch
    {
        return img_archive::handle(request);
    }
    if operation == "archive_format" // plugin-operation: allow: guest-side sandbox wire operation dispatch
    {
        return archive_format::handle(request);
    }
    if operation == "diagnose" // plugin-operation: allow: guest-side sandbox wire operation dispatch
    {
        return sa_mod_manager_game_doctors::diagnose(request);
    }
    if operation == "game_doctors" // plugin-operation: allow: guest-side sandbox wire operation dispatch
    {
        return game_doctors::handle(request);
    }
    if let Some(response) = domain_plugins::handle(operation, request)
    {
        return response;
    }
    if let Some(response) = positions::handle(codec_id, operation)
    {
        return response;
    }
    if let Some(response) = pictures::handle(request, codec_id, operation)
    {
        return response;
    }
    if codec_id == "saints-row-2.cts-navpoints"
    {
        return match operation
        {
            "source_identity" =>
            {
                let file = request
                    .get("file")
                    .and_then(Value::as_str)
                    .unwrap_or(SAINTS_ROW_2_CDS_FILE);
                let bytes = read_effective_file(file);
                json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&bytes) })
            }
            "item_names" => navpoint_names(request),
            _ => unknown_operation(codec_id, operation),
        };
    }
    if codec_id == "gta-v.save"
    {
        return match operation
        {
            "decrypt_save" =>
            {
                let bytes = decode_hex(required_text(request, "bytes_hex"))
                    .unwrap_or_else(|| refuse("`bytes_hex` is not hexadecimal"));
                let plain = decrypt_gta_v_save(&bytes);
                json!({ "bytes_hex": encode_hex(&plain) })
            }
            _ => unknown_operation(codec_id, operation),
        };
    }
    refuse(format!("this module has no codec `{codec_id}` for operation `{operation}`"));
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: i32) -> i32
{
    let Ok(length) = usize::try_from(len) else
    {
        return 0;
    };
    let mut buffer: Vec<u8> = Vec::with_capacity(length);
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    return ptr as usize as i32;
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn run(input_ptr: i32, input_len: i32) -> i64
{
    failure::report_panics();
    let (Ok(start), Ok(length)) = (usize::try_from(input_ptr), usize::try_from(input_len)) else
    {
        refuse("the request lies outside the module's memory");
    };
    let input = unsafe
    {
        std::slice::from_raw_parts(start as *const u8, length)
    };
    let request = serde_json::from_slice::<Value>(input)
        .unwrap_or_else(|reason| refuse(format!("the request is not JSON: {reason}")));
    return leak_to_host(handle(&request).to_string().into_bytes());
}
