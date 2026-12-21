//! Guest entry points for official codecs compiled to WebAssembly.
//!
//! The host allocates request bytes through `alloc`, calls `run(ptr, len)` and
//! reads the returned `(output_ptr << 32) | output_len` JSON response from the
//! module's exported memory. Files are read only through the contained host
//! imports.

use serde_json::{Value, json};

const POSITION_FILE: &str = "data/script/main.scm";
const SAINTS_ROW_2_CDS_FILE: &str = "cds_sr2_city.cts";
const SAINTS_ROW_2_CDS_PREFIX: &str = "cds_sr2_city_";
const VPP_REAL_MAGIC: u32 = 0x5189_0ACE;
const VPP_REAL_HEADER_OFFSET: u64 = 0x154;
const VPP_REAL_TABLE_OFFSET: u64 = 0x800;
const VPP_REAL_ENTRY_SIZE: usize = 28;
const VPP_REAL_ALIGN: u64 = 0x800;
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
}

fn abort() -> !
{
    std::process::abort();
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

fn align_up(value: u64) -> Option<u64>
{
    let mask = VPP_REAL_ALIGN.checked_sub(1)?;
    let rounded = value.checked_add(mask)?;
    return rounded
        .checked_div(VPP_REAL_ALIGN)
        .and_then(|blocks| blocks.checked_mul(VPP_REAL_ALIGN));
}

fn c_string(bytes: &[u8], offset: usize) -> Option<String>
{
    let rest = bytes.get(offset..)?;
    let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    let value = rest.get(..end)?;
    return Some(String::from_utf8_lossy(value).into_owned());
}

fn archive_entry(archive: &str, file_key: &str) -> Option<(u64, u64)>
{
    let file_len = contained_file_size(archive)?;
    let head = read_range_exact(archive, 0, 8).unwrap_or_else(|| abort());
    let magic = read_u32(&head, 0).unwrap_or_else(|| abort());
    let version = read_u32(&head, 4).unwrap_or_else(|| abort());
    if magic != VPP_REAL_MAGIC || version != 4
    {
        abort();
    }
    let header = read_range_exact(archive, VPP_REAL_HEADER_OFFSET, 28)
        .unwrap_or_else(|| abort());
    let count = usize::try_from(read_u32(&header, 0).unwrap_or_else(|| abort()))
        .unwrap_or_else(|_| abort());
    let table_len = count.checked_mul(VPP_REAL_ENTRY_SIZE).unwrap_or_else(|| abort());
    let offsets_len = u64::from(read_u32(&header, 8).unwrap_or_else(|| abort()));
    let names_len = u64::from(read_u32(&header, 12).unwrap_or_else(|| abort()));
    let extensions_len = u64::from(read_u32(&header, 16).unwrap_or_else(|| abort()));
    let compressed_size = read_u32(&header, 24).unwrap_or_else(|| abort());
    if compressed_size != u32::MAX
        || offsets_len != u64::try_from(table_len).unwrap_or_else(|_| abort())
    {
        abort();
    }
    let table = read_range_exact(
        archive,
        VPP_REAL_TABLE_OFFSET,
        usize::try_from(offsets_len).unwrap_or_else(|_| abort()),
    )
    .unwrap_or_else(|| abort());
    let names_offset = align_up(
        VPP_REAL_TABLE_OFFSET.checked_add(offsets_len).unwrap_or_else(|| abort()),
    )
    .unwrap_or_else(|| abort());
    let names = read_range_exact(
        archive,
        names_offset,
        usize::try_from(names_len).unwrap_or_else(|_| abort()),
    )
    .unwrap_or_else(|| abort());
    let extensions_offset = align_up(
        names_offset.checked_add(names_len).unwrap_or_else(|| abort()),
    )
    .unwrap_or_else(|| abort());
    let extensions = read_range_exact(
        archive,
        extensions_offset,
        usize::try_from(extensions_len).unwrap_or_else(|_| abort()),
    )
    .unwrap_or_else(|| abort());
    let data_offset = align_up(
        extensions_offset
            .checked_add(extensions_len)
            .unwrap_or_else(|| abort()),
    )
    .unwrap_or_else(|| abort());
    let mut found = None;
    for row in table.chunks_exact(VPP_REAL_ENTRY_SIZE)
    {
        let name_offset = usize::try_from(read_u32(row, 0).unwrap_or_else(|| abort()))
            .unwrap_or_else(|_| abort());
        let extension_offset = usize::try_from(read_u32(row, 4).unwrap_or_else(|| abort()))
            .unwrap_or_else(|_| abort());
        let body_offset = u64::from(read_u32(row, 12).unwrap_or_else(|| abort()));
        let body_len = u64::from(read_u32(row, 16).unwrap_or_else(|| abort()));
        let compressed_len = read_u32(row, 20).unwrap_or_else(|| abort());
        let name = c_string(&names, name_offset).unwrap_or_else(|| abort());
        let extension = c_string(&extensions, extension_offset).unwrap_or_else(|| abort());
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
            abort();
        }
        let absolute = data_offset.checked_add(body_offset).unwrap_or_else(|| abort());
        let end = absolute.checked_add(body_len).unwrap_or_else(|| abort());
        if end > file_len
        {
            abort();
        }
        if full_name.eq_ignore_ascii_case(file_key)
        {
            found = Some((absolute, body_len));
        }
    }
    return found;
}

