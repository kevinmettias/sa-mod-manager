//! Guest entry points for official codecs compiled to WebAssembly.
//!
//! The host allocates request bytes through `alloc`, calls `run(ptr, len)` and
//! reads the returned `(output_ptr << 32) | output_len` JSON response from the
//! module's exported memory. Files are read only through the contained host
//! imports.

use serde_json::{Value, json};

mod modloader_ini;
mod domain_plugins;
mod save_codec;
mod img_archive;
mod game_doctors;

const POSITION_FILE: &str = "data/script/main.scm";
const SAINTS_ROW_2_CDS_FILE: &str = "cds_sr2_city.cts";
const SAINTS_ROW_2_CDS_PREFIX: &str = "cds_sr2_city_";
const VPP_REAL_MAGIC: u32 = 0x5189_0ACE;
const VPP_REAL_HEADER_OFFSET: u64 = 0x154;
const VPP_REAL_TABLE_OFFSET: u64 = 0x800;
const VPP_REAL_ENTRY_SIZE: usize = 28;
const VPP_REAL_ALIGN: u64 = 0x800;
const VPP6_VERSION: u32 = 6;
const VPP6_ENTRY_SIZE: usize = 24;
const SAINTS_ROW_3_INTERFACE_CACHE: &str = "packfiles/pc/cache/interface.vpp_pc";
const SAINTS_ROW_3_INTERFACE_ROOT: &str = "interface.vpp_pc";
const RADAR_ARCHIVE: &str = "models/gta3.img";
const RADAR_HEADER_BYTES: usize = 8;
const RADAR_ENTRY_BYTES: usize = 32;
const RADAR_NAME_BYTES: usize = 24;
const RADAR_SECTOR_BYTES: usize = 2048;
const RADAR_MAX_DIRECTORY_BYTES: usize = 64 * 1024 * 1024;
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
            .unwrap_or_else(|| abort());
            let Ok(key) = <[u8; 32]>::try_from(key_bytes.as_slice()) else
            {
                abort();
            };
            return key;
        }
    }
    abort();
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
        .unwrap_or_else(|_| abort());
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

fn knows_saints_row_2_peg(codec_id: &str) -> bool
{
    return codec_id == "saints-row-2.peg-pc";
}

fn knows_saints_row_3_vbm(codec_id: &str) -> bool
{
    return codec_id == "saints-row-3.vbm-pc";
}

fn knows_gta_sa_radar(codec_id: &str) -> bool
{
    return codec_id == "gta-sa.radar-tiles";
}

fn request_grid(request: &Value) -> Option<[usize; 2]>
{
    let value = request.get("grid")?;
    if value.is_null()
    {
        return None;
    }
    let array = value.as_array().unwrap_or_else(|| abort());
    if array.len() != 2
    {
        abort();
    }
    let columns = array
        .first()
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or_else(|| abort());
    let rows = array
        .get(1)
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or_else(|| abort());
    return Some([columns, rows]);
}

struct RadarEntry
{
    name: String,
    offset_sectors: u32,
    archive_sectors: u16,
}

fn read_radar_entries() -> Vec<RadarEntry>
{
    let header = read_range_exact(RADAR_ARCHIVE, 0, RADAR_HEADER_BYTES)
        .unwrap_or_else(|| abort());
    if header.get(..4) != Some(b"VER2".as_slice())
    {
        return Vec::new();
    }
    let count = usize::try_from(read_u32(&header, 4).unwrap_or_else(|| abort()))
        .unwrap_or_else(|_| abort());
    let directory_bytes = count
        .checked_mul(RADAR_ENTRY_BYTES)
        .unwrap_or_else(|| abort());
    if directory_bytes > RADAR_MAX_DIRECTORY_BYTES
    {
        return Vec::new();
    }
    let buffer = read_range_exact(RADAR_ARCHIVE, 8, directory_bytes)
        .unwrap_or_else(|| abort());
    let mut entries = Vec::new();
    for record in buffer.chunks_exact(RADAR_ENTRY_BYTES)
    {
        let name_bytes = record.get(..RADAR_NAME_BYTES).unwrap_or(&[]);
        let end = name_bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(name_bytes.len());
        let name = String::from_utf8_lossy(name_bytes.get(..end).unwrap_or(&[])).into_owned();
        let offset_sectors = read_u32(record, RADAR_NAME_BYTES).unwrap_or(0);
        let archive_sectors = read_u16(record, 28).unwrap_or(0);
        entries.push(RadarEntry {
            name,
            offset_sectors,
            archive_sectors,
        });
    }
    return entries;
}