fn read_effective_file(file_name: &str) -> Option<Vec<u8>>
{
    let loose = format!("Mods/{file_name}");
    if let Some(size) = contained_file_size(&loose)
    {
        if size > u64::try_from(MAX_EFFECTIVE_FILE_BYTES).unwrap_or(0)
        {
            abort();
        }
        let size = usize::try_from(size).unwrap_or_else(|_| abort());
        return Some(read_range_exact(&loose, 0, size).unwrap_or_else(|| abort()));
    }
    let entries = contained_directory_entries(".")?;
    let mut archives = Vec::new();
    for (name, is_dir) in entries
    {
        if is_dir || !name.to_ascii_lowercase().ends_with(".vpp_pc")
        {
            continue;
        }
        archives.push(name);
    }
    archives.sort_by_key(|name| {
        let lower = name.to_ascii_lowercase();
        return (lower.contains("patch"), lower);
    });
    archives.reverse();
    let key = file_name.to_ascii_lowercase();
    for archive in archives
    {
        if let Some((offset, length)) = archive_entry(&archive, &key)
        {
            let length = usize::try_from(length).unwrap_or_else(|_| abort());
            return Some(read_range_exact(&archive, offset, length).unwrap_or_else(|| abort()));
        }
    }
    return None;
}

struct Navpoint
{
    name: String,
    position: [f64; 2],
}

fn read_navpoints(file: &str, prefix: &str) -> Vec<Navpoint>
{
    let bytes = read_effective_file(file).unwrap_or_else(|| abort());
    let text = String::from_utf8_lossy(&bytes);
    let mut navpoints = Vec::new();
    let mut current_name: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("$Navpoint")
        {
            let rest = rest.trim_start_matches(':').trim();
            let name = if let Some(quoted) = rest.strip_prefix('"')
            {
                quoted.split('"').next().unwrap_or("")
            }
            else
            {
                rest.split_whitespace().next().unwrap_or("")
            };
            current_name = if name.is_empty() { None } else { Some(name.to_string()) };
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("$Pos:")
        {
            let rest = rest
                .trim()
                .strip_prefix('<')
                .unwrap_or(rest)
                .split('>')
                .next()
                .unwrap_or(rest);
            let numbers: Vec<f64> = rest
                .split_whitespace()
                .filter_map(|token| token.parse::<f64>().ok())
                .collect();
            let (Some(x), Some(height)) = (numbers.first().copied(), numbers.get(1).copied()) else
            {
                continue;
            };
            let depth = numbers.get(2).copied().unwrap_or(height);
            let Some(name) = &current_name else
            {
                continue;
            };
            if !name.starts_with(prefix)
            {
                continue;
            }
            navpoints.push(Navpoint {
                name: name.clone(),
                position: [x, depth],
            });
        }
    }
    navpoints.sort_by(|left, right| left.name.cmp(&right.name));
    navpoints.dedup_by(|left, right| left.name == right.name);
    return navpoints;
}