fn stitch_radar_tiles(
    tiles: &[image::RgbaImage],
    columns: usize,
    rows: usize,
) -> Option<image::RgbaImage>
{
    if columns == 0 || rows == 0 || tiles.len() < columns.saturating_mul(rows)
    {
        return None;
    }
    let first = tiles.first()?;
    let (tile_width, tile_height) = first.dimensions();
    let width = u32::try_from(columns).ok()?.checked_mul(tile_width)?;
    let height = u32::try_from(rows).ok()?.checked_mul(tile_height)?;
    let mut stitched = image::RgbaImage::new(width, height);
    for row in 0..rows
    {
        for column in 0..columns
        {
            let tile = tiles.get(row.saturating_mul(columns).saturating_add(column))?;
            let x = u32::try_from(column).ok()?.checked_mul(tile_width)?;
            let y = u32::try_from(row).ok()?.checked_mul(tile_height)?;
            image::imageops::overlay(&mut stitched, tile, i64::from(x), i64::from(y));
        }
    }
    return Some(stitched);
}

fn radar_source_identity(grid: Option<[usize; 2]>) -> Value
{
    if contained_file_size(RADAR_ARCHIVE).is_none()
    {
        return json!({ "identity": null });
    }
    let hash = contained_file_sha256(RADAR_ARCHIVE).unwrap_or_else(|| abort());
    let grid_text = match grid
    {
        Some([columns, rows]) => format!(":{columns}x{rows}"),
        None => String::new(),
    };
    return json!({ "identity": format!("{hash}{grid_text}") });
}

fn radar_image(grid: Option<[usize; 2]>) -> Value
{
    if contained_file_size(RADAR_ARCHIVE).is_none()
    {
        return json!({ "image": null });
    }
    let radar_entries: Vec<RadarEntry> = read_radar_entries()
        .into_iter()
        .filter(|entry| entry.name.to_ascii_lowercase().contains("radar"))
        .collect();
    if radar_entries.is_empty()
    {
        return json!({ "image": null });
    }
    if let Some([columns, rows]) = grid
    {
        if radar_entries.len() < columns.saturating_mul(rows)
        {
            return json!({ "image": null });
        }
    }
    let mut tiles = Vec::new();
    for entry in &radar_entries
    {
        let offset = u64::from(entry.offset_sectors)
            .saturating_mul(RADAR_SECTOR_BYTES as u64);
        let length = usize::from(entry.archive_sectors)
            .saturating_mul(RADAR_SECTOR_BYTES);
        let data = read_range_exact(RADAR_ARCHIVE, offset, length)
            .unwrap_or_else(|| abort());
        let Ok(image) = image::load_from_memory(&data) else
        {
            return json!({ "image": null });
        };
        tiles.push(image.to_rgba8());
    }
    if let Some([columns, rows]) = grid
    {
        let Some(stitched) = stitch_radar_tiles(&tiles, columns, rows) else
        {
            return json!({ "image": null });
        };
        let (width, height) = stitched.dimensions();
        return json!({
            "image": {
                "width": width,
                "height": height,
                "rgba_hex": encode_hex(stitched.as_raw()),
            }
        });
    }
    let Some(first) = tiles.first() else
    {
        return json!({ "image": null });
    };
    let (width, height) = first.dimensions();
    return json!({
        "image": {
            "width": width,
            "height": height,
            "rgba_hex": encode_hex(first.as_raw()),
        }
    });
}

fn sr3_interface_archive() -> String
{
    if contained_file_size(SAINTS_ROW_3_INTERFACE_CACHE).is_some()
    {
        return SAINTS_ROW_3_INTERFACE_CACHE.to_string();
    }
    if contained_file_size(SAINTS_ROW_3_INTERFACE_ROOT).is_some()
    {
        return SAINTS_ROW_3_INTERFACE_ROOT.to_string();
    }
    abort();
}