fn knows_position_codec(codec_id: &str) -> bool
{
    let Some(name) = codec_id.strip_prefix("gta-sa.") else
    {
        return false;
    };
    let Some(name) = name.strip_suffix("-positions") else
    {
        return false;
    };
    return !name.is_empty();
}

fn knows_saints_row_2_cts(codec_id: &str) -> bool
{
    return codec_id == "saints-row-2.cts-navpoints";
}

fn knows_saints_row_2_cds(codec_id: &str) -> bool
{
    return codec_id == "saints-row-2.cds-positions";
}

#[allow(clippy::arithmetic_side_effects, unsafe_code)]
fn encode_response(response: &Value) -> i64
{
    let text = response.to_string();
    let mut bytes = text.into_bytes();
    let ptr = bytes.as_mut_ptr();
    let len = bytes.len();
    std::mem::forget(bytes);
    let ptr = ptr as usize as u32;
    let len = u32::try_from(len).unwrap_or(0);
    let packed = (u64::from(ptr) << 32) | u64::from(len);
    return packed as i64;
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
    if knows_saints_row_2_cts(codec_id) || knows_saints_row_2_cds(codec_id)
    {
        return match operation
        {
            "source_identity" =>
            {
                let bytes = read_effective_file(SAINTS_ROW_2_CDS_FILE)
                    .unwrap_or_else(|| abort());
                json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&bytes) })
            }
            "item_names" if knows_saints_row_2_cts(codec_id) =>
            {
                let file = request.get("file").and_then(Value::as_str).unwrap_or_else(|| abort());
                let prefix = request.get("prefix").and_then(Value::as_str).unwrap_or_else(|| abort());
                let items: Vec<Value> = read_navpoints(file, prefix)
                    .into_iter()
                    .map(|navpoint| json!([navpoint.name, navpoint.name]))
                    .collect();
                json!({ "items": items })
            }
            "marker_positions" if knows_saints_row_2_cds(codec_id) =>
            {
                let positions: Vec<Value> = read_navpoints(
                    SAINTS_ROW_2_CDS_FILE,
                    SAINTS_ROW_2_CDS_PREFIX,
                )
                .into_iter()
                .map(|navpoint| json!(navpoint.position))
                .collect();
                json!({ "positions": positions })
            }
            _ => abort(),
        };
    }
    return match operation
    {
        "source_identity" =>
        {
            let identity = read_relative_file(POSITION_FILE)
                .map(|bytes| sa_mod_manager_content_identity::sha256_bytes(&bytes));
            json!({ "identity": identity })
        }
        "marker_positions" =>
        {
            if !knows_position_codec(codec_id)
            {
                abort();
            }
            json!({ "positions": [] })
        }
        _ => abort(),
    };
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

#[allow(clippy::arithmetic_side_effects, unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn run(input_ptr: i32, input_len: i32) -> i64
{
    let Ok(start) = usize::try_from(input_ptr) else
    {
        abort();
    };
    let Ok(length) = usize::try_from(input_len) else
    {
        abort();
    };
    let Some(end) = start.checked_add(length) else
    {
        abort();
    };
    let input = unsafe
    {
        std::slice::from_raw_parts(start as *const u8, end.saturating_sub(start))
    };
    let Ok(request) = serde_json::from_slice::<Value>(input) else
    {
        abort();
    };
    let response = handle(&request);
    return encode_response(&response);
}