fn sr3_archive_entry(archive: &str, file_key: &str) -> Option<(u64, u64)>
{
    let file_len = contained_file_size(archive).unwrap_or_else(|| abort());
    let header = read_range_exact(archive, 0, 0x180).unwrap_or_else(|| abort());
    if read_u32(&header, 0).unwrap_or_else(|| abort()) != VPP_REAL_MAGIC
        || read_u32(&header, 4).unwrap_or_else(|| abort()) != VPP6_VERSION
    {
        abort();
    }
    let count = usize::try_from(read_u32(&header, 0x154).unwrap_or_else(|| abort()))
        .unwrap_or_else(|_| abort());
    let index_size = u64::from(read_u32(&header, 0x15c).unwrap_or_else(|| abort()));
    let names_size = u64::from(read_u32(&header, 0x160).unwrap_or_else(|| abort()));
    if read_u32(&header, 0x168).unwrap_or_else(|| abort()) != u32::MAX
    {
        abort();
    }
    let expected_index = u64::try_from(count)
        .ok()
        .and_then(|count| count.checked_mul(u64::try_from(VPP6_ENTRY_SIZE).ok()?))
        .unwrap_or_else(|| abort());
    if index_size != expected_index
    {
        abort();
    }
    let table = read_range_exact(
        archive,
        VPP_REAL_TABLE_OFFSET,
        usize::try_from(index_size).unwrap_or_else(|_| abort()),
    )
    .unwrap_or_else(|| abort());
    let names_offset = align_up(
        VPP_REAL_TABLE_OFFSET.checked_add(index_size).unwrap_or_else(|| abort()),
    )
    .unwrap_or_else(|| abort());
    let names = read_range_exact(
        archive,
        names_offset,
        usize::try_from(names_size).unwrap_or_else(|_| abort()),
    )
    .unwrap_or_else(|| abort());
    let data_offset = align_up(
        names_offset.checked_add(names_size).unwrap_or_else(|| abort()),
    )
    .unwrap_or_else(|| abort());
    let mut found = None;
    for row in table.chunks_exact(VPP6_ENTRY_SIZE)
    {
        let name_offset = usize::try_from(read_u32(row, 0).unwrap_or_else(|| abort()))
            .unwrap_or_else(|_| abort());
        let body_offset = u64::from(read_u32(row, 8).unwrap_or_else(|| abort()));
        let body_len = u64::from(read_u32(row, 12).unwrap_or_else(|| abort()));
        if read_u32(row, 16).unwrap_or_else(|| abort()) != u32::MAX
        {
            abort();
        }
        let name = c_string(&names, name_offset).unwrap_or_else(|| abort());
        let absolute = data_offset.checked_add(body_offset).unwrap_or_else(|| abort());
        let end = absolute.checked_add(body_len).unwrap_or_else(|| abort());
        if end > file_len
        {
            abort();
        }
        if name.eq_ignore_ascii_case(file_key)
        {
            found = Some((absolute, body_len));
        }
    }
    return found;
}

fn read_sr3_entry(entry_name: &str) -> Vec<u8>
{
    let archive = sr3_interface_archive();
    let key = entry_name.to_ascii_lowercase();
    let Some((offset, length)) = sr3_archive_entry(&archive, &key) else
    {
        abort();
    };
    let length = usize::try_from(length).unwrap_or_else(|_| abort());
    return read_range_exact(&archive, offset, length).unwrap_or_else(|| abort());
}

fn decode_saints_row_3_vbm(name: &str) -> (Vec<u8>, Vec<u8>)
{
    let header_name = format!("{name}.cvbm_pc");
    let data_name = format!("{name}.gvbm_pc");
    let header = read_sr3_entry(&header_name);
    let pixels = read_sr3_entry(&data_name);
    return (header, pixels);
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

fn decode_rgb565_color(color: u16) -> [u8; 3]
{
    let red5 = (color >> 11) & 0x1f;
    let green6 = (color >> 5) & 0x3f;
    let blue5 = color & 0x1f;
    let convert = |component: u16, bits: u32| -> u8
    {
        let max = 1u32.checked_shl(bits).unwrap_or(1).saturating_sub(1);
        let round = max.checked_shr(1).unwrap_or(0);
        let rounded = u32::from(component).saturating_mul(255).saturating_add(round);
        return u8::try_from(rounded.checked_div(max).unwrap_or(0)).unwrap_or(0);
    };
    return [convert(red5, 5), convert(green6, 6), convert(blue5, 5)];
}

fn mix_rgb(left: [u8; 3], right: [u8; 3], weights: [u32; 3]) -> [u8; 3]
{
    let left_weight = weights.first().copied().unwrap_or(0);
    let right_weight = weights.get(1).copied().unwrap_or(0);
    let scale = weights.get(2).copied().unwrap_or(1);
    let mix = |a: u8, b: u8| -> u8
    {
        let value = u32::from(a)
            .saturating_mul(left_weight)
            .saturating_add(u32::from(b).saturating_mul(right_weight))
            .checked_div(scale)
            .unwrap_or(0);
        return u8::try_from(value).unwrap_or(0);
    };
    let (Some(&left_red), Some(&right_red), Some(&left_green), Some(&right_green), Some(&left_blue), Some(&right_blue)) = (
        left.first(),
        right.first(),
        left.get(1),
        right.get(1),
        left.get(2),
        right.get(2),
    ) else
    {
        return [0; 3];
    };
    return [
        mix(left_red, right_red),
        mix(left_green, right_green),
        mix(left_blue, right_blue),
    ];
}

fn dxt1_palette(block: &[u8]) -> [[u8; 4]; 4]
{
    let color0 = read_u16(block, 0).unwrap_or(0);
    let color1 = read_u16(block, 2).unwrap_or(0);
    let rgb0 = decode_rgb565_color(color0);
    let rgb1 = decode_rgb565_color(color1);
    let mut palette = [[0u8; 4]; 4];
    if let Some(entry) = palette.get_mut(0)
    {
        *entry = [rgb0[0], rgb0[1], rgb0[2], 255];
    }
    if let Some(entry) = palette.get_mut(1)
    {
        *entry = [rgb1[0], rgb1[1], rgb1[2], 255];
    }
    let (color2, color3, alpha3) = if color0 > color1
    {
        (mix_rgb(rgb0, rgb1, [2, 1, 3]), mix_rgb(rgb0, rgb1, [1, 2, 3]), 255u8)
    }
    else
    {
        (mix_rgb(rgb0, rgb1, [1, 1, 2]), [0u8, 0, 0], 0u8)
    };
    if let Some(entry) = palette.get_mut(2)
    {
        *entry = [color2[0], color2[1], color2[2], 255];
    }
    if let Some(entry) = palette.get_mut(3)
    {
        *entry = [color3[0], color3[1], color3[2], alpha3];
    }
    return palette;
}

fn decode_dxt1(data: &[u8], width: u32, height: u32) -> Option<Vec<u8>>
{
    let width = usize::try_from(width).ok()?;
    let height = usize::try_from(height).ok()?;
    let pixels = width.checked_mul(height)?.checked_mul(4)?;
    let blocks_x = width.checked_add(3)?.checked_div(4)?;
    let blocks_y = height.checked_add(3)?.checked_div(4)?;
    let blocks = blocks_x.checked_mul(blocks_y)?.checked_mul(8)?;
    let source = data.get(..blocks)?;
    let mut rgba = vec![0u8; pixels];
    let mut block_index = 0usize;
    for block_row in 0..blocks_y
    {
        for block_col in 0..blocks_x
        {
            let start = block_index.checked_mul(8)?;
            let block = source.get(start..start.checked_add(8)?)?;
            let palette = dxt1_palette(block);
            let indices = block.get(4..8).and_then(|slice| <[u8; 4]>::try_from(slice).ok())?;
            let index_bits = u32::from_le_bytes(indices);
            let origin_x = block_col.checked_mul(4)?;
            let origin_y = block_row.checked_mul(4)?;
            for row in 0..4usize
            {
                let y = origin_y.checked_add(row)?;
                let Some(y) = (y < height).then_some(y) else
                {
                    continue;
                };
                for column in 0..4usize
                {
                    let x = origin_x.checked_add(column)?;
                    let Some(x) = (x < width).then_some(x) else
                    {
                        continue;
                    };
                    let shift = column.saturating_mul(2);
                    let selector = index_bits
                        .checked_shr(u32::try_from(shift).ok()?)
                        .unwrap_or(0)
                        & 3;
                    let color = palette.get(usize::try_from(selector).ok()?)?;
                    let pixel = y.checked_mul(width)?.checked_add(x)?.checked_mul(4)?;
                    let slot = rgba.get_mut(pixel..pixel.checked_add(4)?)?;
                    slot.copy_from_slice(color);
                }
            }
            block_index = block_index.checked_add(1)?;
        }
    }
    return Some(rgba);
}

fn decode_saints_row_2_peg(name: &str) -> Option<(u32, u32, Vec<u8>)>
{
    let header_name = format!("{name}.peg_pc");
    let data_name = format!("{name}.g_peg_pc");
    let header = read_effective_file(&header_name)?;
    let pixels = read_effective_file(&data_name)?;
    decode_volition_texture(
        &header,
        &pixels,
        10,
        0x5e,
        [0x1c, 0x1e, 0x20],
    )
}

fn decode_volition_texture(
    header: &[u8],
    pixels: &[u8],
    version: u32,
    minimum_header_size: usize,
    offsets: [usize; 3],
) -> Option<(u32, u32, Vec<u8>)>
{
    if header.get(..4) != Some(b"GEKV".as_slice())
    {
        return None;
    }
    if read_u32(header, 4)? != version
    {
        return None;
    }
    let header_size = usize::try_from(read_u32(header, 8)?).ok()?;
    if header_size < minimum_header_size
    {
        return None;
    }
    let [width_offset, height_offset, format_offset] = offsets;
    let width = u32::from(read_u16(header, width_offset)?);
    let height = u32::from(read_u16(header, height_offset)?);
    if read_u16(header, format_offset)? != 400
    {
        return None;
    }
    let rgba = decode_dxt1(pixels, width, height)?;
    return Some((width, height, rgba));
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
    if operation == "game_doctors" // plugin-operation: allow: guest-side sandbox wire operation dispatch
    {
        return game_doctors::handle(request);
    }
    if let Some(response) = domain_plugins::handle(operation, request)
    {
        return response;
    }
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
    if knows_saints_row_2_peg(codec_id)
    {
        let name = request
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_else(|| abort());
        return match operation
        {
            "source_identity" =>
            {
                let header_name = format!("{name}.peg_pc");
                let data_name = format!("{name}.g_peg_pc");
                let header = read_effective_file(&header_name).unwrap_or_else(|| abort());
                let data = read_effective_file(&data_name).unwrap_or_else(|| abort());
                let mut combined = header;
                combined.extend_from_slice(&data);
                json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&combined) })
            }
            "map_image" =>
            {
                let (width, height, rgba) = decode_saints_row_2_peg(name)
                    .unwrap_or_else(|| abort());
                json!({
                    "image": {
                        "width": width,
                        "height": height,
                        "rgba_hex": encode_hex(&rgba),
                    }
                })
            }
            _ => abort(),
        };
    }
    if knows_saints_row_3_vbm(codec_id)
    {
        let name = request
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_else(|| abort());
        return match operation
        {
            "source_identity" =>
            {
                let (header, pixels) = decode_saints_row_3_vbm(name);
                let mut combined = header;
                combined.extend_from_slice(&pixels);
                json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&combined) })
            }
            "map_image" =>
            {
                let (header, pixels) = decode_saints_row_3_vbm(name);
                let (width, height, rgba) = decode_volition_texture(
                    &header,
                    &pixels,
                    13,
                    0x76,
                    [0x20, 0x22, 0x24],
                )
                .unwrap_or_else(|| abort());
                json!({
                    "image": {
                        "width": width,
                        "height": height,
                        "rgba_hex": encode_hex(&rgba),
                    }
                })
            }
            _ => abort(),
        };
    }
    if knows_gta_sa_radar(codec_id)
    {
        let grid = request_grid(request);
        return match operation
        {
            "source_identity" => radar_source_identity(grid),
            "map_image" => radar_image(grid),
            _ => abort(),
        };
    }
    if codec_id == "gta-v.save"
    {
        return match operation
        {
            "decrypt_save" =>
            {
                let bytes_hex = request
                    .get("bytes_hex")
                    .and_then(Value::as_str)
                    .unwrap_or_else(|| abort());
                let bytes = decode_hex(bytes_hex).unwrap_or_else(|| abort());
                let plain = decrypt_gta_v_save(&bytes);
                json!({ "bytes_hex": encode_hex(&plain) })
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
